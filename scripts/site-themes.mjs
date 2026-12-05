// Gera o que o site (site/) precisa dos temas do app, a partir do código do app:
// - site/assets/themes.js: `themeCss(json)` = `normalize` (schema.ts) + `cssFor` (apply.ts), num bundle, e
//   `OFFICIAL_THEMES`, os temas embutidos do app: a lista `OFFICIAL` de official.svelte.ts, na mesma ordem, com
//   o JSON de src/lib/theme/builtin/<id>.json sem as fontes embutidas. Um tema embutido novo entra sozinho;
// - site/assets/noir.css: o `:root` do tema Noir (src/lib/theme/builtin/noir.json), tal como a janela
//   o aplica, sem as fontes embutidas (o site serve gloock.woff2 e jost.woff2 de site/assets/fonts/).
// Rode depois de mudar o schema.ts, o apply.ts, a lista OFFICIAL ou um JSON de builtin/:   node scripts/site-themes.mjs
// No CI:   node scripts/site-themes.mjs --check   (falha se os arquivos do site estiverem velhos)
import { readFileSync, writeFileSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { build } from "rolldown";

const root = new URL("..", import.meta.url);
const path = (p) => new URL(p, root);
const check = process.argv.includes("--check");

// Os temas embutidos, na ordem de `OFFICIAL` (o primeiro é o principal, o Noir). Sem `assets`: o site serve
// as fontes (Gloock e Jost) de site/assets/fonts/, e uma imagem embutida pesaria demais no themes.js.
const officialSrc = readFileSync(path("src/lib/theme/official.svelte.ts"), "utf8");
const officialIds = officialSrc
  .match(/export const OFFICIAL\b[^=]*=\s*\[([^\]]*)\]/)?.[1]
  .match(/"([^"]+)"/g)
  ?.map((q) => q.slice(1, -1));
if (!officialIds?.length) throw new Error("não achei a lista OFFICIAL em src/lib/theme/official.svelte.ts");
const officialThemes = officialIds.map((id) => {
  const json = JSON.parse(readFileSync(path(`src/lib/theme/builtin/${id}.json`), "utf8"));
  if (json.id !== id) throw new Error(`builtin/${id}.json tem o id "${json.id}"`);
  return { ...json, assets: {} };
});

const out = await build({
  input: path("scripts/site-themes.entry.ts").pathname.replace(/^\/([A-Za-z]:)/, "$1"),
  write: false,
  output: { format: "esm", minify: true },
});
const bundle =
  `// Gerado por scripts/site-themes.mjs a partir de src/lib/theme/ (schema.ts, apply.ts e os temas embutidos). Não edite.\n` +
  `${out.output[0].code.trimEnd()}\nexport const OFFICIAL_THEMES=${JSON.stringify(officialThemes)};\n`;

// O mesmo bundle, no Node: confere os temas embutidos e gera o Noir.
const dir = mkdtempSync(join(tmpdir(), "site-themes-"));
const tmp = join(dir, "themes.mjs");
writeFileSync(tmp, bundle);
const { themeCss, OFFICIAL_THEMES } = await import(pathToFileURL(tmp).href);
rmSync(dir, { recursive: true, force: true });

for (const t of OFFICIAL_THEMES) if (!themeCss(t)) throw new Error(`builtin/${t.id}.json não passou no normalize`);
const noir = OFFICIAL_THEMES.find((t) => t.id === "noir");
if (!noir) throw new Error("o Noir não está na lista OFFICIAL");
const css = themeCss(noir);
const noirCss = `/* Gerado por scripts/site-themes.mjs a partir de src/lib/theme/builtin/noir.json. Não edite. */\n${css.replace(/;/g, ";\n  ").replace("{", "{\n  ").replace(/\s*}$/, "\n}")}\n`;

const files = { "site/assets/themes.js": bundle, "site/assets/noir.css": noirCss };
let stale = false;
for (const [file, text] of Object.entries(files)) {
  let old = "";
  try { old = readFileSync(path(file), "utf8"); } catch {}
  if (old.replace(/\r\n/g, "\n") === text) continue;
  if (check) { console.error(`${file} está velho: rode node scripts/site-themes.mjs`); stale = true; }
  else { writeFileSync(path(file), text); console.log(`escrito ${file} (${text.length} bytes)`); }
}
if (stale) process.exit(1);
if (check) console.log("site/assets/themes.js e noir.css em dia");
