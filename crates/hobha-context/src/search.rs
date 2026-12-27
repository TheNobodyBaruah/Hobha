//! Finding the pieces of documents that fit a question (CTX-02).

use std::collections::HashMap;
use std::hash::Hash;

use async_trait::async_trait;

/// How much the first places count more than the later ones. 60 is the usual number.
const EVEN_OUT: f64 = 60.0;

/// Puts two or more rankings together, the best first. What is high in one of them, or somewhere in all of
/// them, comes out high.
///
/// It looks only at the places. The points behind them cannot be compared, because each search counts in its
/// own way.
#[must_use]
pub fn merge<T: Copy + Eq + Hash>(rankings: &[Vec<T>]) -> Vec<T> {
    let mut points: HashMap<T, f64> = HashMap::new();
    let mut order = Vec::new();
    for ranking in rankings {
        for (place, item) in (1_u32..).zip(ranking) {
            let sum = points.entry(*item).or_insert_with(|| {
                order.push(*item);
                0.0
            });
            *sum += 1.0 / (EVEN_OUT + f64::from(place));
        }
    }
    // Those with the same points stay in the order they came in.
    order.sort_by(|one, other| points[other].total_cmp(&points[one]));
    order
}

/// Turns text into 384 numbers, so that texts with a similar meaning get similar numbers. It keeps the
/// processor busy, so call it only where nobody else waits.
pub trait Embedder: Send {
    fn passages(&mut self, texts: &[String]) -> Result<Vec<Vec<f32>>, ModelProblem>;
    fn question(&mut self, text: &str) -> Result<Vec<f32>, ModelProblem>;
}

/// The files of a search model. The user is asked before they are downloaded.
#[async_trait]
pub trait SearchModel: Send + Sync {
    /// Saved with everything it made, because the numbers of two models cannot be compared.
    fn name(&self) -> &'static str;
    /// How much there is to download, in bytes.
    fn size(&self) -> u64;
    fn is_here(&self) -> bool;
    /// `so_far` is told how many bytes have come.
    async fn download(&self, so_far: &(dyn Fn(u64) + Send + Sync)) -> Result<(), ModelProblem>;
    /// Reads the files, which takes a second or more.
    fn open(&self) -> Result<Box<dyn Embedder>, ModelProblem>;
}

/// In words for the user, and with the technical reason for whoever helps them.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message} ({details})")]
pub struct ModelProblem {
    pub message: &'static str,
    pub details: String,
}
