// Resumo da partida: você contra uma referência (a sua última vitória, a média das suas últimas
// vitórias ou a média do herói no elo) e o "relatório" de 2 ou 3 frases. Só regras simples com a
// variação normal de cada medida (a mesma do backend, `postgame::metrics`): sem nota, sem IA.
import type { MatchPlayer, Metric, MetricId, RefValue } from "./api";

/** Mesma ordem e mesmas medidas do backend. */
export const IDS: MetricId[] = ["souls", "lastHits", "damage", "deaths", "ka"];
/** Medidas por minuto (o resto são contagens da partida). */
export const RATE = new Set<MetricId>(["souls", "lastHits", "damage"]);
/** Contra uma partida sua: variação normal por minuto em fração, contagens em unidades. */
export const MARGIN: Record<MetricId, number> = { souls: 0.12, lastHits: 0.15, damage: 0.2, deaths: 1, ka: 1.5 };
export const LOWER: Record<MetricId, boolean> = { souls: false, lastHits: false, damage: false, deaths: true, ka: false };
/** Frases no relatório, no máximo. */
export const REPORT_MAX = 3;

export type Verdict = "better" | "worse" | "even";

/** Uma medida sua contra a referência. `margin`: diferença menor que isto não conta. */
export interface Cmp {
  id: MetricId;
  mine: number;
  ref: number;
  margin: number;
  lowerBetter: boolean;
}

/** Os seus números como o Resumo mede: por minuto (almas, last hits, dano) ou contagens. */
export function mineOf(me: MatchPlayer, durationS: number): Record<MetricId, number> {
  const minutes = Math.max(60, durationS) / 60;
  return {
    souls: me.netWorth / minutes,
    lastHits: me.lastHits / minutes,
    damage: me.damage / minutes,
    deaths: me.deaths,
    ka: me.kills + me.assists,
  };
}

/** Você contra uma partida sua (ou a média de algumas), com a variação normal de `MARGIN`. As
 * medidas que a referência não tem (o histórico não traz dano) ficam de fora. */
export function vsWins(mine: Record<MetricId, number>, ref: RefValue[]): Cmp[] {
  return IDS.flatMap((id) => {
    const r = ref.find((v) => v.id === id)?.value;
    if (r == null || !Number.isFinite(r)) return [];
    return [{ id, mine: mine[id], ref: r, margin: RATE.has(id) ? Math.abs(r) * MARGIN[id] : MARGIN[id], lowerBetter: LOWER[id] }];
  });
}

/** Você contra a média do elo (a variação normal vem do backend). */
export const vsRank = (metrics: Metric[]): Cmp[] =>
  metrics.map((m) => ({ id: m.id, mine: m.mine, ref: m.avg, margin: m.margin, lowerBetter: m.lowerBetter }));

/** Quantas variações normais acima (+, melhor) ou abaixo (−, pior) da referência. */
export function score(c: Cmp): number {
  const d = c.mine - c.ref;
  if (d === 0) return 0;
  const s = c.margin > 0 ? d / c.margin : Math.sign(d) * Infinity;
  return c.lowerBetter ? -s : s;
}

/** Melhor, pior ou dentro da variação normal (até uma variação normal de diferença). */
export function verdict(c: Cmp): Verdict {
  const s = score(c);
  return Math.abs(s) <= 1 ? "even" : s > 0 ? "better" : "worse";
}

export interface ReportLine extends Cmp {
  verdict: Exclude<Verdict, "even">;
  score: number;
}

/** O relatório: as diferenças que passam da variação normal, da maior para a menor (medida em
 * variações normais), no máximo `max`. Vazio: nada fora do normal. */
export function report(cmps: Cmp[], max = REPORT_MAX): ReportLine[] {
  return cmps
    .map((c) => ({ ...c, score: score(c), verdict: verdict(c) }))
    .filter((c): c is ReportLine => c.verdict !== "even")
    .sort((a, b) => Math.abs(b.score) - Math.abs(a.score) || IDS.indexOf(a.id) - IDS.indexOf(b.id))
    .slice(0, max);
}
