// Dados de exemplo da tela de builds para `npm run dev` (sem o backend). Itens e habilidades de verdade
// (ids, nomes e imagens do deadlock-api), números inventados.
import { pct, pts, t } from "$lib/i18n/index.svelte";
import { MAX_SECTION, SECTIONS } from "./api";
import type { BuildSource, CommunityBuild, Compare, HeroBuilds, ItemRow, Metric, MyBuild, MyBuildsView, Phase, PhaseKey, SectionKey, ShopItem, Slot, Suggested } from "./api";

const IMG = "https://assets-bucket.deadlock-api.com/assets-api-res/images/";
const SLOT: Record<string, Slot> = { w: "weapon", v: "vitality", s: "spirit" };

// [id, nome, imagem, custo, tipo, tier, ativo]
const RAW: [number, string, string, number, string, number, number][] = [
  [1548066885, "Extended Magazine", "items/weapon/basic_magazine.webp", 800, "w", 1, 0], [1009965641, "Monster Rounds", "items/weapon/monster_rounds.webp", 800, "w", 1, 0],
  [3077079169, "High-Velocity Rounds", "items/weapon/high_velocity_rounds.webp", 800, "w", 1, 0], [2064029594, "Opening Rounds", "items/weapon/opening_rounds.webp", 1600, "w", 2, 0],
  [3331811235, "Long Range", "items/weapon/long_range.webp", 1600, "w", 2, 0], [393974127, "Slowing Bullets", "items/weapon/slowing_bullets.webp", 1600, "w", 2, 0],
  [709540378, "Cultist Sacrifice", "items/weapon/cultist_sacrifice.webp", 3200, "w", 3, 1], [811521119, "Tesla Bullets", "items/weapon/tesla_bullets.webp", 3200, "w", 3, 0],
  [2678489038, "Hollow Point", "items/weapon/hollow_point.webp", 3200, "w", 3, 0], [710436191, "Capacitor", "items/weapon/capacitor.webp", 6400, "w", 4, 1],
  [1113837674, "Silencer", "items/weapon/silencer.webp", 6400, "w", 4, 0], [339443430, "Frenzy", "items/weapon/frenzy.webp", 6400, "w", 4, 0],
  [1437614329, "Melee Lifesteal", "items/vitality/melee_lifesteal.webp", 800, "v", 1, 0], [4204808176, "Rebuttal", "items/vitality/rebuttal.webp", 800, "v", 1, 0],
  [3633614685, "Extra Health", "items/vitality/extra_health.webp", 800, "v", 1, 0], [499683006, "Bullet Lifesteal", "items/vitality/bullet_lifesteal.webp", 1600, "v", 2, 0],
  [1047818222, "Debuff Reducer", "items/vitality/debuff_reducer.webp", 1600, "v", 2, 0], [2566692615, "Healing Booster", "items/vitality/healing_booster.webp", 1600, "v", 2, 0],
  [1414025773, "Counterspell", "items/vitality/counterspell.webp", 3200, "v", 3, 0], [3731635960, "Dispel Magic", "items/vitality/debuff_remover.webp", 3200, "v", 3, 1],
  [2163598980, "Spirit Resilience", "items/vitality/spirit_resilience.webp", 3200, "v", 3, 0], [2037039379, "Inhibitor", "items/vitality/inhibitor.webp", 6400, "v", 4, 0],
  [1282141666, "Siphon Bullets", "items/vitality/siphon_bullets.webp", 6400, "v", 4, 0], [865846625, "Leech", "items/vitality/leech.webp", 6400, "v", 4, 0],
  [968099481, "Extra Spirit", "items/spirit/extra_spirit.webp", 800, "s", 1, 0], [1439347412, "Mystic Regeneration", "items/spirit/mystic_regen.webp", 800, "s", 1, 0],
  [754480263, "Mystic Expansion", "items/spirit/mystic_reach.webp", 800, "s", 1, 0], [7409189, "Improved Spirit", "items/spirit/improved_spirit.webp", 1600, "s", 2, 0],
  [2971868509, "Bullet Resist Shredder", "items/spirit/bullet_resist_shredder.webp", 1600, "s", 2, 0], [2081037738, "Mystic Vulnerability", "items/spirit/mystic_vulnerability.webp", 1600, "s", 2, 0],
  [619484391, "Silence Wave", "items/spirit/silence_glyph.webp", 3200, "s", 3, 1], [1193964439, "Greater Expansion", "items/spirit/greater_expansion.webp", 3200, "s", 3, 0],
  [2121044373, "Tankbuster", "items/spirit/tankbuster.webp", 3200, "s", 3, 0], [3577481646, "Mystic Reverb", "items/spirit/mystic_reverb.webp", 6400, "s", 4, 0],
  [3005970438, "Escalating Exposure", "items/spirit/escalating_exposure.webp", 6400, "s", 4, 0], [915014646, "Transcendent Cooldown", "items/spirit/transcendent_cooldown.webp", 6400, "s", 4, 0],
];

