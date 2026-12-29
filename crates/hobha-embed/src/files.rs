//! The files of the search model.

use hobha_onnx::{ModelFile, Source};

/// Each address names one fixed state of the files, so they do not change there.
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
