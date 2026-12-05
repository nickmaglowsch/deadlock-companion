// Dados de exemplo do perfil para `npm run dev` (números inventados). `?protegido=1` simula conta
// com opt-out; `?semelo=1`, conta sem ranqueada; `?semranqueada=1`, só 2 casuais (issue #18: filas vazias).
import { query } from "$lib/env";
import type { HeroesView, Overview, VsNext } from "./api";

const now = Math.floor(Date.now() / 1000);
const day = 86_400;
const unranked = () => query.get("semelo") === "1";
const onlyCasual = () => query.get("semranqueada") === "1";

function overview(): Overview {
  if (query.get("protegido") === "1") return { accountId: 12345, protected: true, badge: null, history: [], percentile: null };
  if (unranked()) return { accountId: 12345, protected: false, badge: null, history: [], percentile: null };
  const badges = [61, 62, 63, 62, 64, 65, 66, 71, 72, 71, 73, 74];
  return {
    accountId: 12345,
    protected: false,
    badge: 74,
    history: badges.map((badge, i) => ({ time: now - (badges.length - i) * 3 * day, badge, matchId: 9_000_000 + i })),
    percentile: { below: 71.4, top: 28.6, players: 412_000, tiers: [0, 9_000, 25_000, 48_000, 71_000, 80_000, 62_000, 47_000, 33_000, 21_000, 11_000, 4_000] },
  };
}

function heroes(queue: HeroesView["queue"]): HeroesView {
  if (query.get("protegido") === "1") return { protected: true, tier: 6, days: 14, queue, rows: [] };
  // Cada fila com uma parte das partidas (números inventados).
  const share = { all: 1, ranked: 0.4, casual: 0.5, street_brawl: 0.1 }[queue];
  // `?semranqueada=1`: uma casual com cada um de 2 heróis; nas Ranqueadas e no Street Brawl, nada.
  const ids = !onlyCasual() ? [1, 2, 3, 4, 5, 6, 7, 8] : queue === "all" || queue === "casual" ? [1, 2] : [];
  return {
    protected: false,
    queue,
    tier: unranked() ? 6 : 7,
    days: 14,
    rows: ids.map((heroId, i) => ({
      heroId,
      matches: onlyCasual() ? 1 : Math.max(1, Math.round((60 - i * 7) * share)),
      winRate: 47 + ((i * 5) % 11),
      kda: 2.1 + ((i * 3) % 7) / 5,
      soulsPerMin: 1050 + i * 21,
      lastHitsPerMin: 4.2 + (i % 4) / 3,
      lastPlayed: now - i * 2 * day,
      reference: i === 7 ? null : { matches: 9_000 + i * 700, winRate: 50 + (i % 3) - 1, kda: 2.6, soulsPerMin: 1120, lastHitsPerMin: 4.8 },
    })),
  };
}

function vsNext(queue: VsNext["queue"]): VsNext | null {
  if (query.get("protegido") === "1") return null;
  // Street Brawl não tem elo: o backend nem consulta o deadlock-api.
  if (queue === "street_brawl") return { tier: 0, sameTier: false, days: 14, queue, matches: 0, minMatches: 5, metrics: [] };
  if (unranked()) return null;
  // Cada fila com outra amostra (números inventados); nas casuais, poucas partidas para comparar.
  const { n, k } = onlyCasual()
    ? { n: queue === "ranked" ? 0 : 2, k: 1 } // `?semranqueada=1`: só as 2 casuais
    : { all: { n: 20, k: 1 }, ranked: { n: 12, k: 0.94 }, casual: { n: 4, k: 1.06 } }[queue];
  const m = (key: VsNext["metrics"][number]["key"], you: number, reference: number, margin: number, lowerIsBetter = false) => ({
    key, you: you * k, reference, delta: you * k - reference, margin, n, clear: Math.abs(you * k - reference) > margin, lowerIsBetter,
  });
  return {
    tier: 8, sameTier: false, days: 14, queue, matches: n, minMatches: 5,
    metrics: n < 5 ? [] : [
      m("kills", 0.19, 0.18, 0.03),
      m("deaths", 0.24, 0.18, 0.025, true),
      m("assists", 0.36, 0.37, 0.05),
      m("souls", 1085, 1190, 42),
      m("lastHits", 4.6, 4.9, 0.4),
    ],
  };
}

/** `get_profile*` (o resto cai no `mock()` geral). `queue`: a fila salva nas configurações do mock. */
export function mockProfile(cmd: string, queue: HeroesView["queue"]): unknown {
  if (cmd === "get_profile") return overview();
  if (cmd === "get_profile_heroes") return heroes(queue);
  if (cmd === "get_profile_vs_next") return vsNext(queue);
  return undefined;
}
