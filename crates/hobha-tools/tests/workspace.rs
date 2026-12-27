//! The folder that agents may write into (TOOL-05, SEC-05). Each test has a real folder of its own.

mod common;

use std::fs;

use common::Folder;
use hobha_tools::{MOST_FILES, MOST_LETTERS, Workspace};

/// A folder with a secret file beside the one that agents may use.
fn workspace() -> (Folder, Workspace) {
    let folder = Folder::new();
    fs::write(folder.path("secret.txt"), "secret").unwrap();
    let workspace = Workspace::new(folder.path("work"));
    (folder, workspace)
}

#[test]
fn tool_05_a_file_is_written_read_and_replaced() {
    let (folder, workspace) = workspace();
    assert_eq!(workspace.files(), Vec::<String>::new()); // the folder is not even there
    assert_eq!(workspace.write("Plan B (new).md", "one"), Ok(false));
    assert_eq!(workspace.write("Plan B (new).md", "two"), Ok(true));
    assert_eq!(workspace.write("Übersicht.txt", "ä\n"), Ok(false));
    assert_eq!(workspace.files(), ["Plan B (new).md", "Übersicht.txt"]);
    assert_eq!(workspace.read("Plan B (new).md").unwrap(), "two");
    assert_eq!(
        fs::read_to_string(folder.path("work/Übersicht.txt")).unwrap(),
        "ä\n"
    );
}

#[test]
fn sec_05_names_that_leave_the_folder_are_refused() {
    let (folder, workspace) = workspace();
    workspace.write("a.txt", "a").unwrap();
    for name in [
        "../secret.txt",
        "..\\secret.txt",
        "a/../../secret.txt",
        "/etc/passwd.txt",
        "\\\\server\\share\\a.txt",
        "C:\\Users\\a.txt",
        "C:a.txt",
        "a.txt:hidden.txt",
        "~/a.txt",
        "%APPDATA%.txt",
        "..",
        ".",
        "",
        " ",
        "a\0.txt",
        "a\n.txt",
        "a\u{202e}txt.md",
        "a?.txt",
        "a*.txt",
        ".hidden.txt",
    ] {
        assert!(workspace.write(name, "bad").is_err(), "{name:?}");
        assert!(workspace.read(name).is_err(), "{name:?}");
    }
    assert_eq!(workspace.files(), ["a.txt"]);
    assert_eq!(
        fs::read_to_string(folder.path("secret.txt")).unwrap(),
        "secret"
    );
    let beside = fs::read_dir(folder.path("")).unwrap().count();
    assert_eq!(beside, 2); // the secret and the folder
}

/// Windows gives some names a meaning, and does something with some files when they are only looked at or
/// double-clicked. The same names are refused on every system.
#[test]
fn sec_05_names_with_a_meaning_are_refused() {
    let (_folder, workspace) = workspace();
    for name in [
        "CON.txt",
        "nul.txt",
        "Com1.txt",
        "com¹.md",
        "LPT9.tar.txt",
        "aux .txt",
        "a.txt.",
        "a.txt ",
        "desktop.ini",
        "run.bat",
        "run.exe",
        "page.html",
        "picture.svg",
        "link.url",
        "script.js",
        "report.pdf",
        "no ending",
    ] {
        assert!(workspace.write(name, "bad").is_err(), "{name:?}");
    }
    assert!(
        workspace
            .write(&format!("{}.txt", "a".repeat(200)), "bad")
            .is_err()
    );
    assert_eq!(workspace.files(), Vec::<String>::new());
    assert_eq!(workspace.write("Console.TXT", "good"), Ok(false));
}

#[cfg(unix)]
#[test]
fn sec_05_links_do_not_lead_out_of_the_folder() {
    use std::os::unix::fs::symlink;

    let (folder, workspace) = workspace();
    workspace.write("a.txt", "a").unwrap();
    symlink(folder.path("secret.txt"), folder.path("work/link.txt")).unwrap();
    symlink("../secret.txt", folder.path("work/near.txt")).unwrap();
    symlink(folder.path(""), folder.path("work/up.txt")).unwrap();
    assert_eq!(workspace.files(), ["a.txt"]);
    for name in ["link.txt", "near.txt", "up.txt"] {
        assert!(workspace.read(name).is_err(), "{name}");
    }
    // Writing takes the place of the link, and never goes through it.
    assert!(workspace.write("link.txt", "new").is_ok());
    assert!(workspace.write("near.txt", "new").is_ok());
    assert_eq!(
        fs::read_to_string(folder.path("secret.txt")).unwrap(),
        "secret"
    );
    assert_eq!(workspace.read("link.txt").unwrap(), "new");
    // Also not when the link has the name that Hobha uses while it writes.
    symlink(folder.path("secret.txt"), folder.path("work/.writing")).unwrap();
    assert!(workspace.write("b.txt", "b").is_ok());
    assert_eq!(
        fs::read_to_string(folder.path("secret.txt")).unwrap(),
        "secret"
    );
}

#[test]
fn tool_05_a_folder_has_limits() {
    let (_folder, workspace) = workspace();
    let long = "a".repeat(MOST_LETTERS);
    assert_eq!(workspace.write("long.txt", &long), Ok(false));
    assert!(workspace.write("longer.txt", &format!("{long}a")).is_err());
    for n in 1..MOST_FILES {
        workspace.write(&format!("{n}.txt"), "").unwrap();
    }
    assert!(workspace.write("one more.txt", "").is_err());
    assert_eq!(workspace.write("1.txt", "again"), Ok(true)); // one that is there already
    assert_eq!(workspace.files().len(), MOST_FILES);
}

/// `bash` will be able to put anything there.
#[test]
fn sec_05_only_text_files_are_read() {
    let (folder, workspace) = workspace();
    fs::create_dir_all(folder.path("work/folder.txt")).unwrap();
    fs::write(folder.path("work/picture.txt"), [0xff, 0xfe, 0, 1]).unwrap();
    fs::write(folder.path("work/huge.txt"), vec![b'a'; MOST_LETTERS + 1]).unwrap();
    for name in ["folder.txt", "picture.txt", "huge.txt", "missing.txt"] {
        assert!(workspace.read(name).is_err(), "{name}");
    }
    assert!(workspace.write("folder.txt", "a").is_err());
}
