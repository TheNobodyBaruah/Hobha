//! The files of the voices: Kokoro-82M in its small version, and ten voices for it.

use hobha_domain::Voice;
use hobha_onnx::{ModelFile, Source};

pub(crate) const MODEL: &str = "model_quantized.onnx";
pub(crate) const SIGNS: &str = "tokenizer.json";

/// Its file on this computer, and what it is checked against. `None` for a voice that does not run here.
fn file(voice: Voice) -> Option<(&'static str, &'static str)> {
    Some(match voice {
        Voice::Heart => (
            "af_heart.bin",
            "d583ccff3cdca2f7fae535cb998ac07e9fcb90f09737b9a41fa2734ec44a8f0b",
        ),
        Voice::Bella => (
            "af_bella.bin",
            "f69d836209b78eb8c66e75e3cda491e26ea838a3674257e9d4e5703cbaf55c8b",
        ),
        Voice::Nicole => (
            "af_nicole.bin",
            "cd2191ab31b914ed7b318416b0e4440fdf392ddad9106a060819aa600a64f59a",
        ),
        Voice::Aoede => (
            "af_aoede.bin",
            "4a004c33430762e2461eedb2013fad808ef4ab3121f5300f554476caf58d8361",
        ),
        Voice::Kore => (
            "af_kore.bin",
            "9be5221b6a941c04b561959b8ff0b06e809444dcc4ab7e75a7b23606f691819e",
        ),
        Voice::Sarah => (
            "af_sarah.bin",
            "4409fbc125afabacc615d94db5398d847006a737b0247d6892b7a9a0007a2f0a",
        ),
        Voice::Emma => (
            "bf_emma.bin",
            "669fe0647f9dd04fcab92f1439a40eeb4c8b4ab1f82e4996fe3d918ce4a63b73",
        ),
        Voice::Fenrir => (
            "am_fenrir.bin",
            "c27989f741f7ee34d273a39d8a595cc0837d35f5ced9a29b7cc162614616df43",
        ),
        Voice::Michael => (
            "am_michael.bin",
            "1d1f21dd8da39c30705cd4c75d039d265e9bc4a2a93ed09bc9e1b1225eb95ba1",
        ),
        Voice::Puck => (
            "am_puck.bin",
            "fcf73c989033e9233e0b98713eca600c8c74dcc1614b37009d5450ff4a2274a0",
        ),
        _ => return None,
    })
}

pub(crate) fn name(voice: Voice) -> Option<&'static str> {
    Some(file(voice)?.0)
}

pub(crate) fn not_here(voice: Voice) -> String {
    format!("{} does not run on this computer", voice.name())
}

/// The address names one fixed state of the files, so they do not change there.
pub(crate) fn usual() -> Source {
    const FROM: &str = "https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX/resolve/1939ad2a8e416c0acfeecc08a694d14ef25f2231";
    let mut files = vec![
        ModelFile {
            name: SIGNS,
            address: format!("{FROM}/{SIGNS}"),
            size: 3_497,
            sha256: "77a02c8e164413299b4b4c403b14f8e0e1c1b727db4d46a09d6327b861060a34",
        },
        ModelFile {
            name: MODEL,
            address: format!("{FROM}/onnx/{MODEL}"),
            size: 92_361_116,
            sha256: "fbae9257e1e05ffc727e951ef9b9c98418e6d79f1c9b6b13bd59f5c9028a1478",
        },
    ];
    files.extend(
        Voice::LOCAL
            .into_iter()
            .filter_map(file)
            .map(|(name, sha256)| ModelFile {
                name,
                address: format!("{FROM}/voices/{name}"),
                size: 522_240,
                sha256,
            }),
    );
    Source(files)
}
