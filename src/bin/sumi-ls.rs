//! `sumi-ls`: a stdio language server publishing Sumi lints as diagnostics, with quick fixes.
//! Full-document sync; positions use UTF-16 code units as LSP requires.

use std::collections::HashMap;
use std::error::Error;

use lsp_server::{Connection, Message, Notification, Response};
use lsp_types::notification::{
    DidChangeTextDocument, DidCloseTextDocument, DidOpenTextDocument, Notification as _,
    PublishDiagnostics,
};
use lsp_types::request::{CodeActionRequest, Request as _};
use lsp_types::{
    CodeAction, CodeActionKind, CodeActionOrCommand, CodeActionParams,
    CodeActionProviderCapability, Diagnostic, DiagnosticSeverity, DidChangeTextDocumentParams,
    DidCloseTextDocumentParams, DidOpenTextDocumentParams, Position, PublishDiagnosticsParams,
    Range, ServerCapabilities, TextDocumentSyncCapability, TextDocumentSyncKind, TextEdit, Uri,
    WorkspaceEdit,
};
use sumi::{Lang, Lint, Suggestion, detect_lang};

struct Doc {
    chars: Vec<char>,
    lints: Vec<Lint>,
}

struct Server {
    vi: sumi::vi::Linter,
    #[cfg(feature = "ja")]
    ja: Option<sumi::ja::Linter>,
    docs: HashMap<String, Doc>,
}

/// Char index -> LSP position (UTF-16 columns).
fn position(chars: &[char], idx: usize) -> Position {
    let (mut line, mut col) = (0u32, 0u32);
    for &c in &chars[..idx.min(chars.len())] {
        if c == '\n' {
            line += 1;
            col = 0;
        } else {
            col += c.len_utf16() as u32;
        }
    }
    Position::new(line, col)
}

fn range(chars: &[char], start: usize, end: usize) -> Range {
    Range::new(position(chars, start), position(chars, end))
}

fn edit_text(s: &Suggestion, original: &[char]) -> String {
    match s {
        Suggestion::ReplaceWith(c) => c.iter().collect(),
        Suggestion::InsertAfter(c) => original.iter().chain(c.iter()).collect(),
        Suggestion::Remove => String::new(),
    }
}

impl Server {
    fn lint(&self, text: &str) -> Vec<Lint> {
        match detect_lang(text).unwrap_or(Lang::Vi) {
            Lang::Vi => self.vi.lint(text),
            #[cfg(feature = "ja")]
            Lang::Ja => match &self.ja {
                Some(l) => l.lint(text).unwrap_or_default(),
                None => Vec::new(),
            },
            #[cfg(not(feature = "ja"))]
            Lang::Ja => Vec::new(),
        }
    }

    fn update(&mut self, conn: &Connection, uri: Uri, text: String) -> Result<(), Box<dyn Error>> {
        let lints = self.lint(&text);
        let chars: Vec<char> = text.chars().collect();
        let diagnostics = lints
            .iter()
            .map(|l| Diagnostic {
                range: range(&chars, l.span.start, l.span.end),
                severity: Some(DiagnosticSeverity::WARNING),
                source: Some("sumi".into()),
                code: Some(lsp_types::NumberOrString::String(format!(
                    "{:?}",
                    l.lint_kind
                ))),
                message: l.message.clone(),
                ..Default::default()
            })
            .collect();
        self.docs
            .insert(uri.as_str().to_string(), Doc { chars, lints });
        let params = PublishDiagnosticsParams::new(uri, diagnostics, None);
        conn.sender.send(Message::Notification(Notification::new(
            PublishDiagnostics::METHOD.into(),
            params,
        )))?;
        Ok(())
    }

    // `Uri` has interior caching but its Hash/Eq are stable; the lint is a known false positive.
    #[allow(clippy::mutable_key_type)]
    fn code_actions(&self, p: CodeActionParams) -> Vec<CodeActionOrCommand> {
        let Some(doc) = self.docs.get(p.text_document.uri.as_str()) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for l in &doc.lints {
            let r = range(&doc.chars, l.span.start, l.span.end);
            if r.end < p.range.start || p.range.end < r.start {
                continue;
            }
            let original = &doc.chars[l.span.start..l.span.end];
            for s in &l.suggestions {
                let new_text = edit_text(s, original);
                let changes = HashMap::from([(
                    p.text_document.uri.clone(),
                    vec![TextEdit::new(r, new_text.clone())],
                )]);
                out.push(CodeActionOrCommand::CodeAction(CodeAction {
                    title: if new_text.is_empty() {
                        "Xóa / 削除".into()
                    } else {
                        format!("→ “{new_text}”")
                    },
                    kind: Some(CodeActionKind::QUICKFIX),
                    edit: Some(WorkspaceEdit::new(changes)),
                    ..Default::default()
                }));
            }
        }
        out
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let (conn, io) = Connection::stdio();
    let caps = ServerCapabilities {
        text_document_sync: Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL)),
        code_action_provider: Some(CodeActionProviderCapability::Simple(true)),
        ..Default::default()
    };
    conn.initialize(serde_json::to_value(caps)?)?;
    let mut server = Server {
        vi: sumi::vi::Linter::new(),
        #[cfg(feature = "ja")]
        ja: sumi::ja::Linter::new().ok(),
        docs: HashMap::new(),
    };
    for msg in &conn.receiver {
        match msg {
            Message::Request(req) => {
                if conn.handle_shutdown(&req)? {
                    break;
                }
                let result = if req.method == CodeActionRequest::METHOD {
                    let p: CodeActionParams = serde_json::from_value(req.params)?;
                    serde_json::to_value(server.code_actions(p))?
                } else {
                    serde_json::Value::Null
                };
                conn.sender
                    .send(Message::Response(Response::new_ok(req.id, result)))?;
            }
            Message::Notification(n) => match n.method.as_str() {
                DidOpenTextDocument::METHOD => {
                    let p: DidOpenTextDocumentParams = serde_json::from_value(n.params)?;
                    server.update(&conn, p.text_document.uri, p.text_document.text)?;
                }
                DidChangeTextDocument::METHOD => {
                    let p: DidChangeTextDocumentParams = serde_json::from_value(n.params)?;
                    if let Some(c) = p.content_changes.into_iter().last() {
                        server.update(&conn, p.text_document.uri, c.text)?;
                    }
                }
                DidCloseTextDocument::METHOD => {
                    let p: DidCloseTextDocumentParams = serde_json::from_value(n.params)?;
                    server.docs.remove(p.text_document.uri.as_str());
                }
                _ => {}
            },
            Message::Response(_) => {}
        }
    }
    drop(conn); // closes the writer channel so the IO threads can finish
    io.join()?;
    Ok(())
}
