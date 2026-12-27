//! The one folder that agents may write into (TOOL-05, SEC-05).

use std::io::{ErrorKind, Read, Write};
use std::path::PathBuf;
use std::{fs, io};

use cap_std::ambient_authority;
use cap_std::fs::{Dir, OpenOptions};

/// The most files in the folder (the owner's decision).
pub const MOST_FILES: usize = 100;
/// The most in one file, in bytes (the owner's decision).
pub const MOST_LETTERS: usize = 1_000_000;

/// How long a name can be, in bytes. Windows also counts the folders before it.
const LONGEST_NAME: usize = 100;
/// Text that no program runs when the user double-clicks it. So there are no scripts and no web pages.
const ENDINGS: [&str; 10] = [
    "txt", "md", "csv", "tsv", "json", "yaml", "yml", "toml", "tex", "log",
];
/// Windows sees a device in these names, whatever comes after the first dot.
const DEVICES: [&str; 6] = ["con", "prn", "aux", "nul", "com", "lpt"];
/// What a file is called until all of it is there. Agents cannot use the name, because it begins with a dot.
const UNFINISHED: &str = ".writing";

/// A folder with text files. The errors are for the model.
///
/// The names come from models, so two things protect the rest of the computer. A name has to be plain, and
/// `cap-std` opens nothing outside of the folder, also when a link in it leads out.
#[derive(Debug, Clone)]
pub struct Workspace {
    folder: PathBuf,
}

impl Workspace {
    /// The folder is made when the first file is written.
    #[must_use]
    pub fn new(folder: PathBuf) -> Workspace {
        Workspace { folder }
    }

    /// The names of the files, in the order of the alphabet.
    #[must_use]
    pub fn files(&self) -> Vec<String> {
        self.open().map_or_else(|_| Vec::new(), |dir| names(&dir))
    }

    /// Says whether there was a file with this name, which is replaced.
    pub fn write(&self, name: &str, text: &str) -> Result<bool, String> {
        check_name(name)?;
        if text.len() > MOST_LETTERS {
            return Err(format!(
                "The text is too long. One file can have at most {MOST_LETTERS} letters."
            ));
        }
        fs::create_dir_all(&self.folder).map_err(|error| failed(&error))?;
        let dir = self.open().map_err(|error| failed(&error))?;
        let there = match dir.symlink_metadata(name) {
            Ok(there) if there.is_dir() => return Err("This is the name of a folder.".into()),
            Ok(_) => true,
            Err(error) if error.kind() == ErrorKind::NotFound => false,
            Err(error) => return Err(failed(&error)),
        };
        if !there && names(&dir).len() >= MOST_FILES {
            return Err(format!(
                "There are {MOST_FILES} files already, and that is the most. Replace one of them."
            ));
        }
        write_whole(&dir, name, text).map_err(|error| failed(&error))?;
        Ok(there)
    }

    pub fn read(&self, name: &str) -> Result<String, String> {
        let missing = || "There is no such file.".to_owned();
        let dir = self.open().map_err(|_| missing())?;
        // So a name can only be one that the folder has, and never a path.
        if !names(&dir).iter().any(|there| there == name) {
            return Err(missing());
        }
        let file = dir.open(name).map_err(|error| failed(&error))?;
        let mut bytes = Vec::new();
        let read = file.take(MOST_LETTERS as u64 + 1).read_to_end(&mut bytes);
        read.map_err(|error| failed(&error))?;
        if bytes.len() > MOST_LETTERS {
            return Err("This file is too long to be read.".into());
        }
        String::from_utf8(bytes).map_err(|_| "This is not a text file.".into())
    }

    fn open(&self) -> io::Result<Dir> {
        Dir::open_ambient_dir(&self.folder, ambient_authority())
    }
}

/// Writes next to the old file and then takes its place, so that nobody ever finds half a file. Taking the
/// place of a link does not touch what the link leads to.
fn write_whole(dir: &Dir, name: &str, text: &str) -> io::Result<()> {
    match dir.remove_file(UNFINISHED) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    // `create_new` fails if there is anything with this name, also a link.
    let options = OpenOptions::new().write(true).create_new(true).clone();
    let mut file = dir.open_with(UNFINISHED, &options)?;
    file.write_all(text.as_bytes())?;
    drop(file); // Windows does not rename an open file
    dir.rename(UNFINISHED, dir, name)
}

/// Only real files, without links and folders.
fn names(dir: &Dir) -> Vec<String> {
    let entries = dir.entries().into_iter().flatten().flatten();
    let files = entries.filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()));
    let names = files.filter_map(|entry| entry.file_name().into_string().ok());
    let mut names: Vec<String> = names.filter(|name| !name.starts_with('.')).collect();
    names.sort_unstable();
    names
}

/// The same names are refused on every system, so that a folder can move from one to another.
fn check_name(name: &str) -> Result<(), String> {
    let plain = |letter: char| letter.is_alphanumeric() || " -_.,()+&'".contains(letter);
    let tidy = !name.starts_with(['.', ' ']) && !name.ends_with(['.', ' ']);
    if name.is_empty() || name.len() > LONGEST_NAME || !tidy || !name.chars().all(plain) {
        return Err(format!(
            "Use a short, simple name without folders, such as \"plan.md\". It can have letters, digits, spaces \
             and -_.,()+&', at most {LONGEST_NAME} in all."
        ));
    }
    let ending = name
        .rsplit_once('.')
        .map(|(_, ending)| ending.to_lowercase());
    if !ending.is_some_and(|ending| ENDINGS.contains(&ending.as_str())) {
        return Err(format!(
            "Only text files can be written. The name has to end with .{}.",
            ENDINGS.join(", .")
        ));
    }
    let start = name.split('.').next().unwrap_or_default();
    let start = start.trim_end().to_lowercase();
    // "com1" and also "com¹", which is the same for Windows.
    let word = start.trim_end_matches(char::is_numeric);
    if DEVICES.contains(&word) && start.chars().count() <= 4 {
        return Err("Windows does not allow this name. Use another one.".into());
    }
    Ok(())
}

/// The details may have the path of the folder, with the name of the user in it. A model has no use for that.
fn failed(error: &io::Error) -> String {
    eprintln!("An agent's file cannot be used: {error}");
    "The file cannot be used now. It may be open in another program.".into()
}
