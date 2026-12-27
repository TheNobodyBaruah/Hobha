//! The files that agents write, in one folder for each conversation (TOOL-05).

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::{fs, mem};

use hobha_domain::SessionId;
use hobha_tools::Workspace;
use tokio::task::spawn_blocking;

use crate::problem::{Problem, Reason};

/// What the name of a folder ends with once its conversation is being deleted.
const DELETED: &str = "deleted";

#[derive(Debug, Clone)]
pub struct Workspaces {
    home: PathBuf,
}

impl Workspaces {
    pub fn new(home: PathBuf) -> Workspaces {
        Workspaces { home }
    }

    pub fn folder(&self, id: SessionId) -> PathBuf {
        self.home.join(id.0.to_string())
    }

    pub fn of(&self, id: SessionId) -> Workspace {
        Workspace::new(self.folder(id))
    }

    /// How many files there are.
    pub async fn count(&self, id: SessionId) -> u32 {
        let workspace = self.of(id);
        let count = spawn_blocking(move || workspace.files().len()).await;
        u32::try_from(count.unwrap_or_default()).unwrap_or(u32::MAX)
    }

    /// Finishes what a crash has interrupted. It touches only folders that were being deleted. One without a
    /// conversation stays, because its conversation may be in another database.
    pub async fn clean_up(&self) {
        let home = self.home.clone();
        let work = move || {
            for entry in fs::read_dir(home).into_iter().flatten().flatten() {
                let folder = entry.path();
                if folder.extension().is_some_and(|end| end == DELETED) {
                    remove(&folder);
                }
            }
        };
        let _ = spawn_blocking(work).await;
    }

    /// Takes the folder away, so that it can be deleted together with its conversation. If a file in it is open
    /// in another program, Windows refuses this, and then nothing is deleted.
    pub async fn set_aside(&self, id: SessionId) -> Result<Aside, Problem> {
        let folder = self.folder(id);
        let aside = folder.with_extension(DELETED);
        let moved = {
            let (folder, aside) = (folder.clone(), aside.clone());
            spawn_blocking(move || fs::rename(folder, aside)).await
        };
        match moved.unwrap_or_else(|crash| Err(io::Error::other(crash))) {
            Ok(()) => Ok(Aside(Some((folder, aside)))),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Aside(None)),
            Err(error) => {
                eprintln!("The files of a conversation cannot be deleted: {error}");
                Err(Problem::new(
                    Reason::FilesInUse,
                    "The files that agents wrote cannot be deleted now. Close them in other programs, and try again. \
                     Nothing was deleted.",
                ))
            }
        }
    }
}

/// A folder that waits for its end. If nobody calls `delete`, it goes back to its place.
pub struct Aside(Option<(PathBuf, PathBuf)>);

impl Aside {
    pub async fn delete(mut self) {
        if let Some((_, aside)) = mem::take(&mut self.0) {
            let _ = spawn_blocking(move || remove(&aside)).await;
        }
    }
}

impl Drop for Aside {
    fn drop(&mut self) {
        if let Some((folder, aside)) = &self.0
            && let Err(error) = fs::rename(aside, folder)
        {
            eprintln!("The files of a conversation could not be put back: {error}");
        }
    }
}

/// Links in it are deleted, and not what they lead to. What is left is tried again at the next start.
fn remove(folder: &Path) {
    if let Err(error) = fs::remove_dir_all(folder) {
        eprintln!("Files of a deleted conversation are left: {error}");
    }
}

#[cfg(test)]
mod tests {
    use std::env;

    use uuid::Uuid;

    use super::*;

    #[tokio::test]
    async fn hist_08_only_folders_that_were_being_deleted_go_away() {
        let home = env::temp_dir().join(format!("hobha-{}", Uuid::new_v4()));
        let all = Workspaces::new(home.clone());
        let [kept, deleted, unknown] = [1, 2, 3].map(|n| SessionId(Uuid::from_u128(n)));
        for id in [kept, deleted, unknown] {
            all.of(id).write("a.txt", "a").unwrap();
        }
        // The database refused, so the folder comes back.
        drop(all.set_aside(kept).await.ok().unwrap());
        // Hobha crashed in the middle of it.
        mem::forget(all.set_aside(deleted).await.ok().unwrap());
        all.clean_up().await;
        assert_eq!(all.count(kept).await, 1);
        assert_eq!(all.count(unknown).await, 1);
        assert_eq!(fs::read_dir(&home).unwrap().count(), 2);

        all.set_aside(kept).await.ok().unwrap().delete().await;
        assert_eq!(all.count(kept).await, 0);
        // One that never had any files.
        let none = SessionId(Uuid::from_u128(4));
        all.set_aside(none).await.ok().unwrap().delete().await;
        assert_eq!(fs::read_dir(&home).unwrap().count(), 1);
        fs::remove_dir_all(home).unwrap();
    }
}
