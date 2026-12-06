#![cfg(feature = "config")]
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
    assert_eq!(run(&["--no-config", "--lang=vi"], "Sách của tôi.").0, 0);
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

#[test]
fn project_config_markdown_and_stats() {
    let dir = std::env::temp_dir().join(format!("fumint-cli-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let cfg = dir.join("c.toml");
    std::fs::write(&cfg, "disabled = [\"spacing\"]\n[severity]\ntone_placement = \"info\"\n[[term]]\nexpected = \"Kubernetes\"\npatterns = [\"k8s\"]\n").unwrap();
    let doc = dir.join("a.md");
    std::fs::write(&doc, "# Sách cuả tôi\n\n`cuả  cuả` ok.\n").unwrap();
    let (cfg, doc) = (
        format!("--config={}", cfg.display()),
        doc.display().to_string(),
    );
    // Only an info-level finding: listed, but the exit status stays 0.
    let (code, out) = run(&[&cfg, "--stats", &doc], "");
    assert_eq!(
        (code, out.as_str()),
        (0, "1\ttone_placement\n1\ttotal (1 file(s))\n")
    );
    assert_eq!(run(&[&cfg, "--lang=vi"], "Dùng k8s nhé.").0, 1);
    assert_eq!(
        run(&[&cfg, "--lang=vi", "--fix"], "Dùng k8s nhé.").1,
        "Dùng Kubernetes nhé."
    );
    assert_eq!(run(&["--config=/nonexistent.toml"], "").0, 2);
}

#[test]
fn github_annotations_and_code_comments() {
    let dir = std::env::temp_dir().join(format!("fumint-cli-gh-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("a,b.py");
    std::fs::write(&src, "x = 'cuả'  # sách cuả tôi\n").unwrap();
    let path = src.display().to_string();
    let (code, out) = run(&["--no-config", "--format=github", &path], "");
    assert_eq!(code, 1);
    let want = format!(
        "::warning file={},line=1,col=19,title=fumint%3A tone_placement::Dấu thanh đặt sai nguyên âm.\n",
        path.replace(',', "%2C")
    );
    assert_eq!(out, want);
    assert_eq!(
        run(
            &["--no-config", "--lang=vi", "--preset=casual"],
            "Mình ko đi."
        )
        .0,
        0
    );
    assert_eq!(
        run(
            &["--no-config", "--lang=vi", "--preset=strict"],
            "Dự án tối ưu nhất."
        )
        .0,
        1
    );
}

#[test]
fn prints_the_version() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_fumint"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        format!("fumint {}", env!("CARGO_PKG_VERSION"))
    );
}
