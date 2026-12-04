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
    let root = std::env::temp_dir().join(format!("fumint-lsp-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let mut c = Client::start();
    c.send(
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
        "capabilities":{}, "rootUri": format!("file://{}", root.display()), "initializationOptions":{"disabled":["spacing"]}}}),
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

    // "Add to dictionary" writes the word list under the workspace root and re-lints.
    let add = actions
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["command"]["command"] == "fumint.addWord")
        .unwrap();
    assert_eq!(add["command"]["arguments"][0], "cuả");
    c.send(
        json!({"jsonrpc":"2.0","id":4,"method":"workspace/executeCommand","params":{
        "command":"fumint.addWord","arguments":["cuả"]}}),
    );
    assert_eq!(c.diagnostics().len(), 1);
    c.recv();
    assert_eq!(
        std::fs::read_to_string(root.join(".fumint-words.txt")).unwrap(),
        "cuả\n"
    );

    // Incremental edits: UTF-16 ranges, several per notification, a multi-line insert.
    let change = |version: u32, changes: Value| {
        json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{
        "textDocument":{"uri":URI,"version":version},"contentChanges":changes}})
    };
    let edit = |l1: u32, c1: u32, l2: u32, c2: u32, text: &str| json!({"range":{"start":{"line":l1,"character":c1},"end":{"line":l2,"character":c2}},"text":text});
    // "😀 Sách cuả tôi  đẹp." -> fix the double space (cols 15..17, the emoji counts 2).
    c.send(change(2, json!([edit(0, 15, 0, 17, " ")])));
    assert!(c.diagnostics().is_empty(), "cuả is in the word list now");
    // Append a second line, then break it in the same notification.
    c.send(change(
        3,
        json!([edit(0, 20, 0, 20, "\nTôi ko biết."), edit(1, 6, 1, 7, "\n")]),
    ));
    let v = c.recv();
    let d = &v["params"]["diagnostics"];
    assert_eq!(d.as_array().unwrap().len(), 1, "{d}");
    assert_eq!(d[0]["code"], "teencode");
    assert_eq!(d[0]["range"]["start"], json!({"line":1,"character":4}));
    // A change without a range still replaces the whole text.
    c.send(change(4, json!([{"text":"Sách của tôi."}])));
    assert!(c.diagnostics().is_empty());
    // English is checked by the same server.
    if cfg!(feature = "en") {
        c.send(change(5, json!([{"text":"This is the the test."}])));
        let v = c.recv();
        assert_eq!(v["params"]["diagnostics"][0]["code"], "repeated_word");
    }

    c.send(json!({"jsonrpc":"2.0","method":"textDocument/didClose","params":{"textDocument":{"uri":URI}}}));
    assert!(c.diagnostics().is_empty());

    c.send(json!({"jsonrpc":"2.0","id":3,"method":"shutdown"}));
    c.recv();
    c.send(json!({"jsonrpc":"2.0","method":"exit"}));
    assert!(c.child.wait().unwrap().success());
}
