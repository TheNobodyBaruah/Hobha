//! Documents in Postgres, and the two ways to search them (CTX-02).

use async_trait::async_trait;
use hobha_domain::{Seq, SessionId};
use sqlx::{PgConnection, Row};
use uuid::Uuid;

use super::{PgStore, to_int};
use crate::{
    Document, Documents, Meaning, MessagePiece, NewDocument, Outline, Piece, SearchIn, StoreError,
    Unread,
};

#[async_trait]
impl Documents for PgStore {
    async fn add_document(&self, new: &NewDocument) -> Result<Uuid, StoreError> {
        let mut tx = self.pool.begin().await?;
        let added = sqlx::query(
            "INSERT INTO documents (id, title, source, sha256, text) VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (sha256) DO NOTHING",
        )
        .bind(new.id)
        .bind(&new.title)
        .bind(&new.source)
        .bind(&new.sha256)
        .bind(&new.text)
        .execute(&mut *tx)
        .await?;
        if added.rows_affected() == 0 {
            let there = sqlx::query_scalar("SELECT id FROM documents WHERE sha256 = $1")
                .bind(&new.sha256)
                .fetch_optional(&mut *tx)
                .await?;
            return there.ok_or(StoreError::NotFound);
        }
        let ids: Vec<Uuid> = new.pieces.iter().map(|_| Uuid::new_v4()).collect();
        let pages = new.pieces.iter().map(|piece| piece.page.map(to_int));
        let texts = new.pieces.iter().map(|piece| piece.text.as_str());
        // One command for all of them. `unnest` makes a table out of the lists, and numbers its rows.
        sqlx::query(
            "INSERT INTO chunks (id, document_id, page, text, ordinal)
             SELECT piece.id, $1, piece.page, piece.text, piece.place - 1
             FROM unnest($2::uuid[], $3::int[], $4::text[])
               WITH ORDINALITY AS piece (id, page, text, place)",
        )
        .bind(new.id)
        .bind(ids)
        .bind(pages.collect::<Vec<Option<i32>>>())
        .bind(texts.collect::<Vec<&str>>())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(new.id)
    }

    async fn document(&self, id: Uuid, model: &str) -> Result<Document, StoreError> {
        let row = sqlx::query(
            "SELECT title, count(chunks.id) AS pieces,
                    count(*) FILTER (WHERE embedding_model = $2) AS read
             FROM documents LEFT JOIN chunks ON document_id = documents.id
             WHERE documents.id = $1 GROUP BY documents.id",
        )
        .bind(id)
        .bind(model)
        .fetch_optional(&self.pool)
        .await?
        .ok_or(StoreError::NotFound)?;
        Ok(Document {
            id,
            title: row.try_get("title")?,
            pieces: to_count(row.try_get("pieces")?),
            read: to_count(row.try_get("read")?),
        })
    }

