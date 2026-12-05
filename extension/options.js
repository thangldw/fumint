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
