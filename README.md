# Fumint 文

Spelling, grammar and style checker for **Vietnamese**, **Japanese** and **English**. It runs entirely on your
machine: your text is never sent anywhere.

![Fumint web app checking a Vietnamese text](docs/images/fumint-web-vi-light.png)

- **Three languages in one text.** Each line, and each quoted phrase, is checked in its own language.
- **Fixes, not only findings.** Most findings come with a correction you can apply with one click or `--fix`.
- **For learners of Japanese.** Findings can be explained in Vietnamese.
- **Everywhere you write.** Web app, browser extension, command line, VS Code, Obsidian, any LSP editor.

| You write | Fumint suggests |
| --- | --- |
| Nhóm đã **triễn khai** các lỗi **cuả** tuần trước | triển khai, của |
| 部長が**おっしゃられた**件 | おっしゃった |
| We **recieved** the report | received |

## Get it

| | |
| --- | --- |
| **Command line** | `cargo install fumint`, or a binary for Linux, macOS or Windows from the [latest release](https://github.com/thangldw/fumint/releases/latest) |
| **Homebrew** | `brew tap thangldw/fumint https://github.com/thangldw/fumint && brew install fumint` |
| **Node.js** | `npm install fumint` ([API](web/npm/README.md)) |
| **Browser extension** | Chrome, Edge: [build and load it](extension/README.md); not in the stores yet |
| **VS Code** | `.vsix` from the [latest release](https://github.com/thangldw/fumint/releases/latest) ([setup](editors/vscode/README.md)) |
| **Obsidian** | [install by hand](editors/obsidian/README.md) |
| **Web app** | [run it yourself](#web-app) |

Building from source needs Rust 1.89 or later, and downloads the Japanese dictionary once.

## Command line

```sh
fumint report.md                    # check; the language is detected
fumint --fix --write report.md      # correct in place
fumint --explain=vi mail.txt        # explain Japanese findings in Vietnamese
```

![Command line output](docs/images/fumint-cli.png)

It reads plain text, Markdown, HTML, LaTeX and the comments in source code, and its exit status can gate CI.
There is also a GitHub Action and a pre-commit hook. See [Usage](docs/usage.md).

## Web app

A writing app for several documents: opens `.txt`, `.md` and `.docx`, works offline, on phones and in the
dark, with an interface in Vietnamese, English and Japanese. Documents stay in your browser.

```sh
./web/build.sh                          # needs wasm-bindgen-cli 0.2.130
python3 -m http.server -d web/www       # then open http://localhost:8000
```

## Browser extension

Underlines mistakes in text fields and rich-text editors on any page. Click a word to fix it, ignore it or add
it to your dictionary. It makes no network requests. Google Docs cannot be read.

![Extension in a mail editor](docs/images/fumint-extension.png)

## Local language model (optional)

Rules cannot judge a real word in the wrong place, or restore missing Vietnamese diacritics. For that, Fumint
can ask a model running on your own machine (Ollama, llama.cpp, LM Studio):

```sh
fumint --ai --ai-model=qwen2.5:7b notes.md
fumint --rewrite=polite --ai-model=qwen2.5:7b mail.txt
```

The web app has the same in its "Rewrite" panel. See [Local model](docs/usage.md#local-model-optional).

## Accuracy

On the JFLEG test set of English learner sentences, precision is 0.987 and recall 0.345 (Harper 3.2: 0.959 and
0.341). For Vietnamese and Japanese only false alarms have been measured, not how many mistakes are missed.
Vietnamese typed without diacritics is not flagged. Methods and full results: [Accuracy](docs/accuracy.md).

## Documentation

[Rules](docs/rules.md) · [Usage and configuration](docs/usage.md) · [Accuracy](docs/accuracy.md) ·
[Roadmap](ROADMAP.md) · [Changelog](CHANGELOG.md) · [Privacy](PRIVACY.md) · [Publishing](docs/PUBLISHING.md)

## License

Apache-2.0. Fumint contains data from mecab-ipadic and the English Speller Database (SCOWL), under the notices
in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).
