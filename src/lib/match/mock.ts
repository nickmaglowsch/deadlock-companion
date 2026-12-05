// Partida sintética para `npm run dev` (sem o backend). Números inventados; `?partida=1` abre a tela.
import { query } from "$lib/env";
import type { Compare, ItemAsset, MatchData, MatchPlayer, Wins } from "./api";

const IMG = "https://assets-bucket.deadlock-api.com/assets-api-res/images/items";

const items: ItemAsset[] = ([
  [2829638276, "Regeneração Adicional", "vitality", 1, 800, "vitality/extra_regen"],
  [3077079169, "Balas de Alta Velocidade", "weapon", 1, 800, "weapon/high_velocity_rounds"],
  [1009965641, "Munição Mata-Monstro", "weapon", 1, 800, "weapon/monster_rounds"],
  [3776945997, "Carga Adicional", "spirit", 1, 800, "spirit/extra_charge"],
  [3399065363, "Botas de Corrida", "vitality", 1, 800, "vitality/sprint_boots"],
  [3633614685, "Vida Adicional", "vitality", 1, 800, "vitality/extra_health"],
  [2566692615, "Amplificador de Cura", "vitality", 2, 1600, "vitality/healing_booster"],
  [2064029594, "Balas de Entrada", "weapon", 2, 1600, "weapon/opening_rounds"],
  [1235347618, "Colete de Batalha", "vitality", 2, 1600, "vitality/battle_vest"],
  [380806748, "Compressão de Recarga", "spirit", 2, 1600, "spirit/improved_cooldown"],
  [7409189, "Espírito Aprimorado", "spirit", 2, 1600, "spirit/improved_spirit"],
  [1102081447, "Desaceleração Mística", "spirit", 2, 1600, "spirit/mystic_slow"],
  [3261353684, "Recarga Superior", "spirit", 3, 3200, "spirit/superior_cooldown"],
  [787198704, "Recarga Rápida", "spirit", 3, 3200, "spirit/rapid_recharge"],
  [3585132399, "Resiliência", "vitality", 3, 3200, "vitality/fortitude"],
] as const).map(([id, name, slot, tier, cost, file]) => ({ id, name, slot, tier, cost, icon: `${IMG}/${file}.webp` }));

/** Pseudoaleatório estável por partida (a mesma tela a cada recarga). */
function rng(seed: number) {
  let s = seed % 2147483647 || 1;
  return () => (s = (s * 16807) % 2147483647) / 2147483647;
}

/** As linhas do histórico do mock (`src/lib/mock.ts`) são 9 000 000 + i, herói i % 8 + 1. */
function match(id: number): MatchData {
  const i = Math.max(0, id - 9_000_000);
  const r = rng(id);
  const duration = 1500 + (i % 12) * 60 + 37;
  const myHero = (i % 8) + 1;
  const others = [1, 2, 3, 4, 5, 6, 7, 8].filter((h) => h !== myHero);
  const teams = [[myHero, ...others.slice(0, 5)], [...others.slice(5), ...others.slice(0, 4)]];
  const lanes = [1, 1, 4, 4, 6, 6];
  const snaps = [180, 360, 540, 720, 900, 1200, 1500, duration].filter((t) => t <= duration);
  const winning = i % 3 === 0 ? 1 : 0;
  const players: MatchPlayer[] = teams.flatMap((heroes, team) =>
    heroes.map((heroId, k) => {
      const pace = 15 + r() * 8 + (team === winning ? 2 : 0);
      const souls: [number, number][] = [[0, 0], ...snaps.map((t): [number, number] => [t, Math.round(pace * t * (0.9 + 0.2 * (t / duration)))])];
      const netWorth = souls[souls.length - 1][1];
      return {
        slot: team * 6 + k + 1, team, heroId, lane: lanes[k],
        kills: Math.round(2 + r() * 9), deaths: Math.round(2 + r() * 7), assists: Math.round(5 + r() * 12),
        netWorth, lastHits: Math.round(netWorth / 220), denies: Math.round(r() * 14), level: Math.round(22 + r() * 10),
        damage: Math.round(netWorth * (0.6 + r() * 0.6)), healing: Math.round(r() * 9000), damageTaken: Math.round(netWorth * (0.5 + r() * 0.5)),
        mvpRank: null, souls, items: [], deathList: [],
      };
    }),
  );
  // MVPs no time que venceu.
  players.filter((p) => p.team === winning).sort((a, b) => b.netWorth - a.netWorth).slice(0, 3).forEach((p, k) => (p.mvpRank = k + 1));
  const me = players[0];
  me.deaths = 6;
  const enemies = players.filter((p) => p.team === 1);
  me.deathList = [190, 420, 560, 980, 1350, duration - 120].map((t, k) => ({
    t, killerHero: k === 3 ? null : enemies[(k * 5) % enemies.length].heroId, respawnS: Math.round(8 + t / 40),
  }));
  const order = [0, 4, 1, 3, 6, 9, 7, 12, 10, 13, 14];
  me.items = order.map((k, n) => ({ t: 20 + n * Math.round(duration / order.length) - (n ? 40 : 0), id: items[k].id, sold: k === 0 ? 1100 : null }));
  return { matchId: id, startTime: Math.floor(Date.now() / 1000) - 3600, durationS: duration, winningTeam: winning, averageBadge: [74, 72], me: 0, players };
}

