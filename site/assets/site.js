// O comportamento do site, num arquivo só: as abas das telas e os temas (os embutidos no app e os da loja).
// Temas embutidos: `OFFICIAL_THEMES` (a lista OFFICIAL do app, os JSONs de src/lib/theme/builtin/), já no
// themes.js. Loja: a mesma que o app usa (src-tauri/src/store.rs, BASE). Cada tema escolhido passa pelo
// `themeCss` (themes.js = normalize + cssFor do app, gerado por scripts/site-themes.mjs) e entra como
// <style id="dc-theme"> depois do dc.css. A escolha fica no localStorage ("dc-site-theme") e o <head> de
// cada página a aplica antes de desenhar. Noir = sem folha extra (o noir.css já é ele).
import { OFFICIAL_THEMES, themeCss } from "./themes.js";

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
  if (entry.file) b.dataset.file = entry.file;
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

// Os embutidos no app, na ordem da lista OFFICIAL, logo depois do Noir (que já está no HTML). As amostras são as
// mesmas cinco cores do botão do Noir: fundo, painel, destaque, "bom" e texto (sem repetir). A descrição do JSON é em inglês
// (a do app); aqui vale a em português, se houver (um tema novo sem ela mostra a do JSON).
const official = new Map(OFFICIAL_THEMES.map((t) => [t.id, t]));
const PT = {
  coringa: "Terno roxo, cabelo verde-ácido e um sorriso vermelho torto: uma noite caótica com títulos verde-limão e avisos em laranja.",
};
const officialNames = () => OFFICIAL_THEMES.map((t) => t.name).join(", ");
function addOfficial() {
  for (const t of OFFICIAL_THEMES) {
    if (box.querySelector(`[data-theme="${t.id}"]`)) continue;
    const c = t.colors || {};
    const colors = [...new Set([c.bg, c.panel, c.accent, c.good, c.text])];
    if (colors.length < 5 && c.bad) colors.splice(colors.length - 1, 0, c.bad); // destaque = "bom": entra o "ruim"
    box.append(chip({ ...t, description: PT[t.id] ?? t.description, colors }));
  }
  mark(saved()?.id || "noir");
}

let loading = null;
function loadStore() {
  loading ??= (async () => {
    say("Carregando os temas da loja…");
    try {
      const res = await fetch(`${STORE}/index.json`, { cache: "no-cache" });
      const index = await res.json();
      // Um id do app (Noir, Coringa…) é do app: a loja não o repete, como na janela.
      const list = (Array.isArray(index?.themes) ? index.themes : [])
        .filter((t) => t && typeof t.id === "string" && /^[a-z0-9][a-z0-9-]{0,39}$/.test(t.id) && !official.has(t.id) && typeof t.file === "string" && /^themes\/[\w.-]+\.json$/.test(t.file) && t.css !== true);
      box.append(...list.map(chip));
      mark(saved()?.id || "noir");
      say(`${list.length} temas da loja, mais os do app (${officialNames()}). Clique para vestir o site.`);
    } catch {
      say(`Não deu para abrir a loja de temas agora. Os do app (${officialNames()}) seguem aqui.`);
    }
  })();
  return loading;
}

async function choose(button) {
  const id = button.dataset.theme;
  if (id === "noir") {
    wear(null);
    try { localStorage.removeItem(KEY); } catch {}
    mark("noir");
    return say("Noir, o tema padrão do app.");
  }
  say(`Abrindo ${button.querySelector("b").textContent}…`);
  try {
    const css = themeCss(official.get(id) ?? (await (await fetch(`${STORE}/${button.dataset.file}`)).json()));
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
  addOfficial();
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
