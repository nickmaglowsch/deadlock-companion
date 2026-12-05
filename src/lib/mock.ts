// Dados de exemplo para `npm run dev` no navegador (sem o backend). Nomes e números inventados.
import type { Hero, HeroStat, Player, Rank, Settings, Status } from "./api";
import { query } from "./env";
import { mockMeta } from "./meta/mock";
import { overlayMock } from "./overlay/mock";
import { DEFAULT_TIMERS } from "./overlay/api";
import { mockProfile } from "./profile/mock";
import { mockMatch } from "./match/mock";
import { mockBuilds } from "./builds/mock";

const IMG = "https://assets-bucket.deadlock-api.com/assets-api-res/images";

const heroes: Hero[] = [
  ["Abrams", "atlas"], ["Bebop", "bebop"], ["Dynamo", "dynamo"], ["Haze", "haze"],
  ["Infernus", "inferno"], ["Lady Geist", "spectre"], ["McGinnis", "engineer"], ["Seven", "gigawatt"],
].map(([name, file], i) => ({
  id: i + 1,
  name,
  className: `hero_${file}`,
  heroType: null,
  icon: `${IMG}/heroes/${file}_sm.webp`,
  card: `${IMG}/heroes/${file}_card.webp`,
}));

const heroStats: HeroStat[] = heroes.map((h, i) => {
  const matches = 40_000 + i * 9_137;
  const wins = Math.round(matches * (0.46 + ((i * 7) % 9) / 100));
  return { heroId: h.id, wins, losses: matches - wins, matches, totalKills: matches * 6, totalDeaths: matches * 6, totalAssists: matches * 9, totalNetWorth: matches * 31_000 };
});

const settings: Settings = {
  rankTier: 6, days: 14, postGame: true, checkUpdates: true, language: "", clientLocale: "pt_BR", theme: "noir", themeSize: null, overlay: { enabled: false, timers: structuredClone(DEFAULT_TIMERS) },
  gameMode: query.get("brawl") === "1" ? "street_brawl" : "normal",
  queue: "all",
  matchReference: "last_win",
  topSource: query.get("topo") === "1" ? "leaders" : "stats",
  topRegion: "europe",
};

const status = (): Status => ({
  installed: true,
  accountId: query.get("semconta") === "1" ? null : 12345,
  gameRunning: query.get("jogo") === "1",
  locale: query.get("lang") ?? "pt_BR",
});

const now = Math.floor(Date.now() / 1000);
/** `?semranqueada=1`: só 2 casuais no histórico (issue #18: as filas Ranqueadas e Street Brawl ficam vazias). */
const onlyCasual = query.get("semranqueada") === "1";
const player: Player = {
  accountId: 12345,
  rank: { badge: 74, rank: 7, subrank: 4, last_match: null },
  matches: Array.from({ length: onlyCasual ? 2 : 40 }, (_, i) => ({
    match_id: 9_000_000 + i,
    hero_id: heroes[i % heroes.length].id,
    start_time: now - i * 5400,
    match_duration_s: 1500 + i * 60,
    match_result: i % 3 === 0 ? 1 : 0,
    player_team: 0,
    player_kills: 3 + (i % 7),
    player_deaths: 2 + (i % 5),
    player_assists: 6 + (i % 9),
    net_worth: 24_000 + i * 900,
    last_hits: 140 + i * 5,
    // Ranqueada, casual, casual, Street Brawl, de novo.
    game_mode: !onlyCasual && i % 4 === 3 ? 4 : 1,
    match_mode: !onlyCasual && i % 4 === 0 ? 4 : 1,
  })),
};

const ranks: Rank[] = ["Obscurus", "Initiate", "Seeker", "Alchemist", "Arcanist", "Ritualist", "Emissary", "Archon", "Oracle", "Phantom", "Ascendant", "Eternus"]
  .map((name, tier) => ({ tier, name, color: "#c8aa6e", images: { small: `${IMG}/ranks/rank${String(tier).padStart(2, "0")}_lg.png` } }));

function mockThemes(cmd: string, args: Record<string, unknown>): unknown {
  const KEY = "dc-mock-themes";
  const read = (): Record<string, unknown> => {
    try { return JSON.parse(localStorage.getItem(KEY) ?? "{}"); } catch { return {}; }
  };
  const all = read();
  const id = args.id as string;
  if (cmd === "active_theme") {
    const chosen = query.get("tema") ?? (all["@active"] as string | undefined) ?? "noir";
    return { id: chosen, theme: all[chosen] ?? null };
  }
  if (cmd === "official_themes") return [];
  if (cmd === "list_themes") return Object.entries(all).filter(([k]) => k !== "@active").map(([file, theme]) => ({ file, theme }));
  if (cmd === "save_theme") all[id] = args.theme;
  else if (cmd === "delete_theme") delete all[id];
  else if (cmd === "choose_theme") all["@active"] = id;
  else return undefined;
  try { localStorage.setItem(KEY, JSON.stringify(all)); } catch { /* sem armazenamento */ }
}

/** Estúdio no navegador: exportar baixa o arquivo pelo navegador; a pasta dos temas não existe. */
function mockFiles(cmd: string, args: Record<string, unknown>): unknown {
  if (cmd === "open_themes_folder") return undefined;
  const name = args.name as string;
  const bytes = Uint8Array.from(atob(args.base64 as string), (c) => c.charCodeAt(0));
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([bytes]));
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  return `Downloads/${name}`;
}

export function mock(cmd: string, args: Record<string, unknown>): unknown {
  if (cmd === "save_download" || cmd === "open_themes_folder") return mockFiles(cmd, args);
  args = { ...args, gameMode: settings.gameMode }; // o modo das configurações (o backend lê de lá; `?brawl=1`)
  if (cmd.startsWith("meta_")) return mockMeta(cmd, args);
  if (cmd.startsWith("overlay_") || cmd === "get_game_state") return overlayMock(cmd, args);
  if (cmd.startsWith("get_profile")) return mockProfile(cmd, settings.queue);
  if (cmd.startsWith("get_match") || cmd === "take_pending_match") return mockMatch(cmd, args);
  if (cmd === "get_shop_items" || cmd === "get_hero_builds" || cmd === "get_top_builds") return mockBuilds(cmd, args);
  if (cmd.startsWith("my_builds_")) return mockBuilds(cmd, args);
  if (cmd.endsWith("_theme") || cmd.endsWith("_themes") || cmd === "official_themes") return mockThemes(cmd, args);
  if (cmd === "save_settings") return Object.assign(settings, (args as { settings: Settings }).settings);
  const fake: Record<string, unknown> = {
    get_status: status(),
    get_settings: settings,
    get_heroes: heroes,
    get_hero_stats: heroStats,
    get_player: query.get("semconta") === "1" ? null : player,
    get_ranks: ranks,
    // `?update=1`: o aviso de versão nova (prévia do estúdio).
    get_update: query.has("update") ? { version: "v0.2.0", current: "0.1.0", notes: "", url: "https://github.com/nickmaglowsch/deadlock-companion/releases" } : null,
    check_update: null,
    store_items: [],
  };
  return fake[cmd];
}
