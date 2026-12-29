//! Does the helper with the voices start, and what if something is missing? On Windows, `scripts/get_onnxruntime.py`
//! prepares ONNX Runtime, and `HOBHA_ONNXRUNTIME_DIR` says where it is. The voices themselves are not needed, because
//! tests never use a real model.

use std::path::PathBuf;
use std::{env, fs};

use hobha_domain::Voice;
use hobha_voice::{Kokoro, LocalVoices, SpeechSynth, VOICES, answer};

fn main() {
    let mut given = env::args_os().skip(1);
    if given.next().is_some_and(|first| first == VOICES) {
        answer(given).unwrap();
        return;
    }
    let runtime = env::var_os("HOBHA_ONNXRUNTIME_DIR");
    let has_runtime = cfg!(not(windows)) || runtime.is_some();
    let runtime = PathBuf::from(runtime.unwrap_or_default());
    let home = env::temp_dir().join(format!("hobha-no-voices-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    let tokio = tokio::runtime::Runtime::new().unwrap();
    let speak = |voices: &Kokoro| {
        let answer = tokio.block_on(voices.speak("Hello.", Voice::Heart));
        answer.expect_err("there are no voices").details
    };

    let voices = Kokoro::new(env::current_exe().unwrap(), runtime, home.clone());
    assert_eq!(voices.size(), 97_587_013);
    assert!(!voices.are_here());
    let details = speak(&voices);
    assert!(details.contains("tokenizer.json"), "{details}");
    println!("ok: voi_07 without its files, there is a message and no crash");

    if has_runtime {
        fs::create_dir_all(&home).unwrap();
        fs::write(
            home.join("tokenizer.json"),
            r#"{"model":{"vocab":{"a":1}}}"#,
        )
        .unwrap();
        fs::write(home.join("model_quantized.onnx"), "not a model").unwrap();
        for _ in 0..2 {
            let details = speak(&voices);
            // It got as far as ONNX Runtime, which refuses this file.
            assert!(!details.contains("tokenizer.json"), "{details}");
            assert!(!details.contains("has ended"), "{details}");
        }
        fs::remove_dir_all(&home).unwrap();
        println!("ok: voi_02 ONNX Runtime starts, again and again");
    }

    let missing = Kokoro::new("no-such-program".into(), PathBuf::new(), home);
    speak(&missing);
    println!("ok: voi_07 a missing helper is a clear problem");
}
