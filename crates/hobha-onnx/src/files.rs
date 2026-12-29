//! Downloading a model. Every file must be exactly the one that was tried here.

use std::path::Path;
use std::time::Duration;

use futures::StreamExt;
use reqwest::Client;
use sha2::{Digest, Sha256};
use tokio::fs;
use tokio::io::AsyncWriteExt;
use tokio::time::timeout;

/// If nothing arrives for this long, the download has failed.
const SILENCE: Duration = Duration::from_secs(30);

pub struct ModelFile {
    /// Its name on this computer.
    pub name: &'static str,
    pub address: String,
    pub size: u64,
    pub sha256: &'static str,
}

/// Where the files of one model come from.
pub struct Source(pub Vec<ModelFile>);

impl Source {
    /// How many bytes all files have together.
    #[must_use]
    pub fn size(&self) -> u64 {
        self.0.iter().map(|file| file.size).sum()
    }

    /// A file gets its name only after it was checked, so its size is enough here.
    #[must_use]
    pub fn is_in(&self, home: &Path) -> bool {
        let is_here = |file: &ModelFile| {
            let found = std::fs::metadata(home.join(file.name));
            found.is_ok_and(|found| found.len() == file.size)
        };
        self.0.iter().all(is_here)
    }

    /// `so_far` is told how many bytes have come.
    pub async fn download(
        &self,
        home: &Path,
        so_far: &(dyn Fn(u64) + Send + Sync),
    ) -> Result<(), DownloadError> {
        fs::create_dir_all(home).await.map_err(not_saved)?;
        let client = Client::new();
        let mut before = 0;
        for file in &self.0 {
            // What came before a lost connection is kept.
            let here = fs::metadata(home.join(file.name)).await;
            if !here.is_ok_and(|here| here.len() == file.size) {
                file.download(&client, home, &|now| so_far(before + now))
                    .await?;
            }
            before += file.size;
            so_far(before);
        }
        Ok(())
    }
}

impl ModelFile {
    async fn download(
        &self,
        client: &Client,
        home: &Path,
        so_far: &(dyn Fn(u64) + Send + Sync),
    ) -> Result<(), DownloadError> {
        let answer = timeout(SILENCE, client.get(&self.address).send()).await;
        let answer = answer.map_err(not_reached)?.map_err(not_reached)?;
        let answer = answer.error_for_status().map_err(not_reached)?;

        let unfinished = home.join(format!("{}.part", self.name));
        let mut saved = fs::File::create(&unfinished).await.map_err(not_saved)?;
        let mut hash = Sha256::new();
        let mut size = 0;
        let mut parts = answer.bytes_stream();
        while let Some(part) = timeout(SILENCE, parts.next()).await.map_err(not_reached)? {
            let part = part.map_err(not_reached)?;
            size += part.len() as u64;
            if size > self.size {
                return Err(not_the_same("it is too long"));
            }
            hash.update(&part);
            saved.write_all(&part).await.map_err(not_saved)?;
            so_far(size);
        }
        saved.sync_all().await.map_err(not_saved)?;
        drop(saved);
        let hash: String = hash
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        if hash != self.sha256 {
            return Err(not_the_same(&hash));
        }
        fs::rename(&unfinished, home.join(self.name))
            .await
            .map_err(not_saved)
    }
}

/// Why a download did not work, with the technical reason.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DownloadError {
    #[error("not reached: {0}")]
    NotReached(String),
    #[error("not saved: {0}")]
    NotSaved(String),
    /// What came is not what Hobha expects.
    #[error("not the same: {0}")]
    NotTheSame(String),
}

fn not_reached(error: impl std::fmt::Display) -> DownloadError {
    DownloadError::NotReached(error.to_string())
}

fn not_saved(error: std::io::Error) -> DownloadError {
    DownloadError::NotSaved(error.to_string())
}

fn not_the_same(details: &str) -> DownloadError {
    DownloadError::NotTheSame(details.to_owned())
}
