//! Does the helper with the voices start, and what if something is missing? On Windows, `scripts/get_onnxruntime.py`
//! prepares ONNX Runtime, and `HOBHA_ONNXRUNTIME_DIR` says where it is. The voices themselves are not needed, because
//! tests never use a real model.

use std::path::PathBuf;
use std::time::Duration;
use std::{env, fs, io, thread};

use hobha_domain::{Speed, Voice};
use hobha_voice::{Kokoro, LocalVoices, Speech, SpeechSynth, VOICES, answer};

/// In a folder with this name, there is a helper that says nothing.
const PRETEND: &str = "pretend";

fn pretend() {
    let silence = r#"{"Ok":{"sound":0,"unspoken":[]}}"#;
    println!("{silence}");
    for _ in io::stdin().lines() {
        thread::sleep(Duration::from_millis(300));
        println!("{silence}");
    }
}

/// The page can go away while a voice is calculated. The helper must not stay open for good after that.
fn it_closes_when_nobody_needs_it() {
    // Here, waiting takes no time. The clock jumps ahead when there is nothing else to do.
    let mut tokio = tokio::runtime::Builder::new_current_thread();
    let tokio = tokio.enable_all().start_paused(true).build().unwrap();
    for is_given_up in [false, true] {
        let voices = Kokoro::new(env::current_exe().unwrap(), PathBuf::new(), PRETEND.into());
        tokio.block_on(async {
            tokio::select! {
                biased;
                speech = voices.speak("Hello.", Voice::Heart, Speed::Usual) => assert_eq!(speech, Ok(Speech::default())),
                () = tokio::task::yield_now(), if is_given_up => {}
            }
            // It stays open for whoever comes next. This waits until the first one is done.
            assert!(voices.is_open().await);
            tokio::time::sleep(Duration::from_secs(100)).await;
            assert!(voices.is_open().await);
            tokio::time::sleep(Duration::from_secs(30)).await;
            assert!(!voices.is_open().await, "given up: {is_given_up}");
        });
    }
    println!("ok: voi_02 it closes when nobody needs it, also if somebody did not wait");
}

fn main() {
    let mut given = env::args_os().skip(1);
    if given.next().is_some_and(|first| first == VOICES) {
        let folders: Vec<PathBuf> = given.map(PathBuf::from).collect();
        if folders[1].ends_with(PRETEND) {
            pretend();
        } else {
            answer(folders.into_iter().map(Into::into)).unwrap();
        }
        return;
    }
    let runtime = env::var_os("HOBHA_ONNXRUNTIME_DIR");
    let has_runtime = cfg!(not(windows)) || runtime.is_some();
    let runtime = PathBuf::from(runtime.unwrap_or_default());
    let home = env::temp_dir().join(format!("hobha-no-voices-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    let tokio = tokio::runtime::Runtime::new().unwrap();
    let speak = |voices: &Kokoro| {
        let answer = tokio.block_on(voices.speak("Hello.", Voice::Heart, Speed::Usual));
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

    it_closes_when_nobody_needs_it();

    let missing = Kokoro::new("no-such-program".into(), PathBuf::new(), home);
    speak(&missing);
    println!("ok: voi_07 a missing helper is a clear problem");
}
