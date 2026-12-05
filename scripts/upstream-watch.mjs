// Vigia do deadlock-api: confere no openapi se as rotas que hoje não aceitam o modo de jogo passaram a
// aceitar o Street Brawl (parâmetro `game_mode`, ou um valor de Street Brawl no `match_mode`).
// Roda toda semana pelo .github/workflows/upstream-watch.yml, que reabre a issue ligada à lacuna.
//
//   node scripts/upstream-watch.mjs                  baixa https://api.deadlock-api.com/openapi.json
//   node scripts/upstream-watch.mjs --file x.json    lê o openapi de um arquivo (teste sem rede)
//   node scripts/upstream-watch.mjs --out <pasta>    grava <pasta>/<issue>.md, o comentário de cada issue a reabrir
//
// Código de saída: 0 = nada a fazer; 2 = uma lacuna ligada a uma issue fechou (reabrir); 1 = erro (rede,
// openapi inválido ou rota que sumiu, talvez renomeada: conferir à mão; o --out é gravado mesmo assim).
// No GitHub Actions também escreve o resumo do job ($GITHUB_STEP_SUMMARY) e avisa as lacunas sem issue.
import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const API_URL = "https://api.deadlock-api.com/openapi.json";

// Rotas sem o modo (CLAUDE.md, "Street Brawl"). `issue`: a que volta quando a lacuna fechar; sem issue, só o resumo.
const GAPS = [
  { path: "/v1/analytics/hero-build-stats", issue: 20, what: "Builds do alto elo (top_builds.rs) no Street Brawl" },
  { path: "/v1/analytics/item-wpa-stats", issue: null, what: "WPA dos itens no Street Brawl (builds.rs)" },
  { path: "/v1/builds", issue: null, what: "busca de builds por modo" },
];
const MARK = (path) => `<!-- upstream-watch:${path} -->`;

const args = process.argv.slice(2);
const opt = (name) => {
  const i = args.indexOf(name);
  if (i < 0) return null;
  if (!args[i + 1]) fail(`${name} sem valor`);
  return args[i + 1];
};

function fail(msg) {
  console.error(`upstream-watch: ${msg}`);
  if (process.env.GITHUB_ACTIONS) console.log(`::error title=upstream-watch::${msg}`);
  process.exit(1);
}

async function load() {
  const file = opt("--file");
  if (file) return JSON.parse(readFileSync(file, "utf8"));
  const res = await fetch(API_URL, { signal: AbortSignal.timeout(60_000) });
  if (!res.ok) fail(`${API_URL} respondeu ${res.status}`);
  return res.json();
}

// `$ref` local ("#/components/…") até o objeto de verdade.
function resolve(api, node, seen = new Set()) {
  if (!node || typeof node !== "object" || typeof node.$ref !== "string") return node;
  if (seen.has(node.$ref)) return node;
  seen.add(node.$ref);
  const target = node.$ref
    .replace(/^#\//, "")
    .split("/")
    .reduce((o, k) => o?.[k.replace(/~1/g, "/").replace(/~0/g, "~")], api);
  return resolve(api, target, seen);
}

// O esquema inteiro como texto, com os `$ref` abertos (enum, oneOf, descrição…), para procurar o Street Brawl.
function text(api, node, depth = 0) {
  if (depth > 8 || node == null) return "";
  node = resolve(api, node);
  if (typeof node !== "object") return String(node);
  return Object.values(node)
    .map((v) => text(api, v, depth + 1))
    .join(" ");
}

const BRAWL = /street[\s_-]?brawl/i;

function check(api, gap) {
  const op = api.paths?.[gap.path]?.get;
  if (!op) return { ...gap, state: "missing", why: "rota não está mais no openapi" };
  const params = [...(api.paths[gap.path].parameters ?? []), ...(op.parameters ?? [])].map((p) => resolve(api, p));
  const game = params.find((p) => p?.name === "game_mode");
  if (game) {
    const values = text(api, game.schema);
    const brawl = BRAWL.test(values) ? " (com `street_brawl`)" : "";
    return { ...gap, state: "accepts", why: `parâmetro \`game_mode\`${brawl}` };
  }
  const match = params.find((p) => p?.name === "match_mode");
  if (match && BRAWL.test(`${match.description ?? ""} ${text(api, match.schema)}`))
    return { ...gap, state: "accepts", why: "`match_mode` com um valor de Street Brawl" };
  return { ...gap, state: "missing-mode", why: "sem `game_mode`" + (match ? " (o `match_mode` não fala de Street Brawl)" : "") };
}

const api = await load().catch((e) => fail(`não consegui ler o openapi: ${e.message}`));
if (!api?.paths) fail("o openapi não tem `paths`");

const results = GAPS.map((gap) => check(api, gap));
const label = { accepts: "ACEITA o modo", "missing-mode": "não aceita o modo", missing: "SUMIU" };
const source = opt("--file") ?? API_URL;
console.log(`openapi: ${source} (versão ${api.info?.version ?? "?"})`);
for (const r of results)
  console.log(`- ${r.path}: ${label[r.state]} — ${r.why}${r.issue ? ` [#${r.issue}]` : ""}`);

const reopen = results.filter((r) => r.state === "accepts" && r.issue);
const missing = results.filter((r) => r.state === "missing");
const info = results.filter((r) => r.state === "accepts" && !r.issue);

const out = opt("--out");
if (out) {
  mkdirSync(out, { recursive: true });
  for (const r of reopen)
    writeFileSync(
      join(out, `${r.issue}.md`),
      [
        MARK(r.path),
        `O vigia do deadlock-api (\`scripts/upstream-watch.mjs\`, toda semana) viu que \`${r.path}\` passou a aceitar o modo de jogo: ${r.why}.`,
        "",
        `Reabrindo para tratar: ${r.what}. Conferir com uma consulta de verdade (por exemplo \`&game_mode=street_brawl\`) se o resultado muda — a documentação pode chegar antes do filtro funcionar.`,
        "",
        `openapi versão ${api.info?.version ?? "?"}.`,
      ].join("\n") + "\n",
    );
}

if (process.env.GITHUB_STEP_SUMMARY) {
  const rows = results.map((r) => `| \`${r.path}\` | ${label[r.state]} | ${r.why} | ${r.issue ? `#${r.issue}` : "—"} |`);
  appendFileSync(
    process.env.GITHUB_STEP_SUMMARY,
    ["## Vigia do deadlock-api", "", `openapi versão ${api.info?.version ?? "?"}`, "", "| Rota | Estado | Detalhe | Issue |", "|---|---|---|---|", ...rows, ""].join("\n") + "\n",
  );
}
if (process.env.GITHUB_ACTIONS)
  for (const r of info) console.log(`::notice title=upstream-watch::${r.path} passou a aceitar o modo (${r.why}); ${r.what}`);

if (missing.length) fail(`rota fora do openapi: ${missing.map((r) => r.path).join(", ")} (renomeada? atualizar GAPS)`);
if (reopen.length) {
  console.log(`reabrir: ${reopen.map((r) => `#${r.issue}`).join(", ")}`);
  process.exit(2);
}
console.log("nada mudou");
