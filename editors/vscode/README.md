# Fumint for VS Code

Vietnamese, Japanese and English grammar and style checking in plain text, Markdown, HTML and LaTeX
files, with quick fixes. Runs entirely on your machine. Needs VS Code 1.91 or later.

This extension starts the language server `fumint-ls`, which must be installed separately:

```sh
cargo install fumint --features lsp
```

or take `fumint` and `fumint-ls` from a [release archive](https://github.com/thangldw/fumint/releases),
keep them in one folder, and set `fumint.path` to `fumint-ls`. (`fumint-ls` only starts
`fumint --lsp`, which holds the dictionaries.)

## Settings

| setting | meaning |
| --- | --- |
| `fumint.path` | path to `fumint-ls` (default: found on `PATH`) |
| `fumint.preset` | kind of writing: `strict`, `casual`, `technical`, `official`, `business` |
| `fumint.disabled` | rule names to turn off; `vi`, `ja` or `en` turns a language off |
| `fumint.dialect` | English spelling: `american`, `british`, `australian`, `canadian`, `indian` |
| `fumint.toneStyle` | Vietnamese tone placement: `auto`, `old` (hòa), `new` (hoà) |
| `fumint.explain` | `vi`: explain Japanese findings in Vietnamese |

Project settings live in `.fumint.toml`; see the
[repository](https://github.com/thangldw/fumint) for the rule list and file format.
