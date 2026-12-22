use std::io::Write;
use std::process::{Command, Stdio};

use heyawake_kit::{board::Board, puzzlink::encode_code};

#[test]
fn rate_handles_a_single_board_and_a_tsv() {
    let board = Board::new(2, 1, vec![false], vec![], vec![Some(0)]).unwrap();
    let code = encode_code(&board);
    let binary = env!("CARGO_BIN_EXE_heyawake");
    let single = Command::new(binary).args(["rate", &code]).output().unwrap();
    assert!(single.status.success(), "{:?}", single.stderr);
    let line = String::from_utf8(single.stdout).unwrap();
    assert!(line.contains("\"max_level\":1,\"top\":\"基本\""), "{line}");
    assert!(line.contains("\"status\":\"Completed\""));
    let number = |key: &str| -> f64 {
        line.split_once(&format!("\"{key}\":"))
            .unwrap()
            .1
            .split(',')
            .next()
            .unwrap()
            .parse()
            .unwrap()
    };
    let difficulty = number("difficulty");
    assert!((0.50..=5.49).contains(&difficulty));
    assert!((number("rating") - difficulty - 0.5).abs() < 1e-12);

    let mut batch = Command::new(binary)
        .args(["rate", "--tsv", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    write!(
        batch.stdin.take().unwrap(),
        "code\tid\n{code}\ta\n{code}\tb\n"
    )
    .unwrap();
    let output = batch.wait_with_output().unwrap();
    assert!(output.status.success());
    let expected = format!(
        "{{\"id\":\"a\",{}{{\"id\":\"b\",{}",
        line.strip_prefix('{').unwrap(),
        line.strip_prefix('{').unwrap(),
    );
    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
}
