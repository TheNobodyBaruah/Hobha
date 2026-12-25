//! Runs a command with a new Postgres of its own, and deletes the database afterwards. This is how the
//! database tests run on computers without Docker:
//!
//! `cargo run -p hobha-store --example with_postgres -- cargo test --workspace -- --include-ignored`
//!
//! `HOBHA_POSTGRES_DIR` says where Postgres is; `scripts/get_postgres.py` prepares it.

use std::path::Path;
use std::process::ExitCode;
use std::{env, fs, process};

use hobha_store::{ManagedPostgres, PostgresHome};
use tokio::process::Command;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<ExitCode, Box<dyn std::error::Error>> {
    let mut arguments = env::args_os().skip(1);
    let program = arguments.next().ok_or("give a command to run")?;
    let programs = env::var_os("HOBHA_POSTGRES_DIR").ok_or("set HOBHA_POSTGRES_DIR")?;
    let home = env::temp_dir().join(format!("hobha-with-postgres-{}", process::id()));

    let locked = PostgresHome::lock(&home)?;
    let postgres = ManagedPostgres::start(Path::new(&programs), locked, "hobha").await?;
    let status = Command::new(program)
        .args(arguments)
        .env("HOBHA_DATABASE_URL", postgres.url())
        .status()
        .await;
    postgres.stop().await?;
    // Windows may still be busy with a file. That says nothing about the command.
    let _ = fs::remove_dir_all(&home);
    Ok(if status?.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
