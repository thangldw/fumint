# Roadmap

Status of every planned feature. "Done" means implemented with tests in this repository.

## Open-source core

| Feature | Status |
| --- | --- |
| Markdown: skip code, links, front matter, HTML, tables | Done |
| Per-line language detection; phrases of the other language inside a line | Done |
| Inline `fumint-disable` directives | Done |
| Project file `.fumint.toml`, word list, per-rule severity | Done |
| Project terminology (`[[term]]`, prh-style) | Done |
| "Add to dictionary" quick fix in editors | Done |
| vi: misspelling table (226 entries), proper nouns, teencode, i/y consistency, number format, pleonasms, long sentences | Done |
| ja: い抜き, さ入れ, たり, doubled particles, の chains, doubled conjunctions, redundancy, double negatives, kana preference, okurigana, brackets, platform-dependent characters, Latin spacing | Done |
| Learner mode: Vietnamese explanations of Japanese findings | Done |
| `--stats` summary per rule | Done |
| GitHub Action, pre-commit hook, release workflow | Action is run by CI on every push; pre-commit hook and release workflow written, not yet exercised |
| HTML: skip tags, comments, entities, `script`/`style`/`code`/`pre` | Done |
| LaTeX; source-code comments (C-like, script, hash, dash and CSS comment styles) | Done |
| English: own word list and rules, no other checker underneath | Done: feature `en` (default); 19 rules; lines and quoted sentences; `dialect`; measured against JFLEG and UD English (README, Status) |
| English: missing and doubled articles (`article`), more commas, its/it's and there/their after a verb, ordinals (22th), a missing period in "etc." | Done |
| English: words that exist and are wrong where they stand (articles before a bare noun, prepositions, tense), the bulk of what is still missed on JFLEG | Needs a language model or n-gram counts; pattern rules add one case at a time |
| English: misspelled names that no word list has | Not planned: reporting every unknown capitalized word costs more false alarms than it finds |
| LSP incremental sync, one lint per burst of edits | Done (the lint itself still covers the whole document) |
| Presets `strict` and `casual` | Done |
| Domain presets `technical`, `official`, `business` | Done (small built-in term lists: 15 and 10 entries) |
| User-defined pattern rules beyond `[[term]]` | Done (`[[rule]]`) |
| vi: word-list rules (`unknown_syllable`, `stray_syllable`) with a user-supplied list | Done (available lists are GPL, so none is bundled) |
| vi: context-dependent confusions between real words (`quyển xách`, `hổ trợ`) | Through the optional local model (`--ai`); the dictionary-only approach was measured on UD Vietnamese-VTB and gave 89 findings with one real error |
| Advisory rules default to `info`; rules tuned on UD Vietnamese-VTB and UD Japanese-GSD | Done |
| vi: restoring diacritics on unaccented text | `--rewrite=diacritics` through the local model; the answer is used only if it differs from the input in diacritics alone |
| vi: capitalization of organization names, date formats | Not started |
| ja: 常用漢字 check, more 表記ゆれ pairs | Not started |
| npm package (Node.js, both builds) | Built and tested from the packed tarball; not published |
| Browser extension: `<textarea>`, `<input>`, `contenteditable`, underlines, fix cards, dictionary, popup, options | Done (tested in Chromium, offline; not run in Firefox; not in any store) |
| Extension: Google Docs (canvas rendering) | Not possible by reading the page; needs the Docs add-on API |
| Homebrew formula | Written (`Formula/fumint.rb`, head-only until a release is tagged); not run with `brew` |
| Obsidian plugin | Built and tested against CodeMirror 6 with the Obsidian API stubbed; not run inside Obsidian |

## Model-based features

These run through a model served on the user's own machine (`--ai`, `--rewrite`; see the
README). There is no hosted service, so quality depends on the model the user installs.

| Feature | Approach | Status |
| --- | --- | --- |
| 誤変換 (homophone kanji) detection | `--ai` proofreading prompt; differences become findings | Done in the CLI; a 3B model found `初めます` and missed `以外と` |
| Context-aware correction, rewriting | `--ai` and `--rewrite=formal\|concise` | Done in the CLI and the web app; not in the language server or the browser extension |
| Keigo level conversion | `--rewrite=polite\|plain` | Done in the CLI; no role check |
| Business e-mail review (openings, closings, cushioning phrases) | `business` preset covers wording; structure is not checked | Partly |
| Vietnamese–Japanese translation check (omissions, numbers, terminology) | Sentence alignment + number and `[[term]]` comparison; alignment needs a bilingual model | Not started |
| Document score and progress over time | `--stats` exists; history needs storage | Partly (stats only) |
| Word, Outlook, Google Docs, Slack, Teams, mobile keyboard | One add-in per host on top of the WASM build | Not started |

## Paid tier (teams)

| Feature | Approach | Status |
| --- | --- | --- |
| Shared style guide and terminology | `.fumint.toml` in a shared repository works today; central management needs a server | Partly (file-based) |
| Industry rule packs (公用文, technical, legal, medical) | Presets plus term lists per domain | Not started |
| Fully on-premise, including self-hosted model | Core is already offline; model hosting is the open part | Partly (core only) |
| CI gate with pull-request report | Exit status, JSON and `--format=github` annotations | Done in the CLI; the Action itself is not yet exercised |
| Batch check of Word, Excel, PowerPoint, PDF | Text extraction per format, then the same pipeline | Not started |
| HTTP API and SDK | Thin server around `Checker` | Not started |
| SSO, roles, audit log, team statistics | Server product | Not started |
