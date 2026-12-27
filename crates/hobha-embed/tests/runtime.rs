//! Does ONNX Runtime start here? `scripts/get_onnxruntime.py` prepares it, and `HOBHA_ONNXRUNTIME_DIR` says
//! where it is. The model itself is not needed, because tests never use a real one.

use std::env;

use hobha_context::SearchModel;
use hobha_embed::LocalModel;

#[test]
#[ignore = "needs HOBHA_ONNXRUNTIME_DIR"]
fn ctx_02_the_program_part_for_the_model_starts() {
    let runtime = env::var_os("HOBHA_ONNXRUNTIME_DIR").unwrap();
    let nowhere = env::temp_dir().join("hobha-no-model");
    let model = LocalModel::new(runtime.into(), nowhere);
    // Twice, because it can be started only once in a program, and Hobha opens the model again and again.
    for _ in 0..2 {
        let problem = model.open().err().expect("there is no model");
        // It got as far as the files of the model.
        assert!(problem.details.contains(".json: "), "{problem}");
    }
}
