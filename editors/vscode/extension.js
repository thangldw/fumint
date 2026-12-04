const vscode = require("vscode");
const { LanguageClient } = require("vscode-languageclient/node");

let client;

function activate(context) {
  const config = vscode.workspace.getConfiguration("fumint");
  const command = config.get("path", "fumint-ls");
  client = new LanguageClient(
    "fumint",
    "Fumint",
    { command },
    {
      documentSelector: [
        { scheme: "file", language: "plaintext" },
        { scheme: "file", language: "markdown" },
        { scheme: "file", language: "html" },
        { scheme: "file", language: "latex" },
      ],
      initializationOptions: {
        disabled: config.get("disabled", []),
        toneStyle: config.get("toneStyle", "auto"),
        explain: config.get("explain", "none"),
        preset: config.get("preset", "none"),
        dialect: config.get("dialect", "american"),
      },
      // Sends workspace/didChangeConfiguration with { fumint: {...} } on settings changes.
      synchronize: { configurationSection: "fumint" },
    },
  );
  context.subscriptions.push({ dispose: () => client && client.stop() });
  return client.start();
}

function deactivate() {
  return client ? client.stop() : undefined;
}

module.exports = { activate, deactivate };
