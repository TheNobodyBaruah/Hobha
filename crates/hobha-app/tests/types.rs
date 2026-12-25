//! The window's TypeScript types are written from the Rust types.

use std::path::Path;

use hobha_app::{Connection, OpenProblem};
use ts_rs::{Config, TS};

/// The other types come from the same kind of test in `hobha-server`.
#[test]
fn prd_10_the_typescript_types_of_the_window_are_written() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/src/generated");
    let config = Config::new().with_out_dir(folder);
    Connection::export_all(&config).unwrap();
    OpenProblem::export_all(&config).unwrap();
}
