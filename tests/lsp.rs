#![cfg(feature = "lsp")]
//! Drives `fumint-ls` over stdio like an editor would.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

struct Client {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Client {
    fn start() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_fumint-ls"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        Self {
            child,
            stdin,
            stdout,
        }
    }

    fn send(&mut self, v: Value) {
        let body = v.to_string();
        write!(self.stdin, "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        self.stdin.flush().unwrap();
    }

    fn recv(&mut self) -> Value {
        let mut len = 0;
        loop {
            let mut line = String::new();
            self.stdout.read_line(&mut line).unwrap();
            let line = line.trim();
            if line.is_empty() {
                break;
            }
            if let Some(v) = line.strip_prefix("Content-Length: ") {
                len = v.parse().unwrap();
            }
        }
        let mut buf = vec![0; len];
        self.stdout.read_exact(&mut buf).unwrap();
        serde_json::from_slice(&buf).unwrap()
    }

    fn diagnostics(&mut self) -> Vec<String> {
        let v = self.recv();
        assert_eq!(v["method"], "textDocument/publishDiagnostics");
        v["params"]["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| d["message"].as_str().unwrap().to_string())
            .collect()
    }
}

const URI: &str = "file:///t.txt";

#[test]
fn lifecycle_config_and_quick_fix() {
    let mut c = Client::start();
    c.send(
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
        "capabilities":{}, "initializationOptions":{"disabled":["spacing"]}}}),
    );
    assert_eq!(
        c.recv()["result"]["capabilities"]["codeActionProvider"],
        true
    );
    c.send(json!({"jsonrpc":"2.0","method":"initialized","params":{}}));

    // Emoji makes UTF-16 columns differ from char columns.
    c.send(
        json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{
        "uri":URI,"languageId":"plaintext","version":1,"text":"😀 Sách cuả tôi  đẹp."}}}),
    );
    let v = c.recv();
    let d = &v["params"]["diagnostics"];
    assert_eq!(d.as_array().unwrap().len(), 1, "spacing is disabled: {d}");
    assert_eq!(d[0]["range"]["start"], json!({"line":0,"character":8}));

    c.send(
        json!({"jsonrpc":"2.0","method":"workspace/didChangeConfiguration",
        "params":{"settings":{"fumint":{"disabled":[]}}}}),
    );
    assert_eq!(c.diagnostics().len(), 2);

    c.send(
        json!({"jsonrpc":"2.0","id":2,"method":"textDocument/codeAction","params":{
        "textDocument":{"uri":URI},
        "range":{"start":{"line":0,"character":9},"end":{"line":0,"character":9}},
        "context":{"diagnostics":[]}}}),
    );
    let actions = c.recv()["result"].clone();
    assert_eq!(actions[0]["edit"]["changes"][URI][0]["newText"], "của");

    c.send(json!({"jsonrpc":"2.0","method":"textDocument/didClose","params":{"textDocument":{"uri":URI}}}));
    assert!(c.diagnostics().is_empty());

    c.send(json!({"jsonrpc":"2.0","id":3,"method":"shutdown"}));
    c.recv();
    c.send(json!({"jsonrpc":"2.0","method":"exit"}));
    assert!(c.child.wait().unwrap().success());
}
