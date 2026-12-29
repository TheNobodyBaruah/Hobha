//! A helper that never answers, one that ends, and one that sends bytes. This program starts itself as all of them.

use std::io::{self, BufRead, Write};
use std::path::Path;
use std::time::{Duration, Instant};
use std::{env, thread};

use hobha_onnx::{Helper, say};

fn main() {
    if env::args().nth(1).as_deref() == Some("--helper") {
        return be_a_helper();
    }
    let start = || {
        let nowhere = Path::new("");
        Helper::start(&env::current_exe().unwrap(), "--helper", nowhere, nowhere).unwrap()
    };
    let long = Duration::from_secs(20);

    let mut helper = start();
    let bytes = helper.within(long, |helper| {
        helper.ask(&"bytes").unwrap();
        let count: usize = helper.answer().unwrap();
        helper.bytes(count).unwrap()
    });
    assert_eq!(bytes, [10, 0, 13, 255]); // also a line break, which means nothing among bytes
    println!("ok: voi_07 an answer with bytes");

    let mut helper = start();
    helper.ask(&"end").unwrap();
    assert!(helper.answer::<usize>().is_err());
    println!("ok: voi_07 a helper that ends is a problem, and not a crash");

    let mut helper = start();
    let began = Instant::now();
    let answer = helper.within(Duration::from_millis(300), |helper| {
        helper.ask(&"sleep").unwrap();
        helper.answer::<usize>()
    });
    assert!(answer.is_err());
    assert!(began.elapsed() < Duration::from_secs(10));
    println!("ok: voi_07 a helper that never answers is ended");
}

fn be_a_helper() {
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        match line.unwrap().as_str() {
            r#""bytes""# => {
                say(&mut out, &4).unwrap();
                out.write_all(&[10, 0, 13, 255]).unwrap();
                out.flush().unwrap();
            }
            r#""sleep""# => thread::sleep(Duration::from_secs(60)),
            _ => return,
        }
    }
}