const items: ShopItem[] = RAW.map(([id, name, image, cost, slot, tier, active]) => ({ id, name, image: IMG + image, cost, slot: SLOT[slot], tier, active: !!active }));

// Habilidades dos heróis do mock (`$lib/mock.ts`, ids 1–8), na ordem dos espaços 1–4.
const ABILITIES: [number, string, string][][] = [
  [[4072270083, "Siphon Life", "abilities/bull_drain.webp"], [2824119765, "Shoulder Charge", "abilities/bull_charge.webp"], [715762406, "Infernal Resilience", "abilities/bull_beef.webp"], [509856396, "Seismic Impact", "abilities/bull_jump.webp"]],
  [[3089858203, "Exploding Uppercut", "abilities/bebop/bebop_uppercut.webp"], [2521902222, "Sticky Bomb", "abilities/bebop/bebop_sticky_bomb.webp"], [1928108461, "Grapple Arm", "abilities/bebop/bebop_hook.webp"], [3832675871, "Hyper Beam", "abilities/bebop/bebop_hyper_beam.webp"]],
  [[3760705623, "Kinetic Pulse", "abilities/sumo/sumo_stomp.webp"], [2031714424, "Quantum Entanglement", "abilities/sumo/sumo_quantum.webp"], [492030745, "Rejuvenating Aurora", "abilities/sumo/sumo_pork_bun.webp"], [249410288, "Singularity", "abilities/sumo/sumo_vacuum.webp"]],
  [[2948410412, "Sleep Dagger", "abilities/haze/haze_sleep_dagger.webp"], [2414191464, "Smoke Bomb", "abilities/haze/haze_smoke_bomb.webp"], [1080948381, "Fixation", "abilities/haze/haze_fixation.webp"], [731943444, "Bullet Dance", "abilities/haze/haze_bullet_flurry.webp"]],
  [[491391007, "Napalm", "abilities/inferno_molotov.webp"], [3516947824, "Flame Dash", "abilities/inferno_dash.webp"], [1593133799, "Afterburn", "abilities/inferno_deflect.webp"], [1142270357, "Concussive Combustion", "abilities/inferno_bomb.webp"]],
  [[715325746, "Essence Bomb", "abilities/spectre/blood_bomb.webp"], [218284420, "Life Drain", "abilities/spectre/life_drain.webp"], [3230530872, "Malice", "abilities/spectre/geist_dagger.webp"], [1307289689, "Soul Exchange", "abilities/spectre/blood_exchange.webp"]],
  [[3133377790, "Mini Turret", "abilities/engineer_turret.webp"], [2142734020, "Medicinal Specter", "abilities/engineer_resupply.webp"], [1725685134, "Spectral Wall", "abilities/engineer_fissure_2.webp"], [3503044146, "Heavy Barrage", "abilities/engineer_rockets.webp"]],
  [[1065103387, "Lightning Ball", "abilities/giga_ball.webp"], [1074714947, "Static Charge", "abilities/giga_static.webp"], [539192269, "Power Surge", "abilities/giga_chain.webp"], [2061574352, "Storm Cloud", "abilities/giga_storm.webp"]],
];

/** Código de verdade (gerado pelo `--build-code`), só para o botão ter o que copiar. */
const CODE = "KLUv/SC96QUACAEQASoQQ29tcGFuaW9uIChtb2NrKTIAOABAAFKeAQoyChAIxcCW4gUSBldSIDU0JSAACgYImY3QzQMSD0Vhcmx5IMK3IFdSIDU0JRoAJQCAL0MKJwoPCKWcxAMSBldSIDU2JSAAEg1NaWQgwrcgV1IgNTUlGgAlAIC7QhI/ChMI55XV9wUQAhj///////////8BChMI55XV9wUQARj///////////8BChMI8LqBjQ0QAhj///////////8B";

