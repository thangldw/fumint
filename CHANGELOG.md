# Changelog

## Unreleased

- Web app: the demo page is now a full editor. Several documents with search, backup and import; opens `.txt`, `.md` and `.docx`; a card beside each underlined word (fix, ignore, add to dictionary, turn off the rule); spelling, grammar and style groups; settings that are remembered; interface in Vietnamese, English and Japanese; phone layout; command list (Ctrl/⌘+K); offline use and installation. Checking runs in a worker, so long texts no longer block typing, and Ctrl/⌘+Z undoes fixes. The old draft and theme are carried over.
- Web app: “Rewrite” panel for a language model on the same machine: contextual proofreading, polite, formal, plain, concise, and restoring Vietnamese diacritics.
- Web app: fonts are served with the page instead of from Google Fonts, and a Content-Security-Policy limits connections to the page's own files and this machine.
- “Fix all” in the web app no longer applies advice (`info` findings); those are left to the writer.
- Browser extension 0.6.0: underlines in `<textarea>` and `<input>` too, a card on click, fix all, ignore, personal dictionary, English dialect, “turn off on this site” from the panel, dark panel, rule search in the options.
- New icon in the brand blue (web app, browser extension, VS Code).
- `[[rule]]` in `.fumint.toml`: project regex rules with a message and an optional replacement (`$1` capture groups), reported as the `custom` rule.
- Dependencies: Lindera 7.4 (IPADIC prebuilt 7.4.1), ureq 3, toml 1, serde_json 1.0.157. VS Code extension: vscode-languageclient 12, which needs VS Code 1.91 or later.
- Web app: focus mode, word and character counts, reading time, keyboard shortcuts, light and dark theme, and a 合格 seal when the text is clean.
- GitHub Action: with a release tag, the prebuilt binary is now found (Linux x64).
- README rewritten; the reference parts moved to `docs/rules.md`, `docs/usage.md` and `docs/accuracy.md`.

## 0.1.1 (2026-12-06)

- CLI: `-V` / `--version`.
- Browser extension 0.5.1: the `sentence_length` advice starts switched off (turn it on in Options).
- Known limitation, documented: Vietnamese written without diacritics ("hom nay troi dep") is not detected.

Features of the first public release (2026-12-05), all in 0.1.1:

- **Vietnamese**: tone marks and their placement (old and new style), invalid syllables, Telex
  residue, common misspellings, proper nouns, teencode, i/y consistency, number format,
  redundant phrases, spacing and punctuation; optional word lists (Viet74K, Hunspell).
- **Japanese**: ら抜き, い抜き, さ入れ, 二重敬語, です・ます mixed with plain style, doubled
  particles, の chains, kana preference, okurigana, variant spellings, brackets, punctuation and
  width, platform-dependent characters; explanations in Vietnamese for learners (`--explain=vi`).
  Morphological analysis with Lindera and IPADIC, built into the binary.
- **English**: its own word list (SCOWL) and 19 rules: spelling with ranked suggestions, dialects,
  articles, agreement, verb forms, noun number, confusable words, commas and more. On the JFLEG
  test set it finds as many corrections as Harper 3.2 with higher precision (0.987 against
  0.959); see docs/accuracy.md.
- Mixed documents: the language is detected per line, and English phrases inside Vietnamese
  or Japanese lines are checked as English.
- Markdown, HTML, LaTeX and comments in source code; `--fix`, `--stats`, JSON and GitHub
  annotations; `.fumint.toml` project settings, presets and term lists.
- Optional pass by a language model running on the same machine (`--ai`, `--rewrite`).
- Language server (`fumint --lsp`, `fumint-ls`), VS Code extension, Obsidian plugin, browser
  extension (Chrome, Edge, Firefox), npm package, GitHub Action, pre-commit hook, Homebrew.
