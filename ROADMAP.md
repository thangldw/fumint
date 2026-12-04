# Roadmap

Status of every planned feature. "Done" means implemented with tests in this repository.

## Open-source core

| Feature | Status |
| --- | --- |
| Markdown: skip code, links, front matter, HTML, tables | Done |
| Per-paragraph language detection | Done |
| Inline `fumint-disable` directives | Done |
| Project file `.fumint.toml`, word list, per-rule severity | Done |
| Project terminology (`[[term]]`, prh-style) | Done |
| "Add to dictionary" quick fix in editors | Done |
| vi: misspelling table (226 entries), proper nouns, teencode, i/y consistency, number format, pleonasms, long sentences | Done |
| ja: い抜き, さ入れ, たり, doubled particles, の chains, doubled conjunctions, redundancy, double negatives, kana preference, okurigana, brackets, platform-dependent characters, Latin spacing | Done |
| Learner mode: Vietnamese explanations of Japanese findings | Done |
| `--stats` summary per rule | Done |
| GitHub Action, pre-commit hook, release workflow | Written, not yet exercised (needs a tag and the repository rename) |
| HTML: skip tags, comments, entities, `script`/`style`/`code`/`pre` | Done |
| LaTeX; source-code comments (C-like, script, hash, dash and CSS comment styles) | Done |
| English paragraphs checked by Harper | Not started (large dictionary dependency; needs a size decision) |
| LSP incremental sync | Not started (full sync is fast enough for documents so far) |
| Presets `strict` and `casual` | Done |
| Domain presets (technical, official, correspondence) | Not started |
| User-defined pattern rules beyond `[[term]]` | Not started |
| vi: word-list rules (`unknown_syllable`, `stray_syllable`) with a user-supplied list | Done (available lists are GPL, so none is bundled) |
| vi: context-dependent confusions between real words (`sữa chữa`, `hổ trợ`) | Needs a language model: the dictionary-only approach was measured on UD Vietnamese-VTB and gave 89 findings with one real error |
| Advisory rules default to `info`; rules tuned on UD Vietnamese-VTB and UD Japanese-GSD | Done |
| vi: restoring diacritics on unaccented text | Needs a language model; not rule-based |
| vi: capitalisation of organisation names, date formats | Not started |
| ja: 常用漢字 check, more 表記ゆれ pairs | Not started |
| npm package (Node.js, both builds) | Built and tested from the packed tarball; not published |
| Browser extension: `<textarea>`, `<input>`, `contenteditable`, underlines, popup, options | Done (tested in Chromium, offline; not run in Firefox; not in any store) |
| Extension: Google Docs (canvas rendering) | Not possible by reading the page; needs the Docs add-on API |
| Homebrew formula, Obsidian plugin | Not started |

## Paid tier (individual)

These need a context model or hosted service, so they are designs, not code.

| Feature | Approach | Status |
| --- | --- | --- |
| 誤変換 (homophone kanji) detection | Masked language model scoring candidate homophones from the IME reading | Design only |
| Context-aware correction (は/が, に/で), rewriting | LLM pass over sentences that rules cannot judge; rule findings as constraints | Design only |
| Keigo level conversion and role check | LLM rewrite constrained by the keigo rules already here | Design only |
| Business e-mail review (openings, closings, cushioning phrases) | Template rules first, then LLM | Not started |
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