/** Número fixo por herói e item (o mock não muda a cada recarga). */
function noise(...xs: number[]) {
  let h = 2166136261;
  for (const x of xs) h = Math.imul(h ^ (x >>> 0), 16777619) >>> 0;
  return (h % 1000) / 1000;
}

const PHASES: [PhaseKey, number, number | null, number][] = [["early", 0, 10, 1], ["mid", 10, 20, 2], ["late", 20, null, 3]];
/** Street Brawl (`?brawl=1`): partidas curtas, fases de 0–5, 5–10 e 10+ min, sem WPA. */
const BRAWL_PHASES: typeof PHASES = [["early", 0, 5, 1], ["mid", 5, 10, 2], ["late", 10, null, 3]];

function phases(heroId: number, matches: number, brawl = false): Phase[] {
  return (brawl ? BRAWL_PHASES : PHASES).map(([key, fromMin, toMin, tierHint], p) => {
    const rows: ItemRow[] = items
      .filter((i) => Math.abs(i.tier - tierHint) <= 1 && noise(heroId, i.id, p) > 0.25)
      .map((i) => {
        const pick = 2 + 70 * noise(i.id, heroId, p, 1) ** 2;
        const n = Math.round((matches * pick) / 100);
        const wr = 44 + 14 * noise(i.id, p, heroId, 2);
        const wpa = -2 + 5 * noise(i.id, p, heroId, 3);
        const half = 0.6 + 2 * noise(i.id, p, 4);
        return {
          id: i.id, wins: Math.round((n * wr) / 100), matches: n, wr, pick, avgBuyS: fromMin * 60 + 400 * noise(i.id, p, 5),
          wpa: brawl ? null : { value: wpa, low: wpa - half, high: wpa + half, purchases: n },
        };
      })
      .sort((a, b) => b.matches - a.matches);
    return { key, fromMin, toMin, items: rows };
  });
}

/** A mesma regra do backend, simplificada: 4 por fase entre os com escolha ≥ 10%, sem repetir. */
function suggest(ph: Phase[], metric: Metric, abilities: number[]): Suggested {
  const score = (r: ItemRow) => (metric === "wr" ? r.wr : (r.wpa?.value ?? -99));
  const used = new Set<number>();
  const categories = ph.map((p) => {
    const chosen = p.items.filter((r) => r.pick >= 10 && !used.has(r.id)).sort((a, b) => score(b) - score(a)).slice(0, 4);
    chosen.forEach((r) => used.add(r.id));
    chosen.sort((a, b) => a.avgBuyS - b.avgBuyS);
    const w = chosen.reduce((s, r) => s + r.wins, 0), m = chosen.reduce((s, r) => s + r.matches, 0) || 1;
    const avgWpa = chosen.reduce((s, r) => s + (r.wpa?.value ?? 0), 0) / (chosen.length || 1);
    const stat = metric === "wr" ? `WR ${pct((100 * w) / m)}` : `WPA ${pts(avgWpa, 1)}`;
    return {
      key: p.key, name: `${t(`builds.${p.key}`)} · ${stat}`, optional: false,
      items: chosen.map((r) => ({ id: r.id, annotation: metric === "wr" ? `WR ${pct(r.wr)} · ${pct(r.pick)}` : `WPA ${pts(r.wpa!.value, 1)} · ${pct(r.pick)}` })),
    };
  });
  return { metric, name: `Companion (${metric.toUpperCase()})`, categories, abilities, code: CODE };
}

const NAMES = ["Spirit burst, easy mode", "Gun + sustain (patch notes inside)", "Сборка через спирит", "新手推荐出装", "Lane bully → late carry"];

function heroBuilds(heroId: number, brawl = false): HeroBuilds {
  const matches = 20_000 + Math.round(60_000 * noise(heroId, 9));
  const ph = phases(heroId, matches, brawl);
  const abilities = (ABILITIES[(heroId - 1) % ABILITIES.length] ?? ABILITIES[0]).map(([id, name, image]) => ({ id, name, image: IMG + image }));
  const [a, b, c, d] = abilities.map((x) => x.id);
  const common = [a, a, b, b, c, a, d, a, c, b, c, c, b, d, d, d];
  const best = [b, b, a, a, c, b, d, b, a, a, c, c, d, d, d, c];
  const now = Math.floor(Date.now() / 1000);
  const community: CommunityBuild[] = NAMES.map((name, i) => ({
    id: 500_000 + heroId * 10 + i, version: 1 + i, name, weeklyFavorites: 3000 - i * 410, favorites: 40_000 - i * 5000,
    updated: now - i * 86_400 * 9, items: items.filter((it) => noise(heroId, it.id, i, 7) > 0.6).slice(0, 10).map((it) => it.id), code: i === 3 ? null : CODE,
  }));
  return {
    heroId, matches, tier: 6, days: 14, phases: ph, wpa: !brawl, abilities, mode: brawl ? "street_brawl" : "normal",
    abilityOrders: { common: { abilities: common, wins: 2100, matches: 4000 }, best: { abilities: best, wins: 690, matches: 1200 } },
    suggested: brawl ? [suggest(ph, "wr", common)] : [suggest(ph, "wr", common), suggest(ph, "wpa", common)], community, communityOk: true,
  };
}

