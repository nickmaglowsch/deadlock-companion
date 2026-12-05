// Perfil (`profile.rs`): elo e evolução, os seus heróis contra o seu elo, você contra o próximo elo.
import { call } from "$lib/api";

/** Ponto da evolução do elo (`profile.json`): o `badge` vale a partir de `time`. */
export interface RankPoint { time: number; badge: number; matchId?: number }

export interface Percentile {
  /** % de jogadores ranqueados abaixo do seu elo. */
  below: number;
  /** % com o seu elo ou acima ("top X%"). */
  top: number;
  players: number;
  /** Jogadores por tier 0–11. */
  tiers: number[];
}

export interface Overview {
  accountId: number;
  /** Opt-out no deadlock-api.com (403): nada mais vem. */
  protected: boolean;
  badge: number | null;
  history: RankPoint[];
  percentile: Percentile | null;
}

export interface HeroRef { matches: number; winRate: number; kda: number; soulsPerMin: number; lastHitsPerMin: number }

export interface HeroRow {
  heroId: number;
  matches: number;
  winRate: number;
  kda: number;
  soulsPerMin: number;
  lastHitsPerMin: number;
  lastPlayed: number;
  /** Média do herói no seu elo (null: poucas partidas ou sem dados). */
  reference: HeroRef | null;
}

/** `queue`: fila dos seus números; no Street Brawl a referência é de todos os elos. */
export interface HeroesView { protected: boolean; tier: number; days: number; queue: import("$lib/api").Settings["queue"]; rows: HeroRow[] }

export type MetricKey = "kills" | "deaths" | "assists" | "souls" | "lastHits";

export interface Metric {
  key: MetricKey;
  lowerIsBetter: boolean;
  you: number;
  reference: number;
  delta: number;
  /** Meia largura do intervalo de 95% da diferença. */
  margin: number;
  n: number;
  clear: boolean;
}

/** `queue`: fila das suas partidas e da referência; no Street Brawl (sem elo) nada é comparado. */
export interface VsNext { tier: number; sameTier: boolean; days: number; queue: import("$lib/api").Settings["queue"]; matches: number; minMatches: number; metrics: Metric[] }

export const profileApi = {
  /** null = nenhuma conta da Steam vista. */
  overview: () => call<Overview | null>("get_profile"),
  heroes: () => call<HeroesView | null>("get_profile_heroes"),
  /** null = sem elo (não há "próximo"). */
  vsNext: () => call<VsNext | null>("get_profile_vs_next"),
};
