//! The search model that runs on this computer. Only this crate knows which library does the work.

mod files;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread::available_parallelism;

use async_trait::async_trait;
use fastembed::{
    InitOptionsUserDefined, Pooling, TextEmbedding, TokenizerFiles, UserDefinedEmbeddingModel,
};
use hobha_context::{Embedder, ModelProblem, SearchModel};

use ort::environment::Environment;

pub use files::{ModelFile, Source};

/// Longer texts are cut off by the model.
const MOST_TOKENS: usize = 512;
/// More texts at once are hardly faster, and need more memory.
const TOGETHER: usize = 8;
/// The name of ONNX Runtime's file.
const RUNTIME: &str = if cfg!(windows) {
    "onnxruntime.dll"
} else if cfg!(target_os = "macos") {
    "libonnxruntime.dylib"
} else {
    "libonnxruntime.so"
};

/// `multilingual-e5-small`, made smaller. `docs/DECISIONS.md` compares it with the original.
pub struct LocalModel {
    /// The folder with ONNX Runtime.
    runtime: PathBuf,
    /// Where the model is, or will be.
    home: PathBuf,
    source: Source,
}

impl LocalModel {
    #[must_use]
    pub fn new(runtime: PathBuf, home: PathBuf) -> LocalModel {
        LocalModel::from(runtime, home, Source::usual())
    }

    /// For tests, which have their own files.
    #[must_use]
    pub fn from(runtime: PathBuf, home: PathBuf, source: Source) -> LocalModel {
        LocalModel {
            runtime,
            home,
            source,
        }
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
        self.source.download(&self.home, so_far).await
    }

    fn open(&self) -> Result<Box<dyn Embedder>, ModelProblem> {
        // Half of the processor stays free for everything else.
        let threads = available_parallelism().map_or(1, |all| (all.get() / 2).clamp(1, 6));
        Ok(Box::new(Open::read(&self.runtime, &self.home, threads)?))
    }
}

/// ONNX Runtime can be started only once in a program, so the first one stays for good.
static STARTED: Mutex<Option<Environment>> = Mutex::new(None);

fn start(library: &Path) -> Result<Environment, ModelProblem> {
    let mut started = STARTED.lock().map_err(broken)?;
    if let Some(started) = &*started {
        return Ok(started.clone());
    }
    let runtime = ort::init_from(library).map_err(broken)?;
    // On Windows, Microsoft's library reports how it is used, unless it is told not to.
    let runtime = runtime.with_telemetry(false).build().map_err(broken)?;
    Ok(started.insert(runtime).clone())
}

struct Open(TextEmbedding);

impl Open {
    fn read(runtime: &Path, home: &Path, threads: usize) -> Result<Open, ModelProblem> {
        let runtime = start(&runtime.join(RUNTIME))?;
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
            .with_environment(runtime)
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