// ---------- Minhas builds (`my_builds_*`): na memória da página, com a mesma conta do `my_builds.rs`.

const mine = new Map<number, MyBuild[]>();

/** Linha do item na fase da estatística: a da parte ou, no situacional, a fase em que ele é mais comprado. */
function statRow(ph: Phase[], key: SectionKey, id: number): [PhaseKey, ItemRow] | null {
  const own = ph.find((p) => p.key === key);
  if (own) {
    const r = own.items.find((x) => x.id === id);
    return r ? [own.key, r] : null;
  }
  let best: [PhaseKey, ItemRow] | null = null;
  for (const p of ph) {
    const r = p.items.find((x) => x.id === id);
    if (r && (!best || r.matches > best[1].matches)) best = [p.key, r];
  }
  return best;
}

function pooled(rows: ItemRow[]): number | null {
  const m = rows.reduce((s, r) => s + r.matches, 0);
  return m ? (100 * rows.reduce((s, r) => s + r.wins, 0)) / m : null;
}

function defaultRows(data: HeroBuilds, keys: SectionKey[]): ItemRow[] {
  const s = data.suggested.find((x) => x.metric === "wr");
  return (s?.categories ?? []).filter((c) => keys.includes(c.key)).flatMap((c) => c.items.map((i) => statRow(data.phases, c.key, i.id)?.[1]).filter((r): r is ItemRow => !!r));
}

function bases(data: HeroBuilds): Record<PhaseKey, number | null> {
  const base = (k: PhaseKey) => pooled(defaultRows(data, [k])) ?? pooled(data.phases.find((p) => p.key === k)?.items ?? []);
  return { early: base("early"), mid: base("mid"), late: base("late") };
}

function compare(b: MyBuild, data: HeroBuilds): Compare {
  const bs = bases(data);
  const inDefault = new Set(data.suggested.find((x) => x.metric === "wr")?.categories.flatMap((c) => c.items.map((i) => i.id)) ?? []);
  const diff = (a: number | null, z: number | null) => (a != null && z != null ? a - z : null);
  const core: ItemRow[] = [];
  const sections = SECTIONS.map((key) => {
    const rows: ItemRow[] = [];
    const list = b.sections[key].map((id) => {
      const hit = statRow(data.phases, key, id);
      if (hit) rows.push(hit[1]);
      return {
        id, phase: hit?.[0] ?? null, wr: hit?.[1].wr ?? null, pick: hit?.[1].pick ?? null, matches: hit?.[1].matches ?? 0,
        delta: hit ? diff(hit[1].wr, bs[hit[0]]) : null, inDefault: inDefault.has(id),
      };
    });
    const wr = pooled(rows);
    const base = key === "situational" ? pooled(defaultRows(data, ["situational"])) : bs[key];
    if (key !== "situational") core.push(...rows);
    return { key, items: list, wr, base, delta: diff(wr, base) };
  });
  const wr = pooled(core), base = pooled(defaultRows(data, ["early", "mid", "late"]));
  return { sections, wr, base, delta: diff(wr, base) };
}

/** Uma variação de exemplo por herói: a sugerida por WR com um item do meio trocado. */
function seed(heroId: number, data: HeroBuilds): MyBuild[] {
  const s = data.suggested[0];
  const sections: Record<SectionKey, number[]> = { early: [], mid: [], late: [], situational: [] };
  for (const c of s.categories) sections[c.key] = c.items.map((i) => i.id);
  const used = new Set(Object.values(sections).flat());
  const swap = data.phases[1].items.find((r) => !used.has(r.id));
  if (swap && sections.mid.length) sections.mid[sections.mid.length - 1] = swap.id;
  const extra = data.phases[2].items.filter((r) => !used.has(r.id) && r.id !== swap?.id).slice(0, 2).map((r) => r.id);
  sections.situational = extra;
  return [{ id: 1, name: "Mais vida no meio", sections, abilities: s.abilities, origin: "suggested:wr", savedAt: Math.floor(Date.now() / 1000) - 86_400 }];
}

