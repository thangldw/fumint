# Fumint (文 + lint)

Crate: `fumint` (library `fumint`, binaries `fumint`, `fumint-ls`).

Offline grammar and style checker for **Vietnamese** and **Japanese**, in Rust. Lints use
[Harper](https://github.com/Automattic/harper)'s `Lint` / `Suggestion` / `Span` types, so the
output plugs into Harper-style tooling, but tokenization and rules are language-specific:
Harper's core is English-only (Japanese lexes to `Unlintable`, Vietnamese has no diacritic rules).

![Web checker with Vietnamese text](docs/images/fumint-web-vi-light.png)

| Browser extension in a mail editor | Japanese findings explained in Vietnamese |
| --- | --- |
| ![Extension](docs/images/fumint-extension.png) | ![Learner mode](docs/images/fumint-web-ja-explain.png) |

![Command line](docs/images/fumint-cli.png)

## Rules

**Vietnamese** (`fumint::vi`, no external dictionary; syllable structure is validated by rule)

| name | example |
| --- | --- |
| `nfc` | decomposed diacritics → NFC |
| `tone_style` | mixed `hòa` / `hoà` in one document (`ToneStyle::{Auto, Old, New}`) |
| `tone_placement` | `cuả` → `của` |
| `invalid_tone` | two tone marks; `têt` (c/ch/p/t coda needs sắc or nặng) |
| `spelling_agreement` | `cí` → `kí`, `kà` → `cà`, `ghá` → `gá`, `ngê` → `nghê` |
| `telex_residue` | `Vieetj` → `Việt` |
| `spacing` | double spaces, `a ,b`, `cây .Trái`, `chưa ?` |
| `repeated_punct` | `,,` `!!` `..` (ellipsis `...` allowed) |
| `repeated_word` | `và và` |
| `sentence_capitalization` | lowercase after `.` `!` `?` |
| `common_misspellings` | 226 entries: `xử dụng` → `sử dụng`, `chia sẽ` → `chia sẻ`, `lãi xuất` → `lãi suất` |
| `proper_noun` | `việt nam` → `Việt Nam`, `tiếng nhật` → `tiếng Nhật` |
| `teencode` | `ko` → `không`, `dc` → `được` |
| `iy_consistency` | `kĩ` and `kỹ` mixed in one document |
| `number_format` | `1,234,567` → `1.234.567`, `5 %` → `5%` |
| `redundant_phrase` | `tái cấu trúc lại` → `tái cấu trúc`, `tối ưu nhất` → `tối ưu` |
| `sentence_length` | sentences over 70 syllables |

The misspelling table only lists sequences that are never correct; phrases that are wrong
only in some contexts (`cũng cố` in `cũng cố gắng`) are left out, so recall is limited by design.

**Japanese** (`fumint::ja`, feature `ja`, default; Lindera + embedded IPADIC)

| group | rules |
| --- | --- |
| grammar | `ra_nuki` (食べれる), `i_nuki` (してる), `sa_ire` (読まさせる), `tari_tari`, `double_particle` (がが), `double_keigo` (おっしゃられる) |
| readability | `doubled_joshi` (東京で駅で), `no_chain` (AのBのCのD), `doubled_conjunction`, `double_negative`, `sentence_length`, `max_ten` |
| style | `desu_masu_mix`, `redundant` (することができる, 確認を行う, まず最初に), `kana_preferred` (する事, 下さい, 出来る), `okurigana` (行なう) |
| characters | `ascii_punct`, `fullwidth_alnum`, `halfwidth_kana`, `platform_dependent` (①㈱㎝), `bracket_pairs`, `latin_spacing`, `variant_spelling` (サーバー / サーバ) |

`--explain=vi` (or `explain = "vi"` in the configuration) adds a Vietnamese explanation to
every Japanese finding, for learners of Japanese.

## Usage

```sh
cargo install fumint                       # CLI: fumint   (or: cargo install --path .)
fumint file.txt other.md                        # language detected per file; or --lang=vi|ja
echo "Tôi yêu Vieetj Nam" | fumint
fumint --format=json docs/*.md                  # machine-readable output
fumint --fix --write notes.txt                  # apply first suggestion of each lint in place
fumint --disable=spacing,tone_style --tone-style=new file.txt
fumint --preset=strict report.md             # advice counts as warnings; --preset=casual
fumint --format=github docs/*.md             # annotations for GitHub pull requests
fumint --list-rules
fumint --stats docs/*.md                      # counts per rule
```

Exit status: `0` nothing at warning level or above, `1` findings, `2` usage or I/O error, so `fumint` can gate CI.

```sh
cargo install fumint --features lsp        # language server: fumint-ls (stdio)
```

```rust
let lints = fumint::vi::Linter::new().lint("Sách cuả tôi");
let fixed = fumint::apply_first_suggestions("Sách cuả tôi", &lints); // "Sách của tôi"
let ja = fumint::ja::Linter::new()?.lint("朝ご飯を食べれる。")?;
```

### Documents

- **Markdown** (`.md`, `.markdown`, `.mdx`, or `--markdown`): front matter, code blocks, inline
  code, link targets, HTML and table markup are skipped. URLs are skipped in every format.
- **HTML** (`.html`, `.htm`, or `--html`): tags, comments, character references and the
  contents of `script`, `style`, `code` and `pre` are skipped.
- **LaTeX** (`.tex`, or `--latex`): commands, math, comments, labels and references are
  skipped; text arguments such as `\section{…}` are checked.
- **Source code** (`.rs`, `.py`, `.js`, `.ts`, `.go`, `.java`, `.c`, `.sql`, `.yaml`, …): only
  comments are checked, and only in files that contain Vietnamese or Japanese.
- **Mixed languages**: each paragraph is checked in its own language; force one with `--lang`.
- **Inline directives**, in any comment syntax:
  `fumint-disable [rules]` … `fumint-enable`, `fumint-disable-line`, `fumint-disable-next-line`.

  ```markdown
  <!-- fumint-disable-next-line tone_style -->
  Dòng này không bị kiểm tra kiểu đặt dấu.
  ```

### Project configuration

`fumint` and `fumint-ls` read the nearest `.fumint.toml` (unknown keys are errors):

```toml
lang = "auto"                  # "auto" | "vi" | "ja"
tone_style = "auto"            # "auto" | "old" | "new"
preset = "strict"              # "strict": advice is a warning; "casual": colloquial forms pass
disabled = ["max_ten"]
words = ["FPT", "Kubernetes"]  # never flagged; more in .fumint-words.txt, one per line

vi_dictionary = "Viet74K.txt"  # optional Vietnamese word list, see below

[severity]                     # "error" | "warning" | "info" | "off"
term = "error"                 # info-level findings do not fail the exit status

[[term]]                       # project terminology, reported by the `term` rule
expected = "サーバー"
patterns = ["サーバ"]
```

In editors, the "add to dictionary" quick fix appends to `.fumint-words.txt`.

### Vietnamese word list (optional)

Two more Vietnamese rules need a word list, which Fumint does not ship: the freely available
lists are GPL (Hồ Ngọc Đức's [Viet74K](https://github.com/duyet/vietnamese-wordlist), the
hunspell-vi dictionary) and cannot be embedded in an Apache-2.0 crate. Download one yourself and
point Fumint at it with `vi_dictionary = "Viet74K.txt"` in `.fumint.toml` or `--vi-dict=PATH`.
The format is one word or phrase per line; hunspell `.dic` files work too.

| rule | example |
| --- | --- |
| `unknown_syllable` | `triễn`, `kiễm`: well-formed syllables that no dictionary entry contains |
| `stray_syllable` | a syllable that only exists inside compounds, used outside all of them |

Context-dependent confusions between two real words (`sữa chữa`, `hổ trợ`) are **not** found by
the word list: swapping sound-alikes into word pairs was tried and produced almost only false
alarms on real text, so those stay in the hand-written `common_misspellings` table.

### CI and hooks

GitHub Actions (builds fumint from source on first use, so cache `~/.cargo` for speed).
Findings appear as annotations on the changed lines of the pull request:

```yaml
- uses: thangldw/fumint@main
  with:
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

Pushing a `v*` tag builds release archives for Linux, macOS and Windows
(`.github/workflows/release.yml`).

### Browser (WebAssembly)

`web/` builds the checker for the browser (`web/build.sh`, needs `wasm-bindgen-cli`). The
Vietnamese bundle is about 270 KB (200 KB gzipped) and loads up front; the Japanese bundle
carries IPADIC (about 11 MB gzipped) and loads on the first Japanese input. Everything runs
locally; no text leaves the page. API: `new Fumint(disabled?, toneStyle?, words?, explainVi?)`, `.lint(text, lang?, markdown?)`
(JSON with UTF-16 offsets `start16`/`end16`), `.fix(text, lang?, markdown?)`, `Fumint.rules()`.

### Browser extension

`extension/` is a Manifest V3 extension for Chrome, Edge and Firefox. It checks `<textarea>`,
text `<input>` and `contenteditable` editors on any page, underlines findings in rich-text
editors, and has a popup (on/off, per site) and an options page (rules, tone style, Vietnamese
explanations). It makes no network requests. See [extension/README.md](extension/README.md).

### Node.js

`web/build-npm.sh` builds an npm package in `web/npm` (`require("fumint")` for both languages,
`require("fumint/vi")` for the 360 KB Vietnamese-only build). See `web/npm/README.md`.

### Editors

- **VS Code**: `editors/vscode` (`npm install`, then `npx @vscode/vsce package` and install the
  `.vsix`). Set `fumint.path` if `fumint-ls` is not on `PATH`.
- Settings (VS Code `fumint.*`, or LSP `initializationOptions` / `workspace/didChangeConfiguration`): `{"disabled": ["spacing"], "toneStyle": "auto" | "old" | "new"}`.
- **Neovim** (0.11+):
  ```lua
  vim.lsp.config('fumint', { cmd = { 'fumint-ls' }, filetypes = { 'text', 'markdown' } })
  vim.lsp.enable('fumint')
  ```

## Features

| feature | default | adds |
| --- | --- | --- |
| `ja` | yes | Japanese linter (Lindera, ~10 MB dictionary downloaded at build time) |
| `config` | yes | `.fumint.toml` support; required by the `fumint` binary |
| `lsp` | no | `fumint-ls` binary |

Build Vietnamese only with `--no-default-features`.

## Status

Early. What has been measured:

- Unit and integration tests (CLI, language server over stdio).
- [UD Vietnamese-VTB](https://github.com/UniversalDependencies/UD_Vietnamese-VTB) (3,323 news
  sentences, about 70,000 syllables): with the tokenisation-dependent `spacing` rule off,
  50 findings. The spelling findings are real errors in the corpus (`bắc đầu`, `kỹ luật`,
  `chuôt`, lowercase `hà nội`); the rest are document-level consistency rules firing because
  the corpus mixes many articles. With Viet74K loaded, the two dictionary rules add 23 findings,
  nearly all proper names the corpus writes in lowercase.
- [UD Japanese-GSD](https://github.com/UniversalDependencies/UD_Japanese-GSD) (8,100 sentences):
  findings were sampled per rule and the rules corrected (keigo span, `行な` inside `銀行など`,
  single `たり`, comma style). Advice-type rules fire on about 11% of sentences and are therefore
  `info` by default.

Neither corpus is a labelled error corpus, so these numbers bound false alarms, not recall.
See [ROADMAP.md](ROADMAP.md) for what is done and what is planned.

## License

Apache-2.0
