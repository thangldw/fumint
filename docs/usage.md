# Usage

## Command line

```sh
fumint file.txt other.md                     # language detected per line; or --lang=vi|ja|en
echo "Tôi yêu Vieetj Nam" | fumint
fumint --fix --write notes.txt               # apply the first suggestion of each finding in place
fumint --disable=spacing,tone_style --tone-style=new file.txt
fumint --preset=business mail.txt            # strict | casual | technical | official | business
fumint --format=json docs/*.md               # machine-readable; --format=github for annotations
fumint --stats docs/*.md                     # counts per rule
```

`fumint --help` lists every option. Exit status: `0` nothing at warning level or above (and always with
`--fix`), `1` findings, `2` usage or I/O error.

## Documents

- **Markdown** (`.md`, `.markdown`, `.mdx`, or `--markdown`): front matter, code blocks, inline
  code, link targets, HTML and table markup are skipped. URLs are skipped in every format.
- **HTML** (`.html`, `.htm`, or `--html`): tags, comments, character references and the
  contents of `script`, `style`, `code` and `pre` are skipped.
- **LaTeX** (`.tex`, or `--latex`): commands, math, comments, labels and references are
  skipped; text arguments, such as `\section{…}`, are checked.
- **Source code** (`.rs`, `.py`, `.js`, `.ts`, `.go`, `.java`, `.c`, `.sql`, `.yaml`, …): only
  comments are checked.
- **Mixed languages**: each line is checked in its own language, and a phrase of another
  language inside a line (a Japanese or English quotation in a Vietnamese sentence, Vietnamese
  or English in a Japanese one) is checked with that language's rules. A line is English when
  most of its words are in the English dictionary and some cannot be Vietnamese syllables, so
  Vietnamese typed without tone marks is not mistaken for English; inside Vietnamese or
  Japanese text an English phrase needs four words, so loanwords and product names are left
  alone (`deploy lên server`). Force one language with `--lang`.
- **Inline directives**, in any comment syntax:
  `fumint-disable [rules]` … `fumint-enable`, `fumint-disable-line`, `fumint-disable-next-line`.

  ```markdown
  <!-- fumint-disable-next-line tone_style -->
  Dòng này không bị kiểm tra kiểu đặt dấu.
  ```

## Project configuration

`fumint` and `fumint-ls` read the nearest `.fumint.toml` (unknown keys are errors):

```toml
lang = "auto"                  # "auto" | "vi" | "ja" | "en"
dialect = "american"           # English: "american" | "british" | "australian" | "canadian" | "indian"
tone_style = "auto"            # "auto" | "old" | "new"
preset = "strict"              # see "Presets" below
disabled = ["max_ten"]         # rule names; "vi", "ja" or "en" turns a language off
words = ["FPT", "Kubernetes"]  # never flagged; more in .fumint-words.txt, one per line
dictionary = "words.txt"       # optional, must exist: replaces .fumint-words.txt

vi_dictionary = "Viet74K.txt"  # optional Vietnamese word list, see rules.md

[severity]                     # "error" | "warning" | "info" | "off"
term = "error"                 # info-level findings do not fail the exit status

[[term]]                       # project terminology, reported by the `term` rule
expected = "サーバー"
patterns = ["サーバ"]
note = "社内表記ルール"         # optional reason shown with the finding

[[rule]]                       # project regex rule, reported by the `custom` rule
name = "ticket-id"             # shown as [ticket-id] before the message
pattern = "(?i)ticket-(\\d+)"  # Rust regex syntax, checked when the file is read
message = "Viết mã ticket dạng #số."
replace = "#$1"                # optional quick fix; $1 / ${name} are capture groups

[ai]                           # local model for --ai and --rewrite, see "Local model"
model = "qwen2.5:7b"
```

In editors, the "add to dictionary" quick fix appends to `.fumint-words.txt` (or to the file
named by `dictionary`). Paths are relative to the `.fumint.toml` that names them. `[[rule]]` is newer than
v0.1.1: build from source to use it.

## Presets

| preset | effect |
| --- | --- |
| `strict` | advisory rules (`info` by default) count as warnings |
| `casual` | colloquial forms pass: ら抜き, い抜き, teencode, ASCII punctuation, です・ます mixing |
| `technical` | katakana loanwords keep the final long vowel mark: サーバ → サーバー, ユーザ → ユーザー (15 words) |
| `official` | `strict`, and colloquial forms are errors (văn bản hành chính, 公用文) |
| `business` | wording for correspondence: 了解しました → 承知しました, 御社 → 貴社 in writing, ご苦労様 → お疲れ様, 拝見させていただきました → 拝見しました, "cám ơn" → "cảm ơn" (10 entries) |

Set it in `.fumint.toml`, with `--preset=`, in the editor settings or on the extension's options
page. The project's own `[severity]`, `[[term]]` and `[[rule]]` entries are applied on top.

`[[rule]]` findings all carry the rule name `custom`, so `disabled = ["custom"]`,
`[severity] custom = "error"` and `fumint-disable-next-line custom` work on them together. A
pattern that can match empty text is rejected, and so is a name used twice.

