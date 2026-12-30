//! Make a ZIP from the command line, to compare it with other programs' or to time it:
//!   cargo run --release -p flowzip --example pack -- <archive> <store|fast|normal> <password or ""> <sources…>
use flowzip::pack::{How, Press, start};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let how = How {
        press: match args[1].as_str() {
            "store" => Press::Store,
            "fast" => Press::Fast,
            _ => Press::Normal,
        },
        password: Some(args[2].clone()).filter(|p| !p.is_empty()),
        skip: None,
        ..How::default()
    };
    let began = std::time::Instant::now();
    let made = start(
        args[3..].iter().map(Into::into).collect(),
        args[0].clone().into(),
        how,
    );
    while made.end().is_none() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    println!(
        "{:?}, {} files, {:.1?}",
        made.end(),
        made.files(),
        began.elapsed()
    );
}