function compare(id: number, tier: number | null): Compare {
  const m = match(id);
  const me = m.players[0];
  const min = m.durationS / 60;
  const all = tier === -1;
  const metric = (id: Compare["metrics"][number]["id"], mine: number, avg: number, margin: number, lowerBetter = false) => {
    const d = mine - avg;
    const verdict = Math.abs(d) <= margin ? "even" : (d > 0) !== lowerBetter ? "better" : "worse";
    return { id, mine, avg, margin, lowerBetter, verdict } as const;
  };
  const souls = (me.netWorth / min) * 0.82;
  const lh = (me.lastHits / min) * 1.02;
  const dmg = (me.damage / min) * (all ? 0.9 : 1.3);
  return {
    tier: all ? null : (tier ?? 8), suggested: 8, heroId: me.heroId, minMinutes: 25, maxMinutes: 35, days: 14,
    matches: all ? 41_220 : 3_812, smallSample: false,
    metrics: [
      metric("souls", me.netWorth / min, souls, souls * 0.12),
      metric("lastHits", me.lastHits / min, lh, lh * 0.15),
      metric("damage", me.damage / min, dmg, dmg * 0.2),
      metric("deaths", me.deaths, 4.1, Math.sqrt(4.1), true),
      metric("ka", me.kills + me.assists, 17.5, Math.sqrt(17.5)),
    ],
  };
}

/** As vitórias anteriores com o herói, levadas à duração desta partida como faz o backend
 * (`postgame::reference`). `?semvitoria=1`: nenhuma no histórico. */
function wins(id: number): Wins {
  if (query.get("semvitoria") === "1") return { last: null, recent: null };
  const m = match(id);
  const scale = (durationS: number) => m.durationS / durationS;
  const lastS = 1980;
  const recentS = 2010;
  return {
    last: {
      matchId: id - 3, startTime: m.startTime - 3 * 5400, durationS: lastS, kills: 9, deaths: 3, assists: 14,
      values: [
        { id: "souls", value: 1210 }, { id: "lastHits", value: 6.1 }, { id: "damage", value: 1480 },
        { id: "deaths", value: 3 * scale(lastS) }, { id: "ka", value: 23 * scale(lastS) },
      ],
    },
    recent: {
      count: 5, avgDurationS: recentS, fromTime: m.startTime - 20 * 5400, toTime: m.startTime - 3 * 5400,
      values: [{ id: "souls", value: 1150 }, { id: "lastHits", value: 5.8 }, { id: "deaths", value: 5.4 * scale(recentS) }, { id: "ka", value: 21 * scale(recentS) }],
    },
  };
}

/** `undefined` = não é um comando desta tela. */
export function mockMatch(cmd: string, args: Record<string, unknown>): unknown {
  if (cmd === "get_match") return match(args.matchId as number);
  if (cmd === "get_match_compare") return compare(args.matchId as number, (args.tier as number | null) ?? null);
  if (cmd === "get_match_items") return items;
  if (cmd === "get_match_last_win") return wins(args.matchId as number);
  if (cmd === "take_pending_match") return query.has("partida") ? 9_000_000 + Number(query.get("partida") || 0) : null;
  return undefined;
}
