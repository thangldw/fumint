use std::io::Write;
use std::process::{Command, Stdio};

fn run(args: &[&str], stdin: &str) -> (i32, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_fumint"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
    )
}

#[test]
fn exit_codes_and_fix() {
    assert_eq!(run(&["--lang=vi"], "Sách của tôi.").0, 0);
    assert_eq!(run(&["--lang=vi"], "Sách cuả tôi.").0, 1);
    assert_eq!(run(&["--bogus"], "").0, 2);
    assert_eq!(
        run(&["--lang=vi", "--fix"], "Sách cuả tôi  đẹp."),
        (0, "Sách của tôi đẹp.".into())
    );
    assert_eq!(
        run(&["--lang=vi", "--disable=tone_placement"], "Sách cuả tôi.").0,
        0
    );
}

#[test]
fn json_output() {
    let (code, out) = run(&["--lang=vi", "--format=json"], "Sách cuả tôi.");
    assert_eq!(code, 1);
    assert!(
        out.starts_with("[{\"file\":\"-\",\"lang\":\"vi\",\"line\":1,\"column\":6,"),
        "{out}"
    );
    assert!(
        out.contains("\"suggestions\":[{\"kind\":\"replace\",\"text\":\"của\"}]"),
        "{out}"
    );
}