function clean(b: MyBuild): MyBuild {
  const seen = new Set<number>();
  const sections = { early: [], mid: [], late: [], situational: [] } as Record<SectionKey, number[]>;
  for (const k of SECTIONS) sections[k] = b.sections[k].filter((id) => !seen.has(id) && !!seen.add(id)).slice(0, MAX_SECTION);
  return { ...b, name: b.name.trim().replace(/\s+/g, " ").slice(0, 40), sections, savedAt: Math.floor(Date.now() / 1000) };
}

function upsert(list: MyBuild[], b: MyBuild): number {
  const i = list.findIndex((x) => b.id && x.id === b.id);
  if (i >= 0) {
    list[i] = { ...b, name: b.name || list[i].name };
    return b.id;
  }
  if (list.length >= 20) throw "my_builds_full";
  const id = Math.max(0, ...list.map((x) => x.id)) + 1;
  list.push({ ...b, id, name: b.name || `Build ${id}` });
  return id;
}

function fromSource(data: HeroBuilds, source: BuildSource): MyBuild {
  const sections: Record<SectionKey, number[]> = { early: [], mid: [], late: [], situational: [] };
  if (source.kind === "suggested") {
    const s = data.suggested.find((x) => x.metric === source.metric) ?? data.suggested[0];
    for (const c of s.categories) sections[c.key].push(...c.items.map((i) => i.id));
    return { id: 0, name: "", sections, abilities: s.abilities, origin: `suggested:${s.metric}`, savedAt: 0 };
  }
  const c = data.community.find((x) => x.id === source.id);
  for (const id of c?.items ?? []) sections[statRow(data.phases, "situational", id)?.[0] ?? "early"].push(id);
  return { id: 0, name: c?.name ?? "", sections, abilities: data.abilityOrders.common?.abilities ?? [], origin: `community:${source.id}`, savedAt: 0 };
}

function myBuilds(cmd: string, args: Record<string, unknown>): MyBuildsView {
  const heroId = Number(args.heroId);
  const data = heroBuilds(heroId);
  if (!mine.has(heroId)) mine.set(heroId, seed(heroId, data));
  const list = mine.get(heroId)!;
  let saved: number | null = null;
  if (cmd === "my_builds_save") saved = upsert(list, clean(args.build as MyBuild));
  else if (cmd === "my_builds_import") {
    const b = fromSource(data, args.source as BuildSource);
    saved = upsert(list, clean({ ...b, name: String(args.name ?? "").trim() || b.name }));
  } else if (cmd === "my_builds_delete") mine.set(heroId, list.filter((b) => b.id !== Number(args.id)));
  const builds = mine.get(heroId)!.map((b) => ({ ...b, compare: compare(b, data), code: CODE }));
  return { heroId, builds, bases: bases(data), saved, max: 20 };
}

/** Comandos da tela de builds (`get_shop_items`, `get_hero_builds`, `my_builds_*`). */
export function mockBuilds(cmd: string, args: Record<string, unknown>): unknown {
  if (cmd === "get_shop_items") return items;
  if (cmd === "get_top_builds") {
    const heroId = Number(args.heroId);
    const list = heroBuilds(heroId, false).community.slice(0, 5);
    if (args.source === "leaders") {
      // Jogadores do topo: poucas partidas; a última só publicada pelo 2º do leaderboard (sem partidas).
      const builds = list.map((b, i) => {
        const matches = i === 4 ? 0 : 60 - i * 14;
        return { ...b, matches, wins: Math.round(matches * (0.58 - i * 0.03)), players: i === 4 ? 0 : 7 - i * 2, authorRank: i === 1 ? 4 : i === 4 ? 2 : null };
      });
      return { heroId, source: "leaders", tier: 0, days: 30, region: args.region ?? "europe", leaders: 21, builds };
    }
    return { heroId, source: "stats", tier: 10, days: 30, region: null, leaders: 0, builds: list.map((b, i) => ({ ...b, matches: 420 - i * 70, wins: Math.round((420 - i * 70) * (0.55 - i * 0.02)), players: 40 - i * 6, authorRank: null })) };
  }
  if (cmd.startsWith("my_builds_")) return myBuilds(cmd, args);
  return heroBuilds(Number(args.heroId), args.gameMode === "street_brawl");
}
