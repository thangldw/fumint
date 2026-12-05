//! The language server (`fumint --lsp`, or `fumint-ls`): a stdio server publishing Fumint findings as diagnostics, with quick
//! fixes. Incremental sync: edits are applied to the stored text, and a burst of edits is
//! linted once, when the queue is empty. Positions use UTF-16 code units as LSP requires.
//!
//! Project settings come from the nearest `.fumint.toml` at or above the workspace root. Editor
//! settings (from `initializationOptions` or `workspace/didChangeConfiguration`, either flat or
//! under a `fumint` key) are applied on top:
//! `{"disabled": ["spacing"], "toneStyle": "auto" | "old" | "new", "explain": "vi",
//! "preset": "business", "dialect": "british"}`.

use std::collections::HashMap;
use std::error::Error;
use std::path::PathBuf;

use crate::config::{self, Project};
use crate::doc::Format;
use crate::vi::ToneStyle;
use crate::{Checker, Finding, Severity, Suggestion};
use lsp_server::{Connection, Message, Notification, Response};
use lsp_types::notification::{
    DidChangeConfiguration, DidChangeTextDocument, DidCloseTextDocument, DidOpenTextDocument,
    Notification as _, PublishDiagnostics,
};
use lsp_types::request::{CodeActionRequest, ExecuteCommand, Request as _};
use lsp_types::{
    CodeAction, CodeActionKind, CodeActionOrCommand, CodeActionParams,
    CodeActionProviderCapability, Command, Diagnostic, DiagnosticSeverity,
    DidChangeConfigurationParams, DidChangeTextDocumentParams, DidCloseTextDocumentParams,
    DidOpenTextDocumentParams, ExecuteCommandOptions, ExecuteCommandParams, Position,
    PublishDiagnosticsParams, Range, ServerCapabilities, TextDocumentSyncCapability,
    TextDocumentSyncKind, TextEdit, Uri, WorkspaceEdit,
};
use serde_json::Value;

const ADD_WORD: &str = "fumint.addWord";

struct Doc {
    uri: Uri,
    text: String,
    format: Format,
    chars: Vec<char>,
    findings: Vec<Finding>,
    /// `text` has edits that `chars` and `findings` do not reflect yet.
    dirty: bool,
}

/// Settings sent by the editor, layered over the project file.
#[derive(Default, PartialEq)]
struct Editor {
    disabled: Vec<String>,
    tone_style: Option<ToneStyle>,
    explain_vi: bool,
    preset: Option<crate::Preset>,
    dialect: Option<crate::Dialect>,
}

struct Server {
    root: PathBuf,
    project: Project,
    editor: Editor,
    checker: Checker,
    docs: HashMap<String, Doc>,
}

/// Parse editor settings; missing or malformed fields are ignored.
fn parse_editor(v: &Value) -> Editor {
    let v = v.get("fumint").unwrap_or(v);
    let disabled = v
        .get("disabled")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();
    let tone_style = match v.get("toneStyle").and_then(Value::as_str) {
        Some("old") => Some(ToneStyle::Old),
        Some("new") => Some(ToneStyle::New),
        _ => None,
    };
    Editor {
        disabled,
        tone_style,
        explain_vi: v.get("explain").and_then(Value::as_str) == Some("vi"),
        preset: v
            .get("preset")
            .and_then(Value::as_str)
            .and_then(crate::Preset::parse),
        dialect: v
            .get("dialect")
            .and_then(Value::as_str)
            .and_then(crate::Dialect::parse),
    }
}

