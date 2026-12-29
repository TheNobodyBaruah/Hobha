//! The search model that runs on this computer. Only this crate knows which library does the work.

mod files;
mod process;

use std::fs;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use fastembed::{
    InitOptionsUserDefined, Pooling, TextEmbedding, TokenizerFiles, UserDefinedEmbeddingModel,
};
use hobha_context::{Embedder, ModelProblem, SearchModel};

use hobha_onnx::{DownloadError, load, usual_threads};
use process::Remote;

pub use hobha_onnx::{ModelFile, Source};
pub use process::{SEARCH_MODEL, answer};

/// Longer texts are cut off by the model.
const MOST_TOKENS: usize = 512;
/// More texts at once are hardly faster, and need more memory.
const TOGETHER: usize = 8;
/// `multilingual-e5-small`, made smaller. `docs/DECISIONS.md` compares it with the original.
pub struct LocalModel {
    /// It must call [`answer`] when it is started with [`SEARCH_MODEL`].
    program: PathBuf,
    /// The folder with ONNX Runtime. Only Windows needs it.
    runtime: PathBuf,
    /// Where the model is, or will be.
    home: PathBuf,
    source: Source,
}

impl LocalModel {
    #[must_use]
    pub fn new(program: PathBuf, runtime: PathBuf, home: PathBuf) -> LocalModel {
        LocalModel {
            program,
            runtime,
            home,
            source: files::usual(),
        }
    }

    /// For tests, which have their own files.
    #[must_use]
    pub fn with_source(self, source: Source) -> LocalModel {
        LocalModel { source, ..self }
    }
}

#[async_trait]
impl SearchModel for LocalModel {
    fn name(&self) -> &'static str {
        "multilingual-e5-small, quantized"
    }

    fn size(&self) -> u64 {
        self.source.size()
    }

    fn is_here(&self) -> bool {
        self.source.is_in(&self.home)
    }

    async fn download(&self, so_far: &(dyn Fn(u64) + Send + Sync)) -> Result<(), ModelProblem> {
        let done = self.source.download(&self.home, so_far).await;
        done.map_err(not_here)
    }

    fn open(&self) -> Result<Box<dyn Embedder>, ModelProblem> {
        let helper = Remote::start(&self.program, &self.runtime, &self.home)?;
        Ok(Box::new(helper))
    }
}

/// Opens the model in this process, which can be done only once. The app uses [`LocalModel`].
pub fn open_here(runtime: &Path, home: &Path) -> Result<Box<dyn Embedder>, ModelProblem> {
    Ok(Box::new(Open::read(runtime, home, usual_threads())?))
}

struct Open(TextEmbedding);

impl Open {
    fn read(runtime: &Path, home: &Path, threads: usize) -> Result<Open, ModelProblem> {
        let runtime = load(runtime).map_err(broken)?.build();
        let read = |name: &str| {
            fs::read(home.join(name)).map_err(|error| broken(format!("{name}: {error}")))
        };
        let tokenizer = TokenizerFiles {
            tokenizer_file: read("tokenizer.json")?,
            config_file: read("config.json")?,
            special_tokens_map_file: read("special_tokens_map.json")?,
            tokenizer_config_file: read("tokenizer_config.json")?,
        };
        let model = UserDefinedEmbeddingModel::new(read("model.onnx")?, tokenizer)
            .with_pooling(Pooling::Mean);
        let options = InitOptionsUserDefined::new()
            .with_environment(runtime.map_err(broken)?)
            .with_max_length(MOST_TOKENS)
            .with_intra_threads(threads);
        let open = TextEmbedding::try_new_from_user_defined(model, options);
        Ok(Open(open.map_err(broken)?))
    }

    /// The model was trained with a word before each text that says what it is.
    fn embed(&mut self, what: &str, texts: &[String]) -> Result<Vec<Vec<f32>>, ModelProblem> {
        let marked: Vec<String> = texts.iter().map(|text| format!("{what}: {text}")).collect();
        self.0.embed(&marked, Some(TOGETHER)).map_err(broken)
    }
}

impl Embedder for Open {
    fn passages(&mut self, texts: &[String]) -> Result<Vec<Vec<f32>>, ModelProblem> {
        self.embed("passage", texts)
    }

    fn question(&mut self, text: &str) -> Result<Vec<f32>, ModelProblem> {
        let mut one = self.embed("query", &[text.to_owned()])?;
        one.pop().ok_or_else(|| broken("no answer"))
    }
}

fn broken(error: impl std::fmt::Display) -> ModelProblem {
    ModelProblem {
        message: "The search model could not be used.",
        details: error.to_string(),
    }
}

fn not_here(error: DownloadError) -> ModelProblem {
    let (message, details) = match error {
        DownloadError::NotReached(why) => (
            "The search model could not be downloaded. Is this computer online?",
            why,
        ),
        DownloadError::NotSaved(why) => (
            "The search model could not be saved. Is there enough space?",
            why,
        ),
        DownloadError::NotTheSame(why) => (
            "What was downloaded is not the search model that Hobha expects, so it was not used.",
            why,
        ),
    };
    ModelProblem { message, details }
}
