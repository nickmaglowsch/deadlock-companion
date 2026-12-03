// Contas da tela da partida (só estatística da própria partida, sem modelo).
import type { MatchData, MatchPlayer } from "./api";

export type Point = [number, number];
/** Uma linha do gráfico (`views/match/LineChart.svelte`). */
export interface Series { label: string; color: string; points: Point[]; dashed?: boolean; bold?: boolean }

/** "27:41" (minutos:segundos). */
export const clock = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;

/** Valor da série no segundo `t` (linear entre os instantâneos; fora deles, o da ponta). */
export function valueAt(points: Point[], t: number): number {
  if (!points.length) return 0;
  if (t <= points[0][0]) return points[0][1];
  for (let i = 1; i < points.length; i++) {
    const [t1, v1] = points[i];
    if (t <= t1) {
      const [t0, v0] = points[i - 1];
      return t1 === t0 ? v1 : v0 + ((v1 - v0) * (t - t0)) / (t1 - t0);
    }
  }
  return points[points.length - 1][1];
}

/** Os segundos de todos os instantâneos da partida, em ordem. */
export function times(players: MatchPlayer[]): number[] {
  return [...new Set(players.flatMap((p) => p.souls.map(([t]) => t)))].sort((a, b) => a - b);
}

/** Soma das almas do time ao longo da partida. */
export function teamSouls(m: MatchData, team: number): Point[] {
  const ps = m.players.filter((p) => p.team === team);
  return times(m.players).map((t) => [t, ps.reduce((s, p) => s + valueAt(p.souls, t), 0)]);
}

/** Diferença ponto a ponto (`a − b`). */
export const diff = (a: Point[], b: Point[]): Point[] => a.map(([t, v]) => [t, v - valueAt(b, t)]);

/** Fração do tempo com a série acima de zero (linear entre os pontos), o maior e o menor valor. */
export function leadStats(series: Point[]): { share: number; max: number; min: number } {
  let ahead = 0;
  let total = 0;
  for (let i = 1; i < series.length; i++) {
    const [t0, v0] = series[i - 1];
    const [t1, v1] = series[i];
    const dt = t1 - t0;
    total += dt;
    if (v0 >= 0 && v1 >= 0) ahead += v0 > 0 || v1 > 0 ? dt : 0;
    else if (v0 > 0 || v1 > 0) ahead += (dt * Math.max(v0, v1)) / Math.abs(v1 - v0);
  }
  const vals = series.map(([, v]) => v);
  return { share: total ? ahead / total : 0, max: Math.max(0, ...vals), min: Math.min(0, ...vals) };
}

export type Phase = "lane" | "mid" | "late";
/** Fase da partida: rotas até 10 min, meio até 25, fim depois. */
export const phaseOf = (t: number): Phase => (t < 600 ? "lane" : t < 1500 ? "mid" : "late");
export const PHASES: Phase[] = ["lane", "mid", "late"];

/** Você, o parceiro de rota e os oponentes de rota (null se a rota não é conhecida). */
export function laneOf(m: MatchData): { me: MatchPlayer; partners: MatchPlayer[]; enemies: MatchPlayer[] } | null {
  const me = m.me != null ? m.players[m.me] : null;
  if (!me || !me.lane) return null;
  const same = m.players.filter((p) => p !== me && p.lane === me.lane);
  const enemies = same.filter((p) => p.team !== me.team);
  if (!enemies.length) return null;
  return { me, partners: same.filter((p) => p.team === me.team), enemies };
}

/** Herói que mais matou (com quantas vezes). */
export function topKiller(deaths: { killerHero: number | null }[]): { hero: number; count: number } | null {
  const counts = new Map<number, number>();
  for (const d of deaths) if (d.killerHero != null) counts.set(d.killerHero, (counts.get(d.killerHero) ?? 0) + 1);
  let best: { hero: number; count: number } | null = null;
  for (const [hero, count] of counts) if (!best || count > best.count) best = { hero, count };
  return best;
}
