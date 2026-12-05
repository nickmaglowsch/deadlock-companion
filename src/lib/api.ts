// Ponte com o backend (comandos do Tauri). No navegador (`npm run dev`), dados de exemplo (`mock.ts`).
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { mocked, preview } from "./env";
import type { TimerSettings } from "./overlay/api";

/** O que o app sabe da Steam agora (`app.rs` / `steam.rs`). */
export interface Status {
  installed: boolean;
  /** Account id (SteamID3) da conta logada. */
  accountId: number | null;
  gameRunning: boolean;
  /** Idioma em uso pelo app ("pt_BR"). */
  locale: string;
}

export interface Settings {
  /** Elo mínimo das estatísticas: tier 0–11 (média do lobby). */
  rankTier: number;
  days: number;
  postGame: boolean;
  checkUpdates: boolean;
  language: string;
  clientLocale: string;
  theme: string;
  themeSize: [number, number] | null;
  /** Overlay na partida (`overlay.rs`) e os timers manuais dele (`timers.rs`). */
  overlay: { enabled: boolean; timers: TimerSettings };
  /** Modo das estatísticas (`dapi::GameMode`; `$lib/mode/mode`). */
  gameMode: "normal" | "street_brawl";
  /** Fila das suas partidas no Início e no Perfil (`dapi::Queue`; `$lib/queue/queue`). */
  queue: "all" | "ranked" | "casual" | "street_brawl";
  /** Referência do Resumo da partida (`postgame::Reference`): a última vitória ou a média das últimas. */
  matchReference: "last_win" | "recent_wins";
  /** Fonte do cartão "Builds do alto elo" (`top_builds::TopSource`): a estatística ou os jogadores do topo. */
  topSource: "stats" | "leaders";
  /** Região do leaderboard nos jogadores do topo (`top_builds::Region`). */
  topRegion: "europe" | "north_america" | "south_america" | "asia" | "oceania";
}

export interface Hero {
  id: number;
  name: string;
  className: string;
  heroType: string | null;
  icon: string | null;
  card: string | null;
}

export interface HeroStat {
  heroId: number;
  wins: number;
  losses: number;
  matches: number;
  totalKills: number;
  totalDeaths: number;
  totalAssists: number;
  totalNetWorth: number;
}

/** Elo como o deadlock-api devolve (`/v1/players/{id}/rank`). */
export interface PlayerRank { badge: number; rank: number; subrank: number; last_match: unknown }

/** Linha do histórico (`/v1/players/{id}/match-history`), só o que a janela usa. */
export interface MatchRow {
  match_id: number;
  hero_id: number;
  start_time: number;
  match_duration_s: number;
  match_result: number;
  player_team: number;
  player_kills: number;
  player_deaths: number;
  player_assists: number;
  net_worth: number;
  last_hits?: number;
  /** 1 = normal, 4 = Street Brawl. */
  game_mode?: number;
  /** 1 = sem ranque (casual), 4 = ranqueada, 2 = lobby privado. */
  match_mode?: number;
}

export interface Player { accountId: number; rank: PlayerRank | null; matches: MatchRow[] }

export interface Rank { tier: number; name: string; color: string; images: Record<string, string> }

export interface UpdateInfo { version: string; current: string; notes: string; url: string }
export interface UpdateProgress { downloaded: number; total: number | null }

/** Um tema da loja (`store.rs`). */
export interface StoreItem { id: string; name: string; author: string; description: string; colors: string[]; css: boolean; file: string; hash: string; image: string; added: string; updated: string }

/** Comando do backend (no navegador, o mock). Exportado para os módulos de cada recurso. */
export async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!mocked) return invoke<T>(cmd, args);
  return (await import("./mock")).mock(cmd, args ?? {}) as T;
}

/** Evento do backend (no navegador, com o mock, nunca chega). */
export function on<T>(event: string, cb: (payload: T) => void): Promise<UnlistenFn> {
  return mocked ? Promise.resolve(() => {}) : listen<T>(event, (e) => cb(e.payload));
}

export const api = {
  status: () => call<Status>("get_status"),
  onStatus: (cb: (s: Status) => void) => on("status", cb),
  settings: () => call<Settings>("get_settings"),
  saveSettings: (settings: Settings) => call<Settings>("save_settings", { settings }),
  heroes: () => call<Hero[]>("get_heroes"),
  heroStats: () => call<HeroStat[]>("get_hero_stats"),
  /** Elo e histórico da conta da Steam; null = nenhuma conta vista. `refresh`: o botão "Atualizar"
   * (busca de novo sem esperar a validade do cache, com folga de 1 min). */
  player: (refresh = false) => call<Player | null>("get_player", { refresh }),
  ranks: () => call<Rank[]>("get_ranks"),
  // ----- atualização -----
  update: () => call<UpdateInfo | null>("get_update"),
  checkUpdate: () => call<UpdateInfo | null>("check_update"),
  installUpdate: () => call<void>("install_update"),
  onUpdate: (cb: (u: UpdateInfo) => void) => on("update-available", cb),
  onUpdateProgress: (cb: (p: UpdateProgress) => void) => on("update-progress", cb),
  // ----- temas (`themes.rs`) -----
  activeTheme: () => call<{ id: string; theme: unknown }>("active_theme"),
  themes: () => call<{ file: string; theme: unknown }[]>("list_themes"),
  saveTheme: (id: string, theme: unknown) => call<void>("save_theme", { id, theme }),
  deleteTheme: (id: string) => call<void>("delete_theme", { id }),
  chooseTheme: (id: string, size: [number, number] | null) => call<void>("choose_theme", { id, size }),
  openThemesFolder: () => call<void>("open_themes_folder"),
  /** Estúdio de temas: uma janela à parte (`themes.rs`); no navegador, outra aba com `?estudio=1`. */
  openStudio: async () => (mocked ? void (preview || open("/?estudio=1", "_blank")) : call<void>("open_studio")),
  /** Grava em Downloads um arquivo que o estúdio montou; devolve o caminho. */
  saveDownload: (name: string, base64: string) => call<string>("save_download", { name, base64 }),
  onTheme: (cb: () => void) => on("theme", cb),
  storeItems: (force: boolean) => call<StoreItem[]>("store_items", { force }),
  storeTheme: (id: string) => call<unknown>("store_theme", { id }),
  storeImage: (id: string) => call<string>("store_image", { id }),
  officialThemes: () => call<unknown[]>("official_themes"),
  /** Versão instalada ("dev" no navegador). */
  version: () => (mocked ? Promise.resolve("dev") : invoke<string>("plugin:app|version")),
  /** A janela principal já desenhou: o backend mostra ela (nasce escondida para não piscar em branco). */
  mainReady: () => (mocked ? Promise.resolve() : invoke<void>("main_ready")),
  /** Abre o link no navegador do sistema. */
  openUrl: (url: string) => (mocked ? void open(url, "_blank") : void invoke("plugin:opener|open_url", { url })),
};

export { pct, num, fixed } from "./i18n/index.svelte";

/** Win rate de 0 a 100 (o `pct` espera assim); 0 sem partidas. */
export const winRate = (wins: number, matches: number) => (matches > 0 ? (100 * wins) / matches : 0);

/** A partida foi vitória do jogador (`match_result` é o time que venceu). */
export const won = (m: MatchRow) => m.match_result === m.player_team;