    async fn drop_document(&self, id: Uuid) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await?;
        drop_unused(&mut tx, Some(&[id])).await?;
        Ok(tx.commit().await?)
    }

    async fn drop_unused_documents(&self) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await?;
        drop_unused(&mut tx, None).await?;
        Ok(tx.commit().await?)
    }

    async fn unread_pieces(&self, model: &str, most: u32) -> Result<Vec<Unread>, StoreError> {
        let rows = sqlx::query(
            // Messages first, because an agent waits for them.
            "(SELECT id, text FROM chunks
              WHERE session_id IS NOT NULL AND embedding_model IS DISTINCT FROM $1
              ORDER BY session_id, event_seq, ordinal LIMIT $2)
             UNION ALL
             (SELECT id, text FROM chunks
              WHERE document_id IS NOT NULL AND embedding_model IS DISTINCT FROM $1
              ORDER BY document_id, ordinal LIMIT $2)
             LIMIT $2",
        )
        .bind(model)
        .bind(i64::from(most))
        .fetch_all(&self.pool)
        .await?;
        let mut unread = Vec::with_capacity(rows.len());
        for row in rows {
            unread.push(Unread {
                piece: row.try_get("id")?,
                text: row.try_get("text")?,
            });
        }
        Ok(unread)
    }

    async fn save_meanings(&self, model: &str, read: &[Meaning]) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await?;
        for Meaning { piece, numbers } in read {
            sqlx::query(
                "UPDATE chunks SET embedding = $2::real[]::vector, embedding_model = $3 WHERE id = $1",
            )
            .bind(piece)
            .bind(numbers)
            .bind(model)
            .execute(&mut *tx)
            .await?;
        }
        Ok(tx.commit().await?)
    }

    async fn last_remembered(&self, session: SessionId) -> Result<Option<Seq>, StoreError> {
        let last: Option<i64> =
            sqlx::query_scalar("SELECT max(event_seq) FROM chunks WHERE session_id = $1")
                .bind(session.0)
                .fetch_one(&self.pool)
                .await?;
        Ok(last.map(|seq| Seq(seq.cast_unsigned())))
    }

    async fn remember(
        &self,
        session: SessionId,
        messages: &[(Seq, Vec<String>)],
    ) -> Result<(), StoreError> {
        let (mut ids, mut seqs, mut places, mut texts) = (vec![], vec![], vec![], vec![]);
        for (seq, pieces) in messages {
            for (place, text) in (0_i32..).zip(pieces) {
                ids.push(Uuid::new_v4());
                seqs.push(seq.0.cast_signed());
                places.push(place);
                texts.push(text.as_str());
            }
        }
        // One command, so that either all of them are there or none.
        sqlx::query(
            "INSERT INTO chunks (id, session_id, event_seq, ordinal, text)
             SELECT piece.id, $1, piece.seq, piece.place, piece.text
             FROM unnest($2::uuid[], $3::bigint[], $4::int[], $5::text[])
               AS piece (id, seq, place, text)
             ON CONFLICT (session_id, event_seq, ordinal) DO NOTHING",
        )
        .bind(session.0)
        .bind(ids)
        .bind(seqs)
        .bind(places)
        .bind(texts)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn message_pieces(&self, ids: &[Uuid]) -> Result<Vec<MessagePiece>, StoreError> {
        let rows = sqlx::query(
            "SELECT event_seq, text
             FROM unnest($1::uuid[]) WITH ORDINALITY AS wanted (id, place)
               JOIN chunks ON chunks.id = wanted.id
             WHERE session_id IS NOT NULL
             ORDER BY place",
        )
        .bind(ids)
        .fetch_all(&self.pool)
        .await?;
        let mut pieces = Vec::with_capacity(rows.len());
        for row in rows {
            let seq: i64 = row.try_get("event_seq")?;
            pieces.push(MessagePiece {
                message: Seq(seq.cast_unsigned()),
                text: row.try_get("text")?,
            });
        }
        Ok(pieces)
    }

    /// A word counts more if only a few of the pieces have it, so "the" and "is" hardly matter. Postgres
    /// alone would only count how often the words are there.
    async fn find_by_words(
        &self,
        within: SearchIn<'_>,
        question: &str,
        most: u32,
    ) -> Result<Vec<Uuid>, StoreError> {
        let (documents, session, messages) = apart(within);
        let found = sqlx::query_scalar(
            "WITH asked AS (
               SELECT plainto_tsquery('simple', lexeme) AS word
               FROM unnest(to_tsvector('simple', $4)) LIMIT 100
             ), here AS NOT MATERIALIZED (
               SELECT id, search FROM chunks
               WHERE document_id = ANY ($1) OR (session_id = $2 AND event_seq = ANY ($3))
             ), hits AS (
               SELECT here.id, word, ts_rank(search, word) AS points
               FROM asked JOIN here ON search @@ word
             ), words AS (
               SELECT word, count(*) AS with_it, (SELECT count(*) FROM here) AS everything
               FROM hits GROUP BY word
             )
             SELECT id
             FROM hits JOIN words USING (word)
             GROUP BY id
             ORDER BY sum(points * ln(1 + (everything - with_it + 0.5) / (with_it + 0.5))) DESC, id
             LIMIT $5",
        )
        .bind(documents)
        .bind(session)
        .bind(messages)
        .bind(question)
        .bind(i64::from(most))
        .fetch_all(&self.pool)
        .await?;
        Ok(found)
    }

    /// Compares with every one of these pieces. The index would look among all there are, and might then find
    /// nothing of these. The `+ 0` keeps it away.
    async fn find_by_meaning(
        &self,
        within: SearchIn<'_>,
        model: &str,
        question: &[f32],
        most: u32,
    ) -> Result<Vec<Uuid>, StoreError> {
        let (documents, session, messages) = apart(within);
        let found = sqlx::query_scalar(
            "SELECT id FROM chunks
             WHERE (document_id = ANY ($1) OR (session_id = $2 AND event_seq = ANY ($3)))
               AND embedding_model = $4
             ORDER BY (embedding <=> $5::real[]::vector) + 0, id LIMIT $6",
        )
        .bind(documents)
        .bind(session)
        .bind(messages)
        .bind(model)
        .bind(question)
        .bind(i64::from(most))
        .fetch_all(&self.pool)
        .await?;
        Ok(found)
    }

    async fn outlines(&self, ids: &[Uuid]) -> Result<Vec<Outline>, StoreError> {
        let rows = sqlx::query(
            "SELECT documents.id, title, octet_length(text)::bigint AS size,
                    (SELECT max(page) FROM chunks WHERE document_id = documents.id) AS last_page
             FROM unnest($1::uuid[]) WITH ORDINALITY AS wanted (id, place)
               JOIN documents ON documents.id = wanted.id
             ORDER BY place",
        )
        .bind(ids)
        .fetch_all(&self.pool)
        .await?;
        let mut outlines = Vec::with_capacity(rows.len());
        for row in rows {
            let last_page: Option<i32> = row.try_get("last_page")?;
            let size: i64 = row.try_get("size")?;
            outlines.push(Outline {
                document: row.try_get("id")?,
                title: row.try_get("title")?,
                last_page: last_page.map(i32::cast_unsigned),
                size: size.cast_unsigned(),
            });
        }
        Ok(outlines)
    }

    async fn whole_text(&self, id: Uuid) -> Result<String, StoreError> {
        let text = sqlx::query_scalar("SELECT text FROM documents WHERE id = $1").bind(id);
        let text = text.fetch_optional(&self.pool).await?;
        text.ok_or(StoreError::NotFound)
    }

    async fn pieces(&self, ids: &[Uuid]) -> Result<Vec<Piece>, StoreError> {
        let rows = sqlx::query(
            "SELECT chunks.id, document_id, title, page, chunks.text
             FROM unnest($1::uuid[]) WITH ORDINALITY AS wanted (id, place)
               JOIN chunks ON chunks.id = wanted.id JOIN documents ON documents.id = document_id
             ORDER BY place",
        )
        .bind(ids)
        .fetch_all(&self.pool)
        .await?;
        let mut pieces = Vec::with_capacity(rows.len());
        for row in rows {
            let page: Option<i32> = row.try_get("page")?;
            pieces.push(Piece {
                id: row.try_get("id")?,
                document: row.try_get("document_id")?,
                title: row.try_get("title")?,
                page: page.map(i32::cast_unsigned),
                text: row.try_get("text")?,
            });
        }
        Ok(pieces)
    }
}

