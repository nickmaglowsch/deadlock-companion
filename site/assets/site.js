// O comportamento do site, num arquivo só: as abas das telas e os temas da loja.
// Temas: a loja é a mesma que o app usa (src-tauri/src/store.rs, BASE). Cada tema escolhido passa pelo
// `themeCss` (themes.js = normalize + cssFor do app, gerado por scripts/site-themes.mjs) e entra como
// <style id="dc-theme"> depois do dc.css. A escolha fica no localStorage ("dc-site-theme") e o <head> de
// cada página a aplica antes de desenhar. Noir = sem folha extra.
import { themeCss } from "./themes.js";

const STORE = "https://nickmaglowsch.github.io/lobby-companion-themes";
const KEY = "dc-site-theme";

// ---------------------------------------------------------------- abas
for (const list of document.querySelectorAll('[role="tablist"]')) {
  const tabs = [...list.querySelectorAll('[role="tab"]')];
  const ids = (tab) => (tab.getAttribute("aria-controls") || "").split(/\s+/).filter(Boolean);
  const select = (tab, focus) => {
    for (const t of tabs) {
      const on = t === tab;
      t.setAttribute("aria-selected", String(on));
      t.tabIndex = on ? 0 : -1;
      for (const id of ids(t)) document.getElementById(id)?.toggleAttribute("hidden", !on);
    }
    if (focus) tab.focus();
  };
  tabs.forEach((tab, i) => {
    tab.addEventListener("click", () => select(tab));
    tab.addEventListener("keydown", (e) => {
      const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
      if (step) select(tabs[(i + step + tabs.length) % tabs.length], true);
    });
  });
}

// ---------------------------------------------------------------- temas
const box = document.querySelector("[data-themes]");
const status = document.querySelector("[data-themes-status]");
const say = (text) => status && (status.textContent = text);
const saved = () => {
  try { return JSON.parse(localStorage.getItem(KEY) || "null"); } catch { return null; }
};

function wear(css) {
  let el = document.getElementById("dc-theme");
  if (!css) return el?.remove();
  if (!el) {
    el = document.createElement("style");
    el.id = "dc-theme";
    document.head.appendChild(el);
  }
  el.textContent = css;
}

function mark(id) {
  for (const b of box.querySelectorAll("[data-theme]")) b.setAttribute("aria-pressed", String(b.dataset.theme === id));
}

const HEX = /^#[0-9a-f]{3,8}$/i;

function chip(entry) {
  const b = document.createElement("button");
  b.type = "button";
  b.className = "theme";
  b.dataset.theme = entry.id;
  b.dataset.file = entry.file;
  b.setAttribute("aria-pressed", "false");
  const sw = document.createElement("span");
  sw.className = "swatches";
  sw.setAttribute("aria-hidden", "true");
  for (const c of (entry.colors || []).slice(0, 5)) {
    if (typeof c !== "string" || !HEX.test(c)) continue;
    const i = document.createElement("i");
    i.style.background = c;
    sw.appendChild(i);
  }
  const name = document.createElement("b");
  name.textContent = String(entry.name || entry.id).slice(0, 40);
  const desc = document.createElement("small");
  desc.textContent = String(entry.description || "").slice(0, 140);
  b.title = `${entry.name} · ${entry.author || ""}`.slice(0, 100);
  b.append(sw, name, desc);
  return b;
}

let loading = null;
function loadStore() {
  loading ??= (async () => {
    say("Carregando os temas da loja…");
    try {
      const res = await fetch(`${STORE}/index.json`, { cache: "no-cache" });
      const index = await res.json();
      const list = (Array.isArray(index?.themes) ? index.themes : [])
        .filter((t) => t && typeof t.id === "string" && /^[a-z0-9][a-z0-9-]{0,39}$/.test(t.id) && typeof t.file === "string" && /^themes\/[\w.-]+\.json$/.test(t.file) && t.css !== true);
      box.append(...list.map(chip));
      mark(saved()?.id || "noir");
      say(`${list.length} temas da loja, mais o Noir. Clique para vestir o site.`);
    } catch {
      say("Não deu para abrir a loja de temas agora. O site segue no Noir.");
    }
  })();
  return loading;
}

async function choose(button) {
  const id = button.dataset.theme;
  if (id === "noir") {
    wear(null);
    localStorage.removeItem(KEY);
    mark("noir");
    return say("Noir, o tema padrão do app.");
  }
  say(`Abrindo ${button.querySelector("b").textContent}…`);
  try {
    const res = await fetch(`${STORE}/${button.dataset.file}`);
    const css = themeCss(await res.json());
    if (!css) return say("Esse tema não passou na conferência do app e ficou de fora.");
    wear(css);
    try { localStorage.setItem(KEY, JSON.stringify({ id, css })); } catch {}
    mark(id);
    say(`${button.querySelector("b").textContent} no site inteiro. No app, o mesmo arquivo veste a janela.`);
  } catch {
    say("Não deu para baixar esse tema agora.");
  }
}

if (box) {
  box.addEventListener("click", (e) => {
    const b = e.target.closest("[data-theme]");
    if (b) choose(b);
  });
  // A loja só é pedida quando a seção chega perto da tela (ou já há um tema da loja escolhido).
  if (saved()) loadStore();
  else new IntersectionObserver((seen, obs) => {
    if (seen.some((s) => s.isIntersecting)) { obs.disconnect(); loadStore(); }
  }, { rootMargin: "400px" }).observe(box);
}
