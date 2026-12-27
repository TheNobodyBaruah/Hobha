//! Does ONNX Runtime start here, in its own process? On Windows, `scripts/get_onnxruntime.py` prepares it, and
//! `HOBHA_ONNXRUNTIME_DIR` says where it is. The model itself is not needed, because tests never use a real one.

use std::env;
use std::path::PathBuf;

use hobha_context::SearchModel;
use hobha_embed::{LocalModel, SEARCH_MODEL, answer};

fn main() {
    let mut given = env::args_os().skip(1);
    if given.next().is_some_and(|first| first == SEARCH_MODEL) {
        answer(given).unwrap();
        return;
    }
    let runtime = env::var_os("HOBHA_ONNXRUNTIME_DIR");
    if cfg!(windows) && runtime.is_none() {
        println!("skipped: it needs HOBHA_ONNXRUNTIME_DIR");
        return;
    }
    let runtime = PathBuf::from(runtime.unwrap_or_default());
    let nowhere = env::temp_dir().join("hobha-no-model");
    let model = LocalModel::new(env::current_exe().unwrap(), runtime, nowhere.clone());
    for _ in 0..2 {
        let problem = model.open().err().expect("there is no model");
        // It got as far as the files of the model.
        assert!(problem.details.contains(".json: "), "{problem}");
    }
    println!("ok: ctx_02 ONNX Runtime starts, again and again");

    let missing = LocalModel::new("no-such-program".into(), PathBuf::new(), nowhere);
    assert!(missing.open().is_err());
    println!("ok: ctx_02 a missing helper is a clear problem");
}
