const vscode = require("vscode");
const { LanguageClient } = require("vscode-languageclient/node");

let client;

function activate(context) {
  const config = vscode.workspace.getConfiguration("sumi");
  const command = config.get("path", "sumi-ls");
  client = new LanguageClient(
    "sumi",
    "Sumi",
    { command },
    {
      documentSelector: [
        { scheme: "file", language: "plaintext" },
        { scheme: "file", language: "markdown" },
      ],
      initializationOptions: {
        disabled: config.get("disabled", []),
        toneStyle: config.get("toneStyle", "auto"),
      },
      // Sends workspace/didChangeConfiguration with { sumi: {...} } on settings changes.
      synchronize: { configurationSection: "sumi" },
    },
  );
  context.subscriptions.push({ dispose: () => client && client.stop() });
  return client.start();
}

function deactivate() {
  return client ? client.stop() : undefined;
}

module.exports = { activate, deactivate };