/// `file://` URI to a path (percent-decoded); `None` for other schemes.
fn uri_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%')
            .then(|| rest.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(b) => {
                out.push(b);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    Some(PathBuf::from(String::from_utf8(out).ok()?))
}

fn checker(project: &Project, editor: &Editor) -> Checker {
    let mut cfg = project.config.clone();
    if let Some(p) = editor.preset {
        cfg = cfg.with_preset(p);
    }
    cfg.disabled.extend(editor.disabled.iter().cloned());
    if let Some(t) = editor.tone_style {
        cfg.tone_style = t;
    }
    cfg.explain_vi |= editor.explain_vi;
    if let Some(d) = editor.dialect {
        cfg.dialect = d;
    }
    project.checker(cfg.clone()).unwrap_or_else(|e| {
        eprintln!("fumint-ls: {e}");
        Checker::new(cfg)
    })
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

/// LSP position (UTF-16 columns) -> byte offset, clamped to the line and the text.
fn offset(text: &str, pos: Position) -> usize {
    let mut start = 0;
    for _ in 0..pos.line {
        match text[start..].find('\n') {
            Some(i) => start += i + 1,
            None => return text.len(),
        }
    }
    let mut col = 0;
    for (i, c) in text[start..].char_indices() {
        if col >= pos.character || c == '\n' {
            return start + i;
        }
        col += c.len_utf16() as u32;
    }
    text.len()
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

fn publish(
    conn: &Connection,
    uri: Uri,
    diagnostics: Vec<Diagnostic>,
) -> Result<(), Box<dyn Error>> {
    let params = PublishDiagnosticsParams::new(uri, diagnostics, None);
    conn.sender.send(Message::Notification(Notification::new(
        PublishDiagnostics::METHOD.into(),
        params,
    )))?;
    Ok(())
}

impl Server {
    fn update(
        &mut self,
        conn: &Connection,
        uri: Uri,
        text: String,
        format: Format,
    ) -> Result<(), Box<dyn Error>> {
        let findings = match self.checker.check(&text, self.project.lang, format) {
            Ok(f) => f,
            Err(e) => {
                eprintln!("fumint-ls: {e}");
                Vec::new()
            }
        };
        let chars: Vec<char> = text.chars().collect();
        let diagnostics = findings
            .iter()
            .map(|f| Diagnostic {
                range: range(&chars, f.lint.span.start, f.lint.span.end),
                severity: Some(match f.severity {
                    Severity::Error => DiagnosticSeverity::ERROR,
                    Severity::Warning => DiagnosticSeverity::WARNING,
                    Severity::Info => DiagnosticSeverity::INFORMATION,
                }),
                source: Some("fumint".into()),
                code: Some(lsp_types::NumberOrString::String(f.rule.to_string())),
                message: f.lint.message.clone(),
                ..Default::default()
            })
            .collect();
        self.docs.insert(
            uri.as_str().to_string(),
            Doc {
                uri: uri.clone(),
                text,
                format,
                chars,
                findings,
                dirty: false,
            },
        );
        publish(conn, uri, diagnostics)
    }

    /// Apply edits to the stored text; linting waits for [`Server::flush`].
    fn edit(&mut self, uri: &Uri, changes: Vec<lsp_types::TextDocumentContentChangeEvent>) {
        let doc = self
            .docs
            .entry(uri.as_str().to_string())
            .or_insert_with(|| Doc {
                uri: uri.clone(),
                text: String::new(),
                format: format_of(uri, None),
                chars: Vec::new(),
                findings: Vec::new(),
                dirty: false,
            });
        for c in changes {
            match c.range {
                Some(r) => {
                    let (s, e) = (offset(&doc.text, r.start), offset(&doc.text, r.end));
                    doc.text.replace_range(s.min(e)..e, &c.text);
                }
                None => doc.text = c.text,
            }
        }
        doc.dirty = true;
    }

    /// Lint every edited document.
    fn flush(&mut self, conn: &Connection) -> Result<(), Box<dyn Error>> {
        let dirty: Vec<(Uri, String, Format)> = self
            .docs
            .values()
            .filter(|d| d.dirty)
            .map(|d| (d.uri.clone(), d.text.clone(), d.format))
            .collect();
        for (uri, text, format) in dirty {
            self.update(conn, uri, text, format)?;
        }
        Ok(())
    }

    /// Rebuild the checker from current settings and re-lint every open document.
    fn refresh(&mut self, conn: &Connection) -> Result<(), Box<dyn Error>> {
        self.checker = checker(&self.project, &self.editor);
        let docs: Vec<(Uri, String, Format)> = self
            .docs
            .values()
            .map(|d| (d.uri.clone(), d.text.clone(), d.format))
            .collect();
        for (uri, text, format) in docs {
            self.update(conn, uri, text, format)?;
        }
        Ok(())
    }

    fn add_word(&mut self, conn: &Connection, word: &str) -> Result<(), Box<dyn Error>> {
        let path = self
            .project
            .dictionary
            .clone()
            .unwrap_or_else(|| self.root.join(config::WORDS_FILE));
        config::add_word(&path, word)?;
        self.project.dictionary = Some(path);
        if !self.project.config.words.iter().any(|w| w == word) {
            self.project.config.words.push(word.to_string());
        }
        self.refresh(conn)
    }

    // `Uri` has interior caching but its Hash/Eq are stable; the lint is a known false positive.
    #[allow(clippy::mutable_key_type)]
    fn code_actions(&self, p: CodeActionParams) -> Vec<CodeActionOrCommand> {
        let Some(doc) = self.docs.get(p.text_document.uri.as_str()) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for f in &doc.findings {
            let l = &f.lint;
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
            let word: String = original.iter().collect();
            if !word.is_empty() && word.chars().count() <= 40 && !word.contains(char::is_whitespace)
            {
                out.push(CodeActionOrCommand::CodeAction(CodeAction {
                    title: format!("Thêm “{word}” vào từ điển / 辞書に追加"),
                    kind: Some(CodeActionKind::QUICKFIX),
                    command: Some(Command::new(
                        "Add to dictionary".into(),
                        ADD_WORD.into(),
                        Some(vec![Value::String(word)]),
                    )),
                    ..Default::default()
                }));
            }
        }
        out
    }
}

fn format_of(uri: &Uri, language_id: Option<&str>) -> Format {
    match language_id {
        Some("markdown" | "mdx") => Format::Markdown,
        Some("html") => Format::Html,
        Some("latex" | "tex") => Format::Latex,
        _ => Format::from_path(uri.path().as_str()),
    }
}

/// Serves one editor over stdin and stdout until it disconnects.
pub fn serve() -> Result<(), Box<dyn Error>> {
    let (conn, io) = Connection::stdio();
    let caps = ServerCapabilities {
        text_document_sync: Some(TextDocumentSyncCapability::Kind(
            TextDocumentSyncKind::INCREMENTAL,
        )),
        code_action_provider: Some(CodeActionProviderCapability::Simple(true)),
        execute_command_provider: Some(ExecuteCommandOptions {
            commands: vec![ADD_WORD.into()],
            ..Default::default()
        }),
        ..Default::default()
    };
    let init = conn.initialize(serde_json::to_value(caps)?)?;
    let root = init
        .pointer("/workspaceFolders/0/uri")
        .or_else(|| init.get("rootUri"))
        .and_then(Value::as_str)
        .and_then(uri_path)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_default();
    let project = match config::discover(&root).map(|p| config::load(&p)) {
        Some(Ok(p)) => p,
        Some(Err(e)) => {
            eprintln!("fumint-ls: {e}");
            Project::default()
        }
        None => Project::default(),
    };
    let editor = init
        .get("initializationOptions")
        .map(parse_editor)
        .unwrap_or_default();
    let mut server = Server {
        checker: checker(&project, &editor),
        root,
        project,
        editor,
        docs: HashMap::new(),
    };
    for msg in &conn.receiver {
        // Anything but another edit must see up-to-date findings.
        if !matches!(&msg, Message::Notification(n) if n.method == DidChangeTextDocument::METHOD) {
            server.flush(&conn)?;
        }
        match msg {
            Message::Request(req) => {
                if conn.handle_shutdown(&req)? {
                    break;
                }
                let result = if req.method == CodeActionRequest::METHOD {
                    let p: CodeActionParams = serde_json::from_value(req.params)?;
                    serde_json::to_value(server.code_actions(p))?
                } else if req.method == ExecuteCommand::METHOD {
                    let p: ExecuteCommandParams = serde_json::from_value(req.params)?;
                    if let (ADD_WORD, Some(word)) = (
                        p.command.as_str(),
                        p.arguments.first().and_then(Value::as_str),
                    ) && let Err(e) = server.add_word(&conn, word)
                    {
                        eprintln!("fumint-ls: {e}");
                    }
                    Value::Null
                } else {
                    Value::Null
                };
                conn.sender
                    .send(Message::Response(Response::new_ok(req.id, result)))?;
            }
            Message::Notification(n) => match n.method.as_str() {
                DidOpenTextDocument::METHOD => {
                    let p: DidOpenTextDocumentParams = serde_json::from_value(n.params)?;
                    let d = p.text_document;
                    let format = format_of(&d.uri, Some(&d.language_id));
                    server.update(&conn, d.uri, d.text, format)?;
                }
                DidChangeTextDocument::METHOD => {
                    let p: DidChangeTextDocumentParams = serde_json::from_value(n.params)?;
                    server.edit(&p.text_document.uri, p.content_changes);
                    // While the user is typing, more edits are already queued: lint once.
                    if conn.receiver.is_empty() {
                        server.flush(&conn)?;
                    }
                }
                DidCloseTextDocument::METHOD => {
                    let p: DidCloseTextDocumentParams = serde_json::from_value(n.params)?;
                    server.docs.remove(p.text_document.uri.as_str());
                    publish(&conn, p.text_document.uri, Vec::new())?;
                }
                DidChangeConfiguration::METHOD => {
                    let p: DidChangeConfigurationParams = serde_json::from_value(n.params)?;
                    let editor = parse_editor(&p.settings);
                    if editor != server.editor {
                        server.editor = editor;
                        server.refresh(&conn)?;
                    }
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
