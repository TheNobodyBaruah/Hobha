//! Documents and messages, and their pieces for the search (PRD section 7.6).

use async_trait::async_trait;
use hobha_domain::{Seq, SessionId};
use uuid::Uuid;

use crate::StoreError;

/// What a search looks through. It finds nothing else.
#[derive(Debug, Clone, Copy)]
pub enum SearchIn<'a> {
    Documents(&'a [Uuid]),
    /// These messages of one conversation.
    Messages(SessionId, &'a [Seq]),
}

/// Where documents are kept. A document belongs to every conversation that uses it, and goes away with the
/// last one of them.
#[async_trait]
pub trait Documents: Send + Sync {
    /// Saves a document with all its pieces. If the same file is there already, nothing is saved, and the
    /// answer is that one.
    async fn add_document(&self, new: &NewDocument) -> Result<Uuid, StoreError>;

    /// `model` is the search model that is used now.
    async fn document(&self, id: Uuid, model: &str) -> Result<Document, StoreError>;

    /// Forgets a document. One that a conversation uses stays.
    async fn drop_document(&self, id: Uuid) -> Result<(), StoreError>;

    /// Forgets every document that no conversation uses.
    async fn drop_unused_documents(&self) -> Result<(), StoreError>;

    /// Some pieces that this model has not read yet.
    async fn unread_pieces(&self, model: &str, most: u32) -> Result<Vec<Unread>, StoreError>;

    /// What the model made of some pieces. Pieces that were deleted meanwhile are skipped.
    async fn save_meanings(&self, model: &str, read: &[Meaning]) -> Result<(), StoreError>;

    /// The last message of this conversation whose pieces are saved.
    async fn last_remembered(&self, session: SessionId) -> Result<Option<Seq>, StoreError>;

    /// Saves the pieces of some messages, so that they can be searched. They go away with the conversation.
    async fn remember(
        &self,
        session: SessionId,
        messages: &[(Seq, Vec<String>)],
    ) -> Result<(), StoreError>;

    /// These pieces of messages, in this order. Missing ones are left out.
    async fn message_pieces(&self, ids: &[Uuid]) -> Result<Vec<MessagePiece>, StoreError>;

    /// The pieces that have words of the question, the best first.
    async fn find_by_words(
        &self,
        within: SearchIn<'_>,
        question: &str,
        most: u32,
    ) -> Result<Vec<Uuid>, StoreError>;

    /// The pieces whose meaning is the nearest, the best first.
    async fn find_by_meaning(
        &self,
        within: SearchIn<'_>,
        model: &str,
        question: &[f32],
        most: u32,
    ) -> Result<Vec<Uuid>, StoreError>;

    /// What there is to read, in this order. Missing documents are left out.
    async fn outlines(&self, ids: &[Uuid]) -> Result<Vec<Outline>, StoreError>;

    /// Everything in a document. If it has pages, `\u{c}` stands between them.
    async fn whole_text(&self, id: Uuid) -> Result<String, StoreError>;

    /// These pieces of documents, in this order. Missing ones are left out.
    async fn pieces(&self, ids: &[Uuid]) -> Result<Vec<Piece>, StoreError>;
}

#[derive(Debug, Clone)]
pub struct NewDocument {
    pub id: Uuid,
    pub title: String,
    /// The name of the file.
    pub source: String,
    /// The same for the same file.
    pub sha256: String,
    pub text: String,
    /// In the order of the text.
    pub pieces: Vec<NewPiece>,
}

#[derive(Debug, Clone)]
pub struct NewPiece {
    pub page: Option<u32>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub id: Uuid,
    pub title: String,
    pub pieces: u32,
    /// How many of them the search model has read.
    pub read: u32,
}

/// A document without its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outline {
    pub document: Uuid,
    pub title: String,
    /// `None` if it has no pages.
    pub last_page: Option<u32>,
    /// The length of its text in bytes.
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unread {
    pub piece: Uuid,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Meaning {
    pub piece: Uuid,
    pub numbers: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub id: Uuid,
    pub document: Uuid,
    pub title: String,
    pub page: Option<u32>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessagePiece {
    pub message: Seq,
    pub text: String,
}
