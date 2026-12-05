import { load, localize, save } from "./settings.js";

localize();

const $ = (id) => document.getElementById(id);
const settings = await load();
const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
let host = "";
try {
  host = new URL(tab?.url ?? "").hostname;
} catch {
  // Internal pages have no host; the per-site switch stays disabled.
}

$("enabled").checked = settings.enabled;
$("host").textContent = host;
$("site").checked = !settings.disabledHosts.includes(host);
$("site").disabled = !host;

$("enabled").addEventListener("change", (e) => save({ enabled: e.target.checked }));
$("site").addEventListener("change", (e) => {
  const others = settings.disabledHosts.filter((h) => h !== host);
  settings.disabledHosts = e.target.checked ? others : [...others, host];
  save({ disabledHosts: settings.disabledHosts });
});
$("options").addEventListener("click", (e) => {
  e.preventDefault();
  chrome.runtime.openOptionsPage();
});
