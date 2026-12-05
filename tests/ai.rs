#![cfg(all(feature = "ai", feature = "config"))]
//! Runs `fumint --ai` / `--rewrite` against a stand-in for a local model server.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

/// An OpenAI-compatible endpoint whose "model" is `answer(system, user)`.
fn serve(answer: fn(&str, &str) -> String) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}/v1", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let (mut len, mut first) = (0, String::new());
            reader.read_line(&mut first).unwrap();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line.trim().is_empty() {
                    break;
                }
                if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap();
                }
            }
            let mut body = vec![0; len];
            reader.read_exact(&mut body).unwrap();
            let req: Value = serde_json::from_slice(&body).unwrap();
            assert!(first.starts_with("POST /v1/chat/completions "), "{first}");
            assert_eq!(req["model"], "test-model");
            let text = answer(
                req["messages"][0]["content"].as_str().unwrap(),
                req["messages"][1]["content"].as_str().unwrap(),
            );
            let reply =
                json!({"choices":[{"message":{"role":"assistant","content":text}}]}).to_string();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                reply.len()
            )
            .unwrap();
        }
    });
    endpoint
}

fn run(args: &[&str], stdin: &str) -> (i32, String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_fumint"))
        .args(["--no-config"])
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A run that refuses its arguments exits without reading its input.
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    let out = child.wait_with_output().unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

fn proofreader(_system: &str, user: &str) -> String {
    match user {
        // A real-word confusion no rule can see, next to a rule finding ("cuả").
        "Tôi đã đọc quyển xách cuả anh ấy." => {
            "Tôi đã đọc quyển sách của anh ấy.".into()
        }
        "以外と簡単な問題だった。" => "意外と簡単な問題だった。".into(),
        "I recieve the principle's letter yesterday." => {
            "I received the principal's letter yesterday.".into()
        }
        // A model that ignores the instructions is not turned into findings.
        "Hôm nay trời đẹp quá." => {
            "Sure! Here is the corrected text: Hôm nay trời rất đẹp.".into()
        }
        other => other.to_string(),
    }
}

#[test]
fn ai_findings_join_the_rule_findings() {
    let endpoint = serve(proofreader);
    let text =
        "Tôi đã đọc quyển xách cuả anh ấy.\n以外と簡単な問題だった。\nHôm nay trời đẹp quá.\n";
    let (code, out, _) = run(
        &[
            "--ai",
            "--ai-model=test-model",
            &format!("--ai-endpoint={endpoint}"),
            "--format=json",
        ],
        text,
    );
    let found: Value = serde_json::from_str(&out).unwrap();
    let got: Vec<(&str, &str, &str)> = found
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["rule"].as_str().unwrap(),
                f["severity"].as_str().unwrap(),
                f["suggestions"][0]["text"].as_str().unwrap_or(""),
            )
        })
        .collect();
    // "cuả" stays with the rule that found it; the model adds only what is new.
    assert_eq!(
        got,
        [
            ("ai", "info", "sách"),
            ("tone_placement", "warning", "của"),
            ("ai", "info", "意"),
        ],
        "{out}"
    );
    assert_eq!(code, 1, "the rule finding still fails the run");

    let (_, fixed, _) = run(
        &[
            "--ai",
            "--ai-model=test-model",
            &format!("--ai-endpoint={endpoint}"),
            "--fix",
        ],
        text,
    );
    assert_eq!(
        fixed,
        "Tôi đã đọc quyển sách của anh ấy.\n意外と簡単な問題だった。\nHôm nay trời đẹp quá.\n"
    );
}

#[test]
fn ai_findings_join_the_english_rules() {
    let endpoint = serve(proofreader);
    let text = "I recieve the principle's letter yesterday.\n";
    let args = |last: &'static str| {
        vec![
            "--ai".to_string(),
            "--ai-model=test-model".to_string(),
            format!("--ai-endpoint={endpoint}"),
            last.to_string(),
        ]
    };
    let json = args("--format=json");
    let (_, out, _) = run(&json.iter().map(String::as_str).collect::<Vec<_>>(), text);
    let found: Value = serde_json::from_str(&out).unwrap();
    let got: Vec<(&str, &str)> = found
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["rule"].as_str().unwrap(),
                f["suggestions"][0]["text"].as_str().unwrap_or(""),
            )
        })
        .collect();
    assert_eq!(got, [("spelling", "receive"), ("ai", "principal")], "{out}");
    let fix = args("--fix");
    let (_, fixed, _) = run(&fix.iter().map(String::as_str).collect::<Vec<_>>(), text);
    // The misspelling has several candidates, so --fix leaves the choice to the writer.
    assert_eq!(fixed, "I recieve the principal's letter yesterday.\n");
}

fn rewriter(system: &str, user: &str) -> String {
    if system.contains("です・ます") {
        format!(
            "<think>keigo</think>{}",
            user.replace("見た。", "拝見しました。")
        )
    } else if system.contains("Restore the diacritics") {
        user.replace("Toi di lam", "Tôi đi làm")
    } else {
        user.to_string()
    }
}

#[test]
fn rewrite_keeps_markup_lines_and_layout() {
    let endpoint = serve(rewriter);
    let args = |style: &str| {
        vec![
            format!("--rewrite={style}"),
            "--ai-model=test-model".to_string(),
            format!("--ai-endpoint={endpoint}"),
            "--markdown".to_string(),
        ]
    };
    let run_style = |style: &str, text: &str| {
        let a = args(style);
        run(&a.iter().map(String::as_str).collect::<Vec<_>>(), text)
    };
    let (code, out, _) = run_style(
        "polite",
        "# 報告\n\n  資料を見た。\n\n`資料を見た。` はコードです。\n",
    );
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "# 報告\n\n  資料を拝見しました。\n\n`資料を見た。` はコードです。\n"
    );
    let (_, out, _) = run_style("diacritics", "Toi di lam roi, anh oi.\n");
    assert_eq!(
        out, "Toi di lam roi, anh oi.\n",
        "no Vietnamese letters: language unknown"
    );
}

#[test]
fn refuses_remote_endpoints_and_reports_a_missing_server() {
    let (code, _, err) = run(
        &[
            "--ai",
            "--ai-model=m",
            "--ai-endpoint=http://192.168.1.5:11434/v1",
        ],
        "Xin chào các bạn.",
    );
    assert_eq!(code, 2);
    assert!(err.contains("not on this machine"), "{err}");
    let (code, _, err) = run(&["--ai"], "Xin chào các bạn.");
    assert_eq!(code, 2);
    assert!(err.contains("no AI model set"), "{err}");
    // Nothing listens on port 9 (discard).
    let (code, _, err) = run(
        &[
            "--ai",
            "--ai-model=m",
            "--ai-endpoint=http://127.0.0.1:9/v1",
        ],
        "Xin chào các bạn.",
    );
    assert_eq!(code, 2);
    assert!(err.contains("is the local model server running?"), "{err}");
}
