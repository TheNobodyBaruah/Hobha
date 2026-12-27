//! Downloading the model. Every file must be exactly the one that was tried here.

use std::path::Path;
use std::time::Duration;

use futures::StreamExt;
use hobha_context::ModelProblem;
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
    /// Each address names one fixed state of the files, so they do not change there.
    #[must_use]
    pub fn usual() -> Source {
        const SMALL: &str = "https://huggingface.co/Xenova/multilingual-e5-small/resolve/761b726dd34fb83930e26aab4e9ac3899aa1fa78";
        const ORIGINAL: &str = "https://huggingface.co/intfloat/multilingual-e5-small/resolve/614241f622f53c4eeff9890bdc4f31cfecc418b3";
        let file = |name, from: &str, path: &str, size, sha256| ModelFile {
            name,
            address: format!("{from}/{path}"),
            size,
            sha256,
        };
        Source(vec![
            file(
                "config.json",
                ORIGINAL,
                "config.json",
                655,
                "69137736cab8b8903a07fe8afaafdda25aac55415a12a55d1bffa9f581abf959",
            ),
            file(
                "special_tokens_map.json",
                ORIGINAL,
                "special_tokens_map.json",
                167,
                "d05497f1da52c5e09554c0cd874037a083e1dc1b9cfd48034d1c717f1afc07a7",
            ),
            file(
                "tokenizer_config.json",
                ORIGINAL,
                "tokenizer_config.json",
                443,
                "a1d6bc8734a6f635dc158508bef000f8e2e5a759c7d92f984b2c86e5ff53425b",
            ),
            file(
                "tokenizer.json",
                ORIGINAL,
                "tokenizer.json",
                17_082_730,
                "0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39",
            ),
            file(
                "model.onnx",
                SMALL,
                "onnx/model_quantized.onnx",
                118_308_185,
                "f80102d3f2a1229f387d3c81909990d8945513e347b0eab049f7de3c6f98c193",
            ),
        ])
    }

    pub(crate) fn size(&self) -> u64 {
        self.0.iter().map(|file| file.size).sum()
    }

    /// A file gets its name only after it was checked, so its size is enough here.
    pub(crate) fn is_in(&self, home: &Path) -> bool {
        let is_here = |file: &ModelFile| {
            let found = std::fs::metadata(home.join(file.name));
            found.is_ok_and(|found| found.len() == file.size)
        };
        self.0.iter().all(is_here)
    }

    pub(crate) async fn download(
        &self,
        home: &Path,
        so_far: &(dyn Fn(u64) + Send + Sync),
    ) -> Result<(), ModelProblem> {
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
    ) -> Result<(), ModelProblem> {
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

fn not_reached(error: impl std::fmt::Display) -> ModelProblem {
    ModelProblem {
        message: "The search model could not be downloaded. Is this computer online?",
        details: error.to_string(),
    }
}

fn not_saved(error: std::io::Error) -> ModelProblem {
    ModelProblem {
        message: "The search model could not be saved. Is there enough space?",
        details: error.to_string(),
    }
}

fn not_the_same(details: &str) -> ModelProblem {
    ModelProblem {
        message: "What was downloaded is not the search model that Hobha expects, so it was not used.",
        details: details.to_owned(),
    }
}
