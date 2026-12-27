# Fumint (文 + lint)

Offline grammar and style checker for **Vietnamese**, **Japanese** and **English**, in Rust.
Each language has its own tokenizer and rules here, with no other grammar checker underneath,
and all three report with the same `Lint` / `Suggestion` / `Span` types, so one document may
mix them freely.

It ships as a CLI (`fumint`), a language server (`fumint-ls`), a Rust library, a WebAssembly
build with a demo page, an npm package, a browser extension, and VS Code and Obsidian plugins.
Nothing is sent over the network; the optional AI mode only talks to a model on your machine.

**Latest release:** [v0.1.1](https://github.com/thangldw/fumint/releases/tag/v0.1.1)
(2026-12-06) · [crates.io](https://crates.io/crates/fumint) · [Changelog](CHANGELOG.md) ·
[Roadmap](ROADMAP.md) · [Privacy](PRIVACY.md)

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

**English** (`fumint::en`, feature `en`): spelling against an embedded word list of 158,000
forms, and rules for the mistakes that writers of English as a second language make most.

| group | rules |
| --- | --- |
| spelling | `spelling` (sistem → system), `dialect` (colour under `dialect = "american"`), `contraction` (dont, my cats name), `split_word` (my self, every thing, dis agreed) |
| capitals | `capitalization` (monday, i), `sentence_capitalization` |
| grammar | `a_an`, `article` (is good idea, for long time, the these, not same), `agreement` (he go, they was, the students is), `verb_form` (can went, didn't went, have went, am agree), `noun_number` (many reason, an advice, much people), `comparison` (more better) |
| word choice | `confusion` (its/it's, your/you're, then/than, there/their, were/where, could of, depend of), `repeated_word`, `informal` (gonna, thru) |
| punctuation, style | `introductory_comma` (For example we …), `comma` (before "but", after an opening clause), `spacing`, `sentence_length` |

Set the spelling with `dialect = "british"` or `--dialect`; turn the whole language off with
`disabled = ["en"]`. A capitalized word that is not in the list is taken for a name unless a
common word is one slip away, and `--fix` leaves a misspelling alone when there are several
candidates. The word list comes from the [English Speller Database](https://github.com/en-wl/wordlist)
(SCOWL; license in `src/en/LICENSE-wordlist`) and is rebuilt with `tools/en_lexicon.py`.

## Usage

```sh
cargo install fumint                       # CLI: fumint   (or: cargo install --path .)
# or download fumint and fumint-ls for Linux, macOS or Windows from the GitHub releases
fumint file.txt other.md                        # language detected per line; or --lang=vi|ja|en
echo "Tôi yêu Vieetj Nam" | fumint
fumint --format=json docs/*.md                  # machine-readable output
fumint --fix --write notes.txt                  # apply first suggestion of each lint in place
fumint --disable=spacing,tone_style --tone-style=new file.txt
fumint --preset=business mail.txt            # strict | casual | technical | official | business
fumint --ai --ai-model=qwen2.5:7b notes.md   # also ask a model running on this machine
fumint --rewrite=polite --ai-model=qwen2.5:7b mail.txt   # 敬語 / lịch sự; see "Local model"
fumint --format=github docs/*.md             # annotations for GitHub pull requests
fumint --list-rules
fumint --stats docs/*.md                      # counts per rule
```

Exit status: `0` nothing at warning level or above, `1` findings, `2` usage or I/O error, so `fumint` can gate CI.

```sh
cargo install fumint --features lsp        # language server: fumint --lsp (stdio), or fumint-ls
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

### Project configuration

`fumint` and `fumint-ls` read the nearest `.fumint.toml` (unknown keys are errors):

```toml
lang = "auto"                  # "auto" | "vi" | "ja" | "en"
dialect = "american"           # English: "american" | "british" | "australian" | "canadian" | "indian"
tone_style = "auto"            # "auto" | "old" | "new"
preset = "strict"              # see "Presets" below
disabled = ["max_ten"]         # rule names; "vi", "ja" or "en" turns a language off
words = ["FPT", "Kubernetes"]  # never flagged; more in .fumint-words.txt, one per line

vi_dictionary = "Viet74K.txt"  # optional Vietnamese word list, see below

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

In editors, the "add to dictionary" quick fix appends to `.fumint-words.txt`.

### Presets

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

### Local model (optional)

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

GitHub Actions. With a release tag as `version` the prebuilt Linux binary is downloaded;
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

There is no release workflow: release archives, the browser extension zip and the Obsidian
plugin files are built locally and attached to a GitHub release ([docs/PUBLISHING.md](docs/PUBLISHING.md)).

Homebrew (this repository is also a tap, see `Formula/fumint.rb`):

```sh
brew tap thangldw/fumint https://github.com/thangldw/fumint
brew install --HEAD fumint
```

### Browser (WebAssembly)

`web/` builds the checker for the browser (`web/build.sh`, needs `wasm-bindgen-cli`). The
Vietnamese bundle is about 350 KB (150 KB gzipped) and loads up front; the full bundle
carries IPADIC and the English word list (about 8 MB gzipped) and loads on the first Japanese or English input. Everything runs
locally; no text leaves the page. API: `new Fumint(disabled?, toneStyle?, words?, explainVi?, preset?, dialect?)`, `.lint(text, lang?, markdown?)`
(JSON with UTF-16 offsets `start16`/`end16`), `.fix(text, lang?, markdown?)`, `Fumint.rules()`.

`web/www` is a complete writing app on top of it, with no framework and no build step of its own:

- several documents, saved in this browser (`localStorage`), with search, backup and import;
- opens `.txt`, `.md` and `.docx` (text only), by button or by dropping a file; saves `.txt` / `.md`;
- click an underlined word to fix it, ignore it, add it to the personal dictionary or turn its rule off;
  findings are grouped into spelling, grammar and style, and a clean text gets the 合格 seal;
- "Rewrite" asks a language model on the same machine (see [Local model](#local-model-optional)) to
  proofread, change the tone or restore Vietnamese diacritics, and shows the difference before replacing;
  a page served from anything but localhost must be allowed by the model server (`OLLAMA_ORIGINS`);
- interface in Vietnamese, English and Japanese, light and dark, phone layout, focus mode, command list
  (Ctrl/⌘+K);
- installable, and works offline after the first visit. The page's Content-Security-Policy allows
  connections to its own files and to `localhost` / `127.0.0.1` only.

Keys: Alt+↓/↑ walks the findings, Alt+Enter applies the first suggestion, Ctrl/⌘+Shift+F fixes all clear
errors, Ctrl/⌘+. toggles focus mode, and Ctrl/⌘+Z undoes fixes like typing.
Tests of its text, file and model code: `node --test web/tests/web.test.mjs`.

### Browser extension

`extension/` is a Manifest V3 extension for Chrome, Edge and Firefox. It checks `<textarea>`,
text `<input>` and `contenteditable` editors on any page and underlines findings in all of them; click
a word to fix it, ignore it or add it to the dictionary. It has a popup (on/off, per site) and an
options page (rules, dictionary, tone style, English dialect, Vietnamese explanations, kind of writing). It makes no network requests. See [extension/README.md](extension/README.md).

### Node.js

`web/build-npm.sh` builds an npm package in `web/npm` (`require("fumint")` for both languages,
`require("fumint/vi")` for the 350 KB Vietnamese-only build). See `web/npm/README.md`.

### Editors

- **VS Code**: `editors/vscode` (`npm install`, then `npx @vscode/vsce package` and install the
  `.vsix`). Set `fumint.path` if `fumint-ls` is not on `PATH`. `fumint-ls` is a small launcher
  for `fumint --lsp` and looks for `fumint` in its own folder first, so keep the two together.
- **Obsidian**: `editors/obsidian` (see its README). Vietnamese is embedded; the Japanese
  dictionary is fetched once on request.
- Settings (VS Code `fumint.*`, or LSP `initializationOptions` / `workspace/didChangeConfiguration`): `{"disabled": ["spacing"], "toneStyle": "auto" | "old" | "new", "explain": "vi", "preset": "business"}`.
- The language server uses incremental sync and lints once per burst of edits.
- **Neovim** (0.11+):
  ```lua
  vim.lsp.config('fumint', { cmd = { 'fumint', '--lsp' }, filetypes = { 'text', 'markdown' } })
  vim.lsp.enable('fumint')
  ```

## Features

| feature | default | adds |
| --- | --- | --- |
| `ja` | yes | Japanese linter (Lindera and IPADIC, downloaded at build time; about 19 MB of the 24 MB binary: segmentation data and a table of the word details the rules read) |
| `en` | yes | English linter (a 2 MB word list in the binary; no dependencies) |
| `config` | yes | `.fumint.toml` support; required by the `fumint` binary |
| `ai` | yes | `--ai` and `--rewrite` through a model served on this machine (adds `ureq`, no TLS) |
| `lsp` | no | `fumint --lsp` and the `fumint-ls` launcher |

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

- English, measured with `tools/en_bench.py` next to [Harper](https://github.com/Automattic/harper)
  3.2 (which earlier versions of Fumint used for English) on the same input. Sets marked
  "seen" were read while writing the rules; the others were only scored:

  | | Fumint | Harper 3.2 |
  | --- | --- | --- |
  | [JFLEG](https://github.com/keisks/jfleg) test, 747 learner sentences: precision | 0.987 | 0.959 |
  | JFLEG test: recall | 0.345 (741 of 2,146) | 0.341 (731) |
  | JFLEG test: F0.5 | 0.720 | 0.703 |
  | JFLEG test: sentences that `--fix` moves towards / away from a human rewrite | 290 / 30 | 227 / 61 |
  | JFLEG dev, 754 sentences (seen): recall | 0.371 | 0.348 |
  | [UD English-EWT](https://github.com/UniversalDependencies/UD_English-EWT) train and dev, 1,259 tokens marked `Typo` (seen): flagged | 753 | 731 |
  | EWT test, 169 typos (seen in the last round, for the kinds of mistake missed): flagged | 105 | 109 |
  | EWT test, 105 typos with an annotated correction: first suggestion is that correction | 50 | 43 |
  | EWT test: the same, as a share of the suggestions offered | 86% | 69% |
  | EWT test: findings on other tokens, per 1,000 | 24.7 | 61.7 |
  | [UD English-GUM](https://github.com/UniversalDependencies/UD_English-GUM) test, 42 typos: flagged | 11 | 14 |
  | GUM train and dev, 430 typos (a sample of the misses was read): flagged | 97 | 130 |
  | GUM test: findings on other tokens, per 1,000 | 9.7 | 25.8 |

  A flagged token counts as correct when at least one of the four JFLEG rewrites changes it,
  and recall is over the tokens that three of four change. Every misspelled word of JFLEG dev
  is found; what is missed there are words that exist and are wrong where they stand
  (articles, prepositions, tense, word order), which rules reach one pattern at a time. A
  typo counts as flagged when a finding of at most five tokens touches it, so a finding about
  the length of the sentence around it does not. Fumint flags fewer of the marked tokens of
  GUM and of the EWT test set than Harper: most of GUM's are words cut short in transcribed
  speech ("th-", "plo-"), and Fumint takes an unknown capitalized or hyphenated word for a
  name or a coinage unless a known word is one slip away, where Harper reports every unknown
  word and has two and a half times the findings on the rest of the text. In mixed text, 91%
  of the EWT lines are recognised as English on their own; the rest are URLs, names and
  one-word lines, which take the language of the document.

The Vietnamese and Japanese corpora are not labelled error corpora, so those numbers bound
false alarms, not recall.
See [ROADMAP.md](ROADMAP.md) for what is done and what is planned.
Publishing steps for every channel are in [docs/PUBLISHING.md](docs/PUBLISHING.md).

## License

Apache-2.0. Fumint contains data from mecab-ipadic and from the English Speller Database
(SCOWL), under the notices in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt), which every
release package carries.
