//! Files on their way into the container and back, as one tar archive.
//!
//! What comes back was made where a model can do what it likes. So it is only read, and nothing is ever unpacked to
//! the disk.

use std::collections::BTreeSet;
use std::io::{self, Read};
use std::path::Component;

use tar::{Archive, Builder, Header};

use crate::{File, Files};

/// A command can make more files than anybody could look at. The folder of the conversation takes only 100.
const MOST_ENTRIES: usize = 1_000;

pub fn pack(files: &[File]) -> io::Result<Vec<u8>> {
    let mut archive = Builder::new(Vec::new());
    for file in files {
        let mut header = Header::new_gnu();
        header.set_size(file.content.len() as u64);
        header.set_mode(0o644);
        archive.append_data(&mut header, &file.name, file.content.as_slice())?;
    }
    archive.into_inner()
}

/// Takes the real files that are directly in the folder. One that is longer than `longest` keeps one byte more than
/// that, so that everybody sees that it is too long.
pub fn unpack(archive: &[u8], longest: usize) -> io::Result<Files> {
    let mut files: Vec<File> = Vec::new();
    let mut left_out = BTreeSet::new();
    for (place, entry) in Archive::new(archive).entries()?.enumerate() {
        if place >= MOST_ENTRIES {
            return Ok(Files::TooMuch);
        }
        let entry = entry?;
        let path = entry.path()?.into_owned();
        let mut parts = path.components().filter(|part| *part != Component::CurDir);
        let Some(Component::Normal(name)) = parts.next() else {
            continue; // the folder itself, or a path that no honest archive has
        };
        // Without this, two names that are not text could look like the same one.
        let Some(name) = name.to_str().map(str::to_owned) else {
            left_out.insert(name.to_string_lossy().into_owned());
            continue;
        };
        let is_direct = parts.next().is_none();
        if !is_direct || !entry.header().entry_type().is_file() {
            left_out.insert(name);
            continue;
        }
        let mut content = Vec::new();
        entry.take(longest as u64 + 1).read_to_end(&mut content)?;
        files.push(File { name, content });
    }
    Ok(Files::There {
        files,
        left_out: left_out.into_iter().collect(),
    })
}

#[cfg(test)]
mod tests {
    use tar::EntryType;

    use super::*;

    fn file(name: &str, content: &str) -> File {
        File {
            name: name.into(),
            content: content.into(),
        }
    }

    #[test]
    fn tool_06_files_come_back_as_they_went_in() {
        let long = format!("{}.txt", "চাহ ".repeat(30));
        let files = vec![file("a b.csv", "1,2\n"), file(&long, "Tea"), file("e", "")];
        let unpacked = unpack(&pack(&files).unwrap(), 100).unwrap();
        let left_out = Vec::new();
        assert_eq!(unpacked, Files::There { files, left_out });
    }

    #[test]
    fn sec_05_only_real_files_of_the_folder_come_back() {
        let mut archive = Builder::new(Vec::new());
        let mut add = |name: &str, kind: EntryType, content: &str| {
            let mut header = Header::new_gnu();
            // Directly, because the library refuses to write such names.
            header.as_mut_bytes()[..name.len()].copy_from_slice(name.as_bytes());
            header.set_entry_type(kind);
            header.set_size(content.len() as u64);
            header.set_mode(0o644);
            if kind == EntryType::Symlink || kind == EntryType::Link {
                header.set_link_name("/etc/passwd").unwrap();
            }
            header.set_cksum();
            archive.append(&header, content.as_bytes()).unwrap();
        };
        add("./", EntryType::Directory, "");
        add("./plan.md", EntryType::Regular, "Tea");
        add("./long.txt", EntryType::Regular, "0123456789");
        add("./link.txt", EntryType::Symlink, "");
        add("./hard.txt", EntryType::Link, "");
        add("./pipe", EntryType::Fifo, "");
        add("./folder/", EntryType::Directory, "");
        add("./folder/inside.txt", EntryType::Regular, "Tea");
        add("../outside.txt", EntryType::Regular, "Tea");
        add("/etc/outside.txt", EntryType::Regular, "Tea");
        let archive = archive.into_inner().unwrap();
        let expected = Files::There {
            files: vec![file("plan.md", "Tea"), file("long.txt", "01234")],
            left_out: ["folder", "hard.txt", "link.txt", "pipe"]
                .map(Into::into)
                .into(),
        };
        assert_eq!(unpack(&archive, 4).unwrap(), expected);
        assert!(unpack(&archive[..700], 4).is_err(), "half an archive");
    }

    #[test]
    fn tool_06_a_folder_with_thousands_of_files_is_too_much() {
        let many = |number: usize| {
            let files: Vec<File> = (0..number).map(|n| file(&format!("{n}.txt"), "")).collect();
            unpack(&pack(&files).unwrap(), 4).unwrap()
        };
        assert!(matches!(many(200), Files::There { files, .. } if files.len() == 200));
        assert_eq!(many(5_000), Files::TooMuch);
    }
}
