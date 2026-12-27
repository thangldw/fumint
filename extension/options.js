import { load, localize, save, t } from "./settings.js";

localize();

const $ = (id) => document.getElementById(id);
const settings = await load();

$("tone").value = settings.toneStyle;
$("explain").checked = settings.explainVi;
$("preset").value = settings.preset;
$("preset").addEventListener("change", (e) => save({ preset: e.target.value }));
$("tone").addEventListener("change", (e) => save({ toneStyle: e.target.value }));
$("explain").addEventListener("change", (e) => save({ explainVi: e.target.checked }));

$("dialect").value = settings.dialect;
$("dialect").addEventListener("change", (e) => save({ dialect: e.target.value }));

$("words").value = settings.words.join("\n");
$("words").setAttribute("aria-label", t("optWords"));
$("words").addEventListener("change", async (e) => {
  const words = [...new Set(e.target.value.split("\n").map((w) => w.trim()).filter(Boolean))];
  try {
    await save({ words });
    $("wordsError").hidden = true;
  } catch {
    $("wordsError").hidden = false;
  }
});
// A page may add a word while this one is open.
chrome.storage.onChanged.addListener(({ words }) => {
  if (words && document.activeElement !== $("words")) $("words").value = (words.newValue ?? []).join("\n");
});

const fold = (s) => s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/đ/gi, "d").toLowerCase();
$("ruleSearch").addEventListener("input", (e) => {
  const q = fold(e.target.value.trim());
  for (const label of $("rules").querySelectorAll("label")) label.hidden = !fold(label.textContent).includes(q);
});

function renderHosts() {
  const box = $("hosts");
  if (!settings.disabledHosts.length) {
    box.textContent = t("optNoSites");
    return;
  }
  box.replaceChildren(
    ...settings.disabledHosts.map((host) => {
      const label = document.createElement("label");
      const input = document.createElement("input");
      input.type = "checkbox";
      input.checked = true;
      input.addEventListener("change", () => {
        settings.disabledHosts = settings.disabledHosts.filter((h) => h !== host);
        save({ disabledHosts: settings.disabledHosts });
        renderHosts();
      });
      label.append(input, ` ${host}`);
      return label;
    }),
  );
}
renderHosts();

chrome.runtime.sendMessage({ type: "fumint-rules" }, (res) => {
  const box = $("rules");
  if (!res?.ok) {
    box.textContent = t("optRulesError");
    return;
  }
  box.replaceChildren(
    ...res.rules.map((r) => {
      const label = document.createElement("label");
      const input = document.createElement("input");
      input.type = "checkbox";
      input.dataset.rule = r.name;
      input.checked = !settings.disabledRules.includes(r.name);
      input.addEventListener("change", () => {
        const others = settings.disabledRules.filter((n) => n !== r.name);
        settings.disabledRules = input.checked ? others : [...others, r.name];
        save({ disabledRules: settings.disabledRules });
      });
      const text = document.createElement("span");
      const code = document.createElement("code");
      code.textContent = `${r.lang} · ${r.name}`;
      const small = document.createElement("small");
      small.textContent = r.description;
      text.append(code, small);
      label.append(input, text);
      return label;
    }),
  );
});