## Local model (optional)

Rules cannot judge a real word in the wrong place (`quyển xách`), a wrong kanji from kana-kanji
conversion, or text typed without diacritics. For those, Fumint can ask a language model that
runs **on your machine**. Nothing is sent anywhere else: endpoints off the loopback interface
are refused unless `[ai] remote = true`.

The rules do not flag Vietnamese typed without diacritics (`hom nay troi dep`); `--rewrite=diacritics`
restores them with the local model.

It speaks the OpenAI-compatible API served by [Ollama](https://ollama.com), llama.cpp's
`llama-server` and LM Studio:

```sh
ollama pull qwen2.5:7b            # any chat model that knows Vietnamese / Japanese
fumint --ai --ai-model=qwen2.5:7b notes.md
fumint --rewrite=polite --ai-model=qwen2.5:7b mail.txt   # prints the rewritten text
```

```toml
[ai]
endpoint = "http://127.0.0.1:11434/v1"   # default (Ollama); llama-server: http://127.0.0.1:8080/v1
model = "qwen2.5:7b"
timeout = 120                            # seconds per request
```

- `--ai` sends each prose line for proofreading and reports the differences as rule `ai` at
  `info` level, so they never fail a CI run. A difference that overlaps a rule's finding is
  dropped, and an answer that is not a light correction of the line is ignored.
- `--rewrite=polite|plain|formal|concise|diacritics` rewrites each prose line (`polite`: 敬語 /
  lịch sự; `plain`: 常体; `diacritics`: restore Vietnamese diacritics). Lines with markup or
  code are left alone; add `--write` to change files in place.
- It is slow (one request per line) and only as good as the model. Measured here with
  Qwen2.5 3B (Q4) on two CPU cores: `--ai` took about 3 s per line, found `quyển xách`,
  `bão trì` and `初めます` without touching three correct lines, and missed `以外と`;
  `--rewrite=polite` gave a correct Japanese sentence, while `diacritics`, `formal`
  (Vietnamese) and `plain` were poor at that size. Use a larger model for rewriting.

## CI and hooks

GitHub Actions. With a release tag as `version` the prebuilt binary is downloaded on Linux x64;
any other ref is built from source (cache `~/.cargo` for speed). Findings appear as
annotations on the changed lines of the pull request:

```yaml
- uses: thangldw/fumint@main
  with:
    version: v0.1.1
    files: "docs/**/*.md README.md"
    args: "--disable=max_ten"
```

[pre-commit](https://pre-commit.com):

```yaml
repos:
  - repo: https://github.com/thangldw/fumint
    rev: main
    hooks:
      - id: fumint
```

## Rust library

```rust
let lints = fumint::vi::Linter::new().lint("Sách cuả tôi");
let fixed = fumint::apply_first_suggestions("Sách cuả tôi", &lints); // "Sách của tôi"
let ja = fumint::ja::Linter::new()?.lint("朝ご飯を食べれる。")?;
```

### Cargo features

| feature | default | adds |
| --- | --- | --- |
| `ja` | yes | Japanese linter (Lindera and IPADIC, downloaded at build time; about 19 MB of the 24 MB binary: segmentation data and a table of the word details the rules read) |
| `en` | yes | English linter (a 2 MB word list in the binary; no dependencies) |
| `config` | yes | `.fumint.toml` support; required by the `fumint` binary |
| `ai` | yes | `--ai` and `--rewrite` through a model served on this machine (adds `ureq`, no TLS) |
| `lsp` | no | `fumint --lsp` and the `fumint-ls` launcher |

Build Vietnamese only with `--no-default-features`.

## JavaScript

Node.js: `npm install fumint`; see [web/npm/README.md](../web/npm/README.md). In the browser, `web/build.sh` writes
a Vietnamese bundle (350 KB) and a full one with IPADIC and the English word list (about 8 MB gzipped).
It needs the `wasm32-unknown-unknown` Rust target and `wasm-bindgen-cli` 0.2.130.

`new Fumint(disabled?, toneStyle?, words?, explainVi?, preset?, dialect?)`, `.lint(text, lang?, markdown?)`
(JSON with UTF-16 offsets `start16`/`end16`), `.fix(text, lang?, markdown?)`, `Fumint.rules()`.

## Editors

- **VS Code** 1.91 or later: [editors/vscode](../editors/vscode/README.md).
- **Obsidian**: [editors/obsidian](../editors/obsidian/README.md).
- **Neovim** (0.11+):
  ```lua
  vim.lsp.config('fumint', { cmd = { 'fumint', '--lsp' }, filetypes = { 'text', 'markdown' } })
  vim.lsp.enable('fumint')
  ```
- **Any other LSP client**: run `fumint --lsp` on stdio (`cargo install fumint --features lsp`). `fumint-ls` is a
  small launcher for it that looks for `fumint` in its own folder first, so keep the two together.

Settings (VS Code `fumint.*`, or LSP `initializationOptions` / `workspace/didChangeConfiguration`):
`{"disabled": ["spacing"], "toneStyle": "auto" | "old" | "new", "explain": "vi", "preset": "business", "dialect": "british"}`.
