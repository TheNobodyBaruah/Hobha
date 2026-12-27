//! Tries a search model by hand, with real files: `cargo run --release -p hobha-embed --example compare --
//! RUNTIME MODEL`, both of them folders. It is not a test, because tests never need a real model.
//!
//! Each question has one passage that answers it, mostly in other words. They hide among passages of the
//! project's own documents.

use std::path::PathBuf;
use std::time::Instant;
use std::{env, fs};

use hobha_context::SearchModel;
use hobha_embed::LocalModel;

const ANSWERS: [(&str, &str); 24] = [
    (
        "How long does the guarantee last?",
        "The manufacturer repairs defects free of charge for twenty-four months after purchase.",
    ),
    (
        "Can I bring my dog?",
        "Pets are welcome in the garden rooms, but not in the restaurant.",
    ),
    (
        "What do I do if the machine gets too hot?",
        "When the temperature warning lights up, switch the device off and let it cool for half an hour.",
    ),
    (
        "Why did the company lose money last year?",
        "The deficit in 2025 was mostly caused by higher energy prices and two closed plants.",
    ),
    (
        "Who is allowed to sign contracts?",
        "Only the managing director and her deputy may enter into agreements on behalf of the firm.",
    ),
    (
        "Is the medicine safe for children?",
        "Patients under twelve years of age must not take these tablets.",
    ),
    (
        "When was the bridge built?",
        "Construction of the river crossing was finished in the spring of 1931.",
    ),
    (
        "How do bees tell each other where flowers are?",
        "Returning foragers perform a waggle dance whose angle shows the direction of the nectar.",
    ),
    (
        "What does the flat cost each month?",
        "The rent is 940 euros, due on the third working day.",
    ),
    (
        "How can I get my password back?",
        "Click on the link below the login form, and we send you an email to choose a new secret word.",
    ),
    (
        "Wie lange dauert die Lieferung?",
        "Bestellungen kommen in der Regel nach drei bis fünf Werktagen bei Ihnen an.",
    ),
    (
        "Darf ich den Vertrag vorzeitig beenden?",
        "Eine Kündigung vor Ablauf der Laufzeit ist nur aus wichtigem Grund möglich.",
    ),
    (
        "Welches Tier schläft am längsten?",
        "Der Koala ruht bis zu zweiundzwanzig Stunden am Tag.",
    ),
    (
        "What did the farmers complain about?",
        "Die Landwirte protestierten gegen die niedrigen Milchpreise.",
    ),
    (
        "बारिश कब शुरू होती है?",
        "मानसून आमतौर पर जून के पहले सप्ताह में केरल पहुँचता है।",
    ),
    (
        "डॉक्टर ने क्या सलाह दी?",
        "चिकित्सक ने मरीज़ को रोज़ आधा घंटा टहलने और कम नमक खाने को कहा।",
    ),
    (
        "How do I cook the rice?",
        "चावल को दो बार धोकर दुगने पानी में पंद्रह मिनट तक पकाएँ।",
    ),
    (
        "চাহ বাগিচা ক'ত আছে?",
        "অসমৰ উজনি অঞ্চলত চাহ খেতি বেছি হয়, বিশেষকৈ ডিব্ৰুগড় আৰু যোৰহাটত।",
    ),
    (
        "গঁড়ক কেনেকৈ সুৰক্ষা দিয়া হয়?",
        "কাজিৰঙাত বনৰক্ষীসকলে চোৰাং চিকাৰীৰ পৰা এশিঙীয়া গঁড় ৰক্ষা কৰে।",
    ),
    (
        "নদীটি কোথায় সাগরে মিশেছে?",
        "পদ্মা ও মেঘনার জলধারা চাঁদপুর পেরিয়ে বঙ্গোপসাগরে পড়ে।",
    ),
    (
        "图书馆几点关门？",
        "阅览室每天开放到晚上九点，周末提前两小时结束。",
    ),
    ("怎样减少用电？", "把旧灯泡换成节能灯，离开房间时关掉空调。"),
    (
        "Why was the train late?",
        "由于大雪，从北京出发的列车晚点了三个小时。",
    ),
    (
        "¿Dónde puedo dejar el coche?",
        "Hay un aparcamiento gratuito detrás de la estación.",
    ),
];

fn main() {
    let mut given = env::args().skip(1);
    let mut folder = || {
        PathBuf::from(
            given
                .next()
                .expect("two folders: ONNX Runtime, and the model"),
        )
    };

    let begun = Instant::now();
    let mut model = LocalModel::new(folder(), folder()).open().unwrap();
    println!(
        "opened in {:.1} s, {} MB",
        begun.elapsed().as_secs_f32(),
        memory()
    );

    let mut passages: Vec<String> = ANSWERS
        .iter()
        .map(|(_, passage)| (*passage).to_owned())
        .collect();
    for file in ["docs/PRD.md", "docs/DECISIONS.md"] {
        let text = fs::read_to_string(file).unwrap();
        let mut piece = String::new();
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            piece.push_str(line);
            piece.push('\n');
            if piece.len() > 900 {
                passages.push(std::mem::take(&mut piece));
            }
        }
    }
    let letters: usize = passages.iter().map(String::len).sum();
    let begun = Instant::now();
    let places = model.passages(&passages).unwrap();
    let took = begun.elapsed().as_secs_f32();
    println!(
        "{} passages, {} KB in {took:.1} s: 10 MB would need {:.0} minutes, {} MB",
        passages.len(),
        letters / 1000,
        took * 10e6 / letters as f32 / 60.0,
        memory()
    );

    // The numbers of a text must not depend on what is worked on at the same time.
    let alone = model.passages(&passages[..1]).unwrap();
    println!(
        "the same alone and in a group: {:.4}",
        alike(&alone[0], &places[0])
    );

    let (mut first, mut in_three, mut in_ten, mut reciprocal) = (0, 0, 0, 0.0);
    for (n, (question, _)) in ANSWERS.iter().enumerate() {
        let asked = &model.question(question).unwrap();
        let right = alike(asked, &places[n]);
        let better: Vec<usize> = (0..places.len())
            .filter(|&i| alike(asked, &places[i]) > right)
            .collect();
        let rank = better.len() + 1;
        first += usize::from(rank == 1);
        in_three += usize::from(rank <= 3);
        in_ten += usize::from(rank <= 10);
        reciprocal += 1.0 / rank as f32;
        if rank > 1 {
            println!("  place {rank}: {question}");
        }
    }
    println!(
        "first {first}, in the first three {in_three}, in the first ten {in_ten} of {}, mean {:.3}",
        ANSWERS.len(),
        reciprocal / ANSWERS.len() as f32
    );
}

/// All of them have the length 1, so this is 1 for the same direction.
fn alike(one: &[f32], other: &[f32]) -> f32 {
    one.iter().zip(other).map(|(a, b)| a * b).sum()
}

/// The most memory this program has used, on Linux.
fn memory() -> u64 {
    let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status
        .lines()
        .find(|line| line.starts_with("VmHWM"))
        .unwrap_or_default();
    line.split_whitespace()
        .nth(1)
        .and_then(|kb| kb.parse::<u64>().ok())
        .unwrap_or(0)
        / 1000
}
