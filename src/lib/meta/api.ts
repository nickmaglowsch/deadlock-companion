// Meta (F3): tier list, tendência e confrontos (`src-tauri/src/meta.rs`).
import { call, type HeroStat } from "$lib/api";

export type Grade = "S+" | "S" | "A" | "B" | "C" | "D";
export const GRADES: Grade[] = ["S+", "S", "A", "B", "C", "D"];

/** Linha da tier list: estatística do herói + WR ajustado pela amostra (0–100) e nota. */
export interface TierRow extends HeroStat {
  score: number;
  grade: Grade;
}

export interface TierList {
  rows: TierRow[];
  /** WR médio das partidas (0–100). */
  mean: number;
  /** Força da priori (partidas fictícias) do ajuste. */
  prior: number;
}

export interface Trend {
  heroId: number;
  /** WR da metade recente do período menos o da anterior, em pontos; null sem dados nas duas. */
  delta: number | null;
  /** WR (0–100) de cada dia, do mais antigo ao mais novo. */
  points: number[];
}

/** Um herói do outro lado (inimigo ou aliado). */
export interface Pair {
  heroId: number;
  wins: number;
  matches: number;
  /** WR do herói escolhido com/contra este (0–100). */
  wr: number;
  /** WR ajustado pela amostra menos o WR base, em pontos. Lista vem do maior para o menor. */
  delta: number;
}

export interface Side {
  /** WR base do herói nestas linhas (0–100). */
  base: number;
  pairs: Pair[];
}

export interface Matchups {
  heroId: number;
  enemies: Side;
  allies: Side;
}

export const metaApi = {
  tierList: () => call<TierList>("meta_tier_list"),
  trends: () => call<Trend[]>("meta_trends"),
  matchups: (heroId: number, sameLane: boolean) => call<Matchups>("meta_matchups", { heroId, sameLane }),
};
