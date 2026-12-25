use std::env;

use sqlx::{AssertSqlSafe, Connection, Executor, PgConnection};
use uuid::Uuid;

/// Runs a test in a new, empty database, and deletes the database afterwards even if it fails.
pub async fn with_database<F, T>(test: F)
where
    F: FnOnce(String) -> T,
    T: Future<Output = ()> + Send + 'static,
{
    let server = env::var("HOBHA_DATABASE_URL").expect("HOBHA_DATABASE_URL, see compose.yaml");
    let name = format!("hobha_test_{}", Uuid::new_v4().simple());
    let mut admin = PgConnection::connect(&server).await.unwrap();
    let create = format!("CREATE DATABASE {name}");
    admin.execute(AssertSqlSafe(create)).await.unwrap();

    let (before_name, _) = server.rsplit_once('/').unwrap();
    let result = tokio::spawn(test(format!("{before_name}/{name}"))).await;

    let drop = format!("DROP DATABASE {name} WITH (FORCE)");
    admin.execute(AssertSqlSafe(drop)).await.unwrap();
    if let Err(failure) = result {
        std::panic::resume_unwind(failure.into_panic());
    }
}