/// For a query that can look through both. What is not wanted is empty, and fits to nothing.
fn apart(within: SearchIn<'_>) -> (&[Uuid], Option<Uuid>, Vec<i64>) {
    match within {
        SearchIn::Documents(documents) => (documents, None, Vec::new()),
        SearchIn::Messages(session, messages) => {
            let messages = messages.iter().map(|seq| seq.0.cast_signed());
            (&[], Some(session.0), messages.collect())
        }
    }
}

/// Deletes those of these documents that no conversation uses, or of all of them.
pub(super) async fn drop_unused(
    db: &mut PgConnection,
    these: Option<&[Uuid]>,
) -> Result<(), StoreError> {
    // A conversation that starts at the same moment with one of them has to wait for this lock, or this
    // waits for the conversation. The second command then sees what was saved.
    sqlx::query(
        "SELECT id FROM documents WHERE $1 IS NULL OR id = ANY ($1) ORDER BY id FOR UPDATE",
    )
    .bind(these)
    .execute(&mut *db)
    .await?;
    sqlx::query(
        "DELETE FROM documents WHERE ($1 IS NULL OR id = ANY ($1))
           AND NOT EXISTS (SELECT FROM session_documents WHERE document_id = documents.id)",
    )
    .bind(these)
    .execute(db)
    .await?;
    Ok(())
}

fn to_count(number: i64) -> u32 {
    u32::try_from(number).unwrap_or(u32::MAX)
}
