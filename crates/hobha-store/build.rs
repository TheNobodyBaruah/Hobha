//! Builds the crate again when a migration is added, because they are included in the program.

fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
