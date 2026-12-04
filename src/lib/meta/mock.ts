// Dados de exemplo da meta para `npm run dev` (ids dos heróis de `src/lib/mock.ts`, 1 a 8). Números inventados.
import type { Grade, Matchups, Pair, TierList, Trend } from "./api";

const IDS = [1, 2, 3, 4, 5, 6, 7, 8];
const GRADES: Grade[] = ["S+", "S", "A", "A", "B", "C", "C", "D"];

function tierList(brawl = false): TierList {
  // WR decrescente com a posição; a nota acompanha. No Street Brawl (`?brawl=1`), outra ordem e mais partidas.
  const rows = (brawl ? [...IDS].reverse() : IDS).map((heroId, i) => {
    const matches = (30_000 + ((i * 7919) % 25_000)) * (brawl ? 4 : 1);
    const wr = 0.555 - i * 0.013;
    const wins = Math.round(matches * wr);
    return {
      heroId, wins, losses: matches - wins, matches,
      totalKills: matches * 6, totalDeaths: matches * (5 + (i % 3)), totalAssists: matches * 9, totalNetWorth: matches * (29_000 + i * 700),
      score: 100 * wr - 0.1, grade: GRADES[i],
    };
  });
  return { rows, mean: 50.1, prior: 640 };
}

function trends(): Trend[] {
  return IDS.map((heroId, i) => {
    const base = 55 - i * 1.3;
    const slope = ((i % 4) - 1.5) * 0.25;
    const points = Array.from({ length: 14 }, (_, d) => base + slope * (d - 7) + Math.sin(d + i) * 0.8);
    return { heroId, delta: slope * 7, points };
  });
}

function side(hero: number, salt: number, base: number): { base: number; pairs: Pair[] } {
  const pairs = IDS.filter((id) => id !== hero).map((heroId) => {
    const matches = 800 + ((heroId * 131 + salt * 37 + hero * 17) % 2400);
    const delta = (((heroId * 7 + hero * 3 + salt) % 11) - 5) * 0.9;
    const wr = base + delta * 1.05;
    return { heroId, wins: Math.round((matches * wr) / 100), matches, wr, delta };
  });
  return { base, pairs: pairs.sort((a, b) => b.delta - a.delta) };
}

function matchups(heroId: number, sameLane: boolean, brawl = false): Matchups {
  const base = 50 + ((heroId * 3) % 7) - 3 + (brawl ? 2.5 : 0);
  return { heroId, enemies: side(heroId, sameLane ? 1 : 0, base), allies: side(heroId, sameLane ? 5 : 3, base + 0.4) };
}

export function mockMeta(cmd: string, args: Record<string, unknown>): unknown {
  const brawl = args.gameMode === "street_brawl";
  if (cmd === "meta_tier_list") return tierList(brawl);
  if (cmd === "meta_trends") return trends();
  if (cmd === "meta_matchups") return matchups(Number(args.heroId), Boolean(args.sameLane), brawl);
  return undefined;
}
