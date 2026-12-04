// Fumint for Obsidian. Appended by build.sh after the WebAssembly loaders `loadVi` and
// `loadFull` (see build.sh); `require` is Obsidian's, which provides CodeMirror 6.
const { Plugin, PluginSettingTab, Setting, Notice, requestUrl, MarkdownView } = require("obsidian");
const { ViewPlugin, Decoration, EditorView, hoverTooltip } = require("@codemirror/view");
const { StateField, StateEffect } = require("@codemirror/state");

const JA_FILE = "fumint-ja.gz.wasm";
const JA_URL = "https://github.com/thangldw/fumint/releases/latest/download/" + JA_FILE;
const DEFAULTS = { enabled: true, preset: "", toneStyle: "auto", explainVi: false, disabledRules: "" };
const hasKana = (s) => /[぀-ヿ]/.test(s);
// Four plain ASCII words in a row: worth using the build that knows English.
const looksEnglish = (s) => /(?:^|[^\p{L}'])[A-Za-z']{2,}(?: [A-Za-z']{2,}){3}(?![\p{L}])/u.test(s);

const setFindings = StateEffect.define();
const relint = StateEffect.define();

// Findings of the current document, moved along with edits until the next lint replaces them.
const findingsField = StateField.define({
  create: () => ({ list: [], marks: Decoration.none }),
  update(value, tr) {
    for (const e of tr.effects) {
      if (e.is(setFindings)) {
        const marks = e.value
          .filter((f) => f.end16 > f.start16)
          .map((f) => Decoration.mark({ class: "fumint-" + f.severity, finding: f }).range(f.start16, f.end16));
        return { list: e.value, marks: Decoration.set(marks, true) };
      }
    }
    return tr.docChanged ? { list: value.list, marks: value.marks.map(tr.changes) } : value;
  },
  provide: (field) => EditorView.decorations.from(field, (v) => v.marks),
});

function findingAt(state, pos) {
  let hit = null;
  state.field(findingsField).marks.between(pos, pos, (from, to, deco) => {
    hit = { from, to, finding: deco.spec.finding };
    return false;
  });
  return hit;
}

function replacement(finding, suggestion) {
  if (suggestion.kind === "remove") return "";
  if (suggestion.kind === "insert_after") return finding.text + suggestion.text;
  return suggestion.text;
}

const tooltip = hoverTooltip((view, pos) => {
  const hit = findingAt(view.state, pos);
  if (!hit) return null;
  return {
    pos: hit.from,
    end: hit.to,
    above: true,
    create() {
      const dom = document.createElement("div");
      dom.className = "fumint-tip";
      dom.createEl("div", { text: hit.finding.message });
      dom.createEl("div", { text: hit.finding.rule, cls: "fumint-rule" });
      const actions = dom.createEl("div", { cls: "fumint-actions" });
      for (const s of hit.finding.suggestions) {
        const insert = replacement(hit.finding, s);
        const button = actions.createEl("button", { text: insert === "" ? "Xóa / 削除" : "→ " + insert });
        button.addEventListener("click", () => {
          // Positions come from the mark, which has followed any edits since the lint.
          const now = findingAt(view.state, hit.from) || hit;
          view.dispatch({ changes: { from: now.from, to: now.to, insert } });
        });
      }
      return { dom };
    },
  };
});

class FumintSettings extends PluginSettingTab {
  constructor(app, plugin) {
    super(app, plugin);
    this.plugin = plugin;
  }

  display() {
    const { containerEl: el, plugin } = this;
    const set = async (patch) => {
      Object.assign(plugin.settings, patch);
      await plugin.saveSettings();
    };
    el.empty();
    new Setting(el).setName("Bật kiểm tra / 有効").addToggle((t) =>
      t.setValue(plugin.settings.enabled).onChange((enabled) => set({ enabled })));
    new Setting(el)
      .setName("Loại văn bản / 文書の種類")
      .addDropdown((d) =>
        d
          .addOptions({
            "": "Thông thường",
            business: "Thư công việc / ビジネスメール",
            technical: "Tài liệu kỹ thuật / 技術文書",
            official: "Văn bản hành chính / 公用文",
            strict: "Nghiêm ngặt",
            casual: "Thân mật",
          })
          .setValue(plugin.settings.preset)
          .onChange((preset) => set({ preset })));
    new Setting(el)
      .setName("Vị trí dấu (oa, oe, uy)")
      .addDropdown((d) =>
        d
          .addOptions({ auto: "Theo văn bản", old: "Kiểu cũ: hòa, thủy", new: "Kiểu mới: hoà, thuỷ" })
          .setValue(plugin.settings.toneStyle)
          .onChange((toneStyle) => set({ toneStyle })));
    new Setting(el).setName("Giải thích lỗi tiếng Nhật bằng tiếng Việt").addToggle((t) =>
      t.setValue(plugin.settings.explainVi).onChange((explainVi) => set({ explainVi })));
    new Setting(el)
      .setName("Quy tắc tắt / 無効にするルール")
      .setDesc("Tên quy tắc, cách nhau bằng dấu phẩy. Ví dụ: sentence_length, max_ten")
      .addText((t) =>
        t.setValue(plugin.settings.disabledRules).onChange((disabledRules) => set({ disabledRules })));
    const ja = new Setting(el).setName("Tiếng Nhật / 日本語");
    const describe = async () =>
      ja.setDesc(
        (await plugin.hasJapanese())
          ? "Bộ kiểm tra tiếng Nhật và tiếng Anh đã có trên máy."
          : "Chưa có bộ kiểm tra tiếng Nhật và tiếng Anh (khoảng 13 MB). Tải một lần, sau đó dùng không cần mạng.",
      );
    describe();
    ja.addButton((b) =>
      b.setButtonText("Tải về / ダウンロード").onClick(async () => {
        b.setDisabled(true);
        try {
          await plugin.downloadJapanese();
          new Notice("Fumint: đã tải bộ kiểm tra tiếng Nhật và tiếng Anh.");
        } catch (e) {
          new Notice("Fumint: không tải được: " + e.message);
        }
        b.setDisabled(false);
        describe();
      }));
  }
}

module.exports = class FumintPlugin extends Plugin {
  async onload() {
    this.settings = Object.assign({}, DEFAULTS, await this.loadData());
    this.checkers = {};
    this.modules = {};
    this.status = this.addStatusBarItem();
    this.addSettingTab(new FumintSettings(this.app, this));
    const plugin = this;
    const linter = ViewPlugin.fromClass(
      class {
        constructor(view) {
          this.view = view;
          this.schedule();
        }
        update(update) {
          const asked = update.transactions.some((tr) => tr.effects.some((e) => e.is(relint)));
          if (update.docChanged || asked) this.schedule();
        }
        schedule() {
          clearTimeout(this.timer);
          this.timer = setTimeout(() => this.run(), 400);
        }
        async run() {
          const doc = this.view.state.doc;
          const found = await plugin.lint(doc.toString());
          // Drop a result that arrives after the text has changed again.
          if (this.view.state.doc !== doc) return;
          this.view.dispatch({ effects: setFindings.of(found) });
          plugin.status.setText(found.length ? "Fumint: " + found.length : "Fumint ✓");
        }
        destroy() {
          clearTimeout(this.timer);
        }
      },
    );
    this.registerEditorExtension([findingsField, linter, tooltip]);
    this.addCommand({
      id: "fix-all",
      name: "Sửa tất cả / すべて修正",
      editorCallback: async (editor) => {
        const text = editor.getValue();
        const fixed = (await this.checker(text)).fix(text, "auto", true);
        if (fixed !== text) editor.setValue(fixed);
      },
    });
  }

  async saveSettings() {
    await this.saveData(this.settings);
    this.checkers = {};
    // Re-lint open editors with the new settings.
    this.app.workspace.iterateAllLeaves((leaf) => {
      const cm = leaf.view instanceof MarkdownView && leaf.view.editor && leaf.view.editor.cm;
      if (cm) cm.dispatch({ effects: relint.of(null) });
    });
  }

  jaPath() {
    return this.manifest.dir + "/" + JA_FILE;
  }

  hasJapanese() {
    return this.app.vault.adapter.exists(this.jaPath());
  }

  async downloadJapanese() {
    const res = await requestUrl({ url: JA_URL });
    await this.app.vault.adapter.writeBinary(this.jaPath(), res.arrayBuffer);
    this.checkers = {};
  }

  // The Vietnamese build is embedded; the full build (Japanese and English) needs the
  // downloaded file.
  async module(kind) {
    this.modules[kind] ??= (async () => {
      if (kind === "vi") return loadVi();
      const gz = await this.app.vault.adapter.readBinary(this.jaPath());
      const stream = new Blob([gz]).stream().pipeThrough(new DecompressionStream("gzip"));
      return loadFull(await new Response(stream).arrayBuffer());
    })().catch((e) => {
      delete this.modules[kind];
      throw e;
    });
    return this.modules[kind];
  }

  async checker(text) {
    const s = this.settings;
    const disabled = s.disabledRules.split(",").map((r) => r.trim()).filter(Boolean);
    const english = !disabled.includes("en") && looksEnglish(text);
    const kind = (hasKana(text) || english) && (await this.hasJapanese()) ? "full" : "vi";
    if (!this.checkers[kind]) {
      const m = await this.module(kind);
      this.checkers[kind] = new m.Fumint(disabled, s.toneStyle, [], s.explainVi, s.preset || undefined);
    }
    return this.checkers[kind];
  }

  async lint(text) {
    if (!this.settings.enabled) return [];
    try {
      return JSON.parse((await this.checker(text)).lint(text, "auto", true));
    } catch (e) {
      console.error("Fumint:", e);
      return [];
    }
  }
};
