// Gera o que o site (site/) precisa dos temas do app, a partir do código do app:
// - site/assets/themes.js: `themeCss(json)` = `normalize` (schema.ts) + `cssFor` (apply.ts), num bundle;
// - site/assets/noir.css: o `:root` do tema Noir (src/lib/theme/builtin/noir.json), tal como a janela
//   o aplica, sem as fontes embutidas (o site serve gloock.woff2 e jost.woff2 de site/assets/fonts/).
// Rode depois de mudar o schema.ts, o apply.ts ou o noir.json:   node scripts/site-themes.mjs
// No CI:   node scripts/site-themes.mjs --check   (falha se os arquivos do site estiverem velhos)
import { readFileSync, writeFileSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { build } from "rolldown";

const root = new URL("..", import.meta.url);
const path = (p) => new URL(p, root);
const check = process.argv.includes("--check");

const out = await build({
  input: path("scripts/site-themes.entry.ts").pathname.replace(/^\/([A-Za-z]:)/, "$1"),
  write: false,
  output: { format: "esm", minify: true },
});
const bundle = `// Gerado por scripts/site-themes.mjs a partir de src/lib/theme/ (schema.ts e apply.ts). Não edite.\n${out.output[0].code}`;

// O mesmo bundle, no Node, para o Noir.
const dir = mkdtempSync(join(tmpdir(), "site-themes-"));
const tmp = join(dir, "themes.mjs");
writeFileSync(tmp, bundle);
const { themeCss } = await import(pathToFileURL(tmp).href);
rmSync(dir, { recursive: true, force: true });

const noir = JSON.parse(readFileSync(path("src/lib/theme/builtin/noir.json"), "utf8"));
const css = themeCss({ ...noir, assets: {} });
if (!css) throw new Error("o noir.json não passou no normalize");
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
