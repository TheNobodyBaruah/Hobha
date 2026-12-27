use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use hobha_context::{Embedder, ModelProblem, SearchModel};
use tokio::time::sleep;

/// Stands in for the search model. It knows a few words that mean the same.
#[derive(Default)]
pub struct PretendModel {
    pub is_here: AtomicBool,
    pub is_broken: AtomicBool,
    /// The next question ends in a crash, as if its process had ended.
    pub crashes_once: Arc<AtomicBool>,
    /// How often it was opened.
    pub opened: AtomicUsize,
}

impl PretendModel {
    /// One that was downloaded before.
    #[must_use]
    pub fn here() -> PretendModel {
        PretendModel {
            is_here: AtomicBool::new(true),
            ..PretendModel::default()
        }
    }

    fn check(&self) -> Result<(), ModelProblem> {
        if self.is_broken.load(Ordering::Relaxed) {
            return Err(ModelProblem {
                message: "The pretend model is broken.",
                details: "a test wanted it".into(),
            });
        }
        Ok(())
    }
}

#[async_trait]
impl SearchModel for PretendModel {
    fn name(&self) -> &'static str {
        "pretend"
    }

    fn size(&self) -> u64 {
        100
    }

    fn is_here(&self) -> bool {
        self.is_here.load(Ordering::Relaxed)
    }

    async fn download(&self, so_far: &(dyn Fn(u64) + Send + Sync)) -> Result<(), ModelProblem> {
        so_far(50);
        sleep(Duration::from_millis(300)).await;
        self.check()?;
        self.is_here.store(true, Ordering::Relaxed);
        Ok(())
    }

    fn open(&self) -> Result<Box<dyn Embedder>, ModelProblem> {
        self.check()?;
        self.opened.fetch_add(1, Ordering::Relaxed);
        Ok(Box::new(Meanings {
            crashes_once: self.crashes_once.clone(),
            is_gone: false,
        }))
    }
}

struct Meanings {
    crashes_once: Arc<AtomicBool>,
    is_gone: bool,
}

/// Each line has words that mean the same.
const SAME: [&[&str]; 3] = [
    &["dog", "pet", "hund"],
    &["rent", "cost", "price"],
    &["warm", "hot", "heat"],
];

impl Embedder for Meanings {
    fn passages(&mut self, texts: &[String]) -> Result<Vec<Vec<f32>>, ModelProblem> {
        texts.iter().map(|text| self.question(text)).collect()
    }

    fn question(&mut self, text: &str) -> Result<Vec<f32>, ModelProblem> {
        self.is_gone |= self.crashes_once.swap(false, Ordering::Relaxed);
        if self.is_gone {
            return Err(ModelProblem {
                message: "The pretend model has crashed.",
                details: "a test wanted it".into(),
            });
        }
        let text = text.to_lowercase();
        let mut numbers = vec![0.01; 384];
        for (number, words) in numbers.iter_mut().zip(SAME) {
            if words.iter().any(|word| text.contains(word)) {
                *number = 1.0;
            }
        }
        Ok(numbers)
    }
}
