// Pós-partida (`postgame.rs`): a partida reduzida, a comparação com a média do herói e os itens.
import { call, on } from "$lib/api";

/** Um jogador da partida: herói e números (nada que identifique a pessoa). */
export interface MatchPlayer {
  slot: number;
  team: number;
  heroId: number;
  /** Rota designada (o mesmo número nos dois times é a mesma rota). */
  lane: number;
  kills: number;
  deaths: number;
  assists: number;
  netWorth: number;
  lastHits: number;
  denies: number;
  level: number;
  damage: number;
  healing: number;
  damageTaken: number;
  /** 1 = MVP, 2 e 3 = os seguintes. */
  mvpRank: number | null;
  /** `[segundo, almas]` ao longo da partida (começa em `[0, 0]`). */
  souls: [number, number][];
  /** Só do próprio jogador. */
  items: { t: number; id: number; sold: number | null }[];
  /** Só do próprio jogador. */
  deathList: { t: number; killerHero: number | null; respawnS: number }[];
}

export interface MatchData {
  matchId: number;
  startTime: number;
  durationS: number;
  winningTeam: number;
  averageBadge: [number, number];
  /** Índice do jogador em `players` (null: a conta não está nesta partida). */
  me: number | null;
  players: MatchPlayer[];
}

export type MetricId = "souls" | "lastHits" | "damage" | "deaths" | "ka";

export interface Metric {
  id: MetricId;
  mine: number;
  avg: number;
  /** Variação normal: diferença menor que isto não conta. */
  margin: number;
  lowerBetter: boolean;
  verdict: "better" | "worse" | "even";
}

export interface Compare {
  /** Tier comparado (null = todos os elos). */
  tier: number | null;
  /** O próximo do seu elo (ou do elo médio da partida). */
  suggested: number | null;
  heroId: number;
  minMinutes: number;
  maxMinutes: number;
  days: number;
  matches: number;
  smallSample: boolean;
  metrics: Metric[];
}

/** A sua última vitória com o herói da partida (`postgame::get_match_last_win`), com os mesmos números do Resumo. */
export interface LastWin {
  matchId: number;
  startTime: number;
  durationS: number;
  kills: number;
  deaths: number;
  assists: number;
  values: { id: MetricId; value: number }[];
}

export interface ItemAsset {
  id: number;
  name: string;
  icon: string | null;
  /** `weapon`, `vitality` ou `spirit`. */
  slot: string;
  tier: number;
  cost: number;
}

export const matchApi = {
  /** null: o deadlock-api ainda não tem a partida. */
  get: (matchId: number) => call<MatchData | null>("get_match", { matchId }),
  /** `tier`: undefined = o sugerido, -1 = todos os elos, 0–11 = o tier. */
  compare: (matchId: number, tier?: number) => call<Compare | null>("get_match_compare", { matchId, tier: tier ?? null }),
  items: () => call<ItemAsset[]>("get_match_items"),
  /** null: nenhuma vitória com o herói no histórico antes desta partida. */
  lastWin: (matchId: number) => call<LastWin | null>("get_match_last_win", { matchId }),
  /** A partida que a abertura automática deixou esperando a janela. */
  takePending: () => call<number | null>("take_pending_match"),
  onOpen: (cb: (matchId: number) => void) => on<number>("match-open", cb),
};
