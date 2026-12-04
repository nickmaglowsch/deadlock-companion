// Dados de exemplo do overlay para o navegador (`?overlay=1`). Números inventados.
// `?fase=matchIntro` muda a fase; `?jogo=1` faz o console aparecer como ativo nas configurações;
// `?timers=0` tira os timers manuais.
import { query } from "$lib/env";
import { timerSeconds, type BuildItem, type GameState, type OverlayBuild, type Phase, type Timer, type TimerKind } from "./api";

const IMG = "https://assets-bucket.deadlock-api.com/assets-api-res/images/items";

const item = (id: number, name: string, file: string, cost: number, slot: string, matches: number, wr: number): BuildItem =>
  ({ id, name, image: `${IMG}/${slot}/${file}.webp`, cost, slot, wins: Math.round(matches * wr), matches });

const build = (heroId: number): OverlayBuild => ({
  heroId,
  rankTier: 6,
  days: 14,
  phases: [
    { key: "early", fromS: 0, toS: 600, items: [
      item(1548066885, "Extended Magazine", "basic_magazine", 800, "weapon", 41_200, 0.512),
      item(2010028405, "Headshot Booster", "headshot_booster", 800, "weapon", 30_870, 0.498),
      item(4139877411, "Extra Stamina", "extra_stamina", 800, "vitality", 22_400, 0.521),
      item(1998374645, "Mystic Burst", "mystic_burst", 800, "spirit", 15_100, 0.487),
      item(1710079648, "Healing Rite", "healing_rite", 800, "vitality", 12_050, 0.505),
    ] },
    { key: "mid", fromS: 600, toS: 1500, items: [
      item(381961617, "Active Reload", "active_reload", 1600, "weapon", 28_700, 0.534),
      item(3977876567, "Kinetic Dash", "kinetic_dash", 1600, "weapon", 19_900, 0.509),
      item(499683006, "Bullet Lifesteal", "bullet_lifesteal", 1600, "vitality", 17_300, 0.493),
      item(3403085434, "Fleetfoot", "fleetfoot", 1600, "weapon", 9_800, 0.517),
    ] },
    { key: "late", fromS: 1500, toS: null, items: [
      item(811521119, "Tesla Bullets", "tesla_bullets", 3200, "weapon", 14_600, 0.548),
      item(3696726732, "Toxic Bullets", "toxic_bullets", 3200, "weapon", 11_200, 0.526),
      item(1292979587, "Surge of Power", "surge_of_power", 3200, "spirit", 6_400, 0.481),
    ] },
  ],
});

const phase = (query.get("fase") ?? "inProgress") as Phase;

const state = (): GameState => ({
  phase,
  // Infernus no `mock.ts` principal.
  heroId: 5,
  heroKey: "hero_inferno",
  inMatch: !["idle", "hideout", "postGame"].includes(phase),
  // 13:25 de partida quando a página abriu.
  since: Date.now() - 805_000,
  map: "street_test",
  log: query.get("jogo") === "1" ? "active" : query.has("overlay") ? "active" : "found",
});

// Timers manuais: começaram há `ago` segundos (o Mid Boss já voltou e mostra "pronto").
const opened = Date.now();
const timer = (id: number, kind: TimerKind, ago: number, kill = 0): Timer => {
  const started = opened - ago * 1000;
  return { id, kind, started, ends: started + timerSeconds(kind, kill) * 1000, kill };
};
const timers = (): Timer[] =>
  query.get("timers") === "0" ? [] : [
    timer(1, "midBoss", 425, 1),
    timer(2, "mediumCamp", 240),
    timer(3, "urn", 170),
    timer(4, "largeCamp", 75),
  ].sort((a, b) => a.ends - b.ends);

export function overlayMock(cmd: string, args: Record<string, unknown>): unknown {
  if (cmd === "get_game_state") return state();
  if (cmd === "overlay_visible") return true;
  if (cmd === "overlay_timers") return timers();
  if (cmd === "overlay_build") return build(args.heroId as number);
  return undefined;
}
