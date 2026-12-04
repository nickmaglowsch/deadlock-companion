<script lang="ts">
  // Tier list: heróis no elo e no período das configurações, com nota (S+ a D) pelo win rate ajustado
  // pela amostra, tendência do WR no período, escolha, KDA e almas (`meta.rs`, deadlock-api `hero-stats`).
  import { untrack } from "svelte";
  import { app } from "$lib/app.svelte";
  import { fixed, num, pct, winRate } from "$lib/api";
  import { lower, pts, t } from "$lib/i18n/index.svelte";
  import { GRADES, metaApi, type TierList, type Trend } from "$lib/meta/api";
  import { metaState } from "$lib/meta/state.svelte";
  import { playersPerMatch, scopeHint, scopeText } from "$lib/mode/mode";
  import ModeSwitch from "./parts/ModeSwitch.svelte";

  type Key = "grade" | "name" | "wr" | "trend" | "pick" | "matches" | "kda" | "souls";
  let sort = $state<Key>("grade");
  let desc = $state(true);
  let filter = $state("");
  let role = $state<string | null>(null);

  let list = $state.raw<TierList | null>(null);
  let error = $state<string | null>(null);
  let trends = $state.raw<Map<number, Trend>>(new Map());
  /** Só a resposta da última carga vale (o elo pode mudar no meio). */
  let token = 0;

  async function load() {
    const mine = ++token;
    error = null;
    list = null;
    trends = new Map();
    try {
      const l = await metaApi.tierList();
      if (mine !== token) return;
      list = l;
    } catch (e) {
      if (mine === token) error = String(e);
      return;
    }
    // A tendência é uma consulta à parte (por dia): sem ela, a tabela continua de pé.
    try {
      const tr = await metaApi.trends();
      if (mine === token) trends = new Map(tr.map((x) => [x.heroId, x]));
    } catch {
      /* sem tendência */
    }
  }

  // Carrega na abertura e de novo quando o elo, o período ou o modo mudam nas configurações.
  $effect(() => {
    void app.settings?.rankTier;
    void app.settings?.days;
    void app.settings?.gameMode;
    untrack(() => void load());
  });

  const total = $derived((list?.rows ?? []).reduce((s, r) => s + r.matches, 0));

  /** Funções (`hero_type` do deadlock-api) presentes, na ordem em que aparecem. */
  const roles = $derived([...new Set(app.heroes.map((h) => h.heroType).filter((x): x is string => !!x))].sort());

  const rows = $derived.by(() => {
    const f = lower(filter.trim());
    const out = (list?.rows ?? []).flatMap((s) => {
      const hero = app.heroById.get(s.heroId);
      if (!hero || (f && !lower(hero.name).includes(f)) || (role && hero.heroType !== role)) return [];
      const trend = trends.get(s.heroId);
      return [{
        hero,
        grade: s.grade,
        score: s.score,
        wr: winRate(s.wins, s.matches),
        trend: trend?.delta ?? null,
        points: trend?.points ?? [],
        matches: s.matches,
        // Cada partida tem 12 jogadores, 6 por time (8 no Street Brawl): a escolha é a fração de partidas com o herói.
        pick: total ? (100 * playersPerMatch() * s.matches) / total : 0,
        kda: (s.totalKills + s.totalAssists) / Math.max(1, s.totalDeaths),
        souls: s.totalNetWorth / Math.max(1, s.matches),
      }];
    });
    const dir = desc ? -1 : 1;
    const val = (r: (typeof out)[number]) => (sort === "grade" ? r.score : sort === "trend" ? (r.trend ?? -Infinity) : sort === "name" ? 0 : r[sort]);
    return out.sort((a, b) => (sort === "name" ? a.hero.name.localeCompare(b.hero.name) : val(a) - val(b)) * dir);
  });

  function by(k: Key) {
    if (sort === k) desc = !desc;
    else {
      sort = k;
      desc = k !== "name";
    }
  }

  /** Nome traduzido da função; desconhecida (função nova no jogo), o próprio id. */
  function roleName(r: string) {
    const key = `meta.type.${r}`;
    const s = t(key);
    return s === key ? r : s;
  }

  /** Linha do WR por dia (sparkline), normalizada na altura. */
  function spark(points: number[], w = 48, h = 16): string {
    if (points.length < 2) return "";
    const lo = Math.min(...points), hi = Math.max(...points);
    const span = Math.max(hi - lo, 0.5);
    return points.map((p, i) => `${((i / (points.length - 1)) * w).toFixed(1)},${(h - 1 - ((p - lo) / span) * (h - 2)).toFixed(1)}`).join(" ");
  }

  function openMatchups(id: number) {
    metaState.hero = id;
    app.screen = "matchups";
  }

  const tierName = $derived(app.ranks.find((r) => r.tier === app.settings?.rankTier)?.name ?? "");
</script>

<div class="head">
  <input type="search" placeholder={t("heroes.search")} bind:value={filter} />
  {#if roles.length}
    <div class="lc-seg roles" role="group">
      <button class:on={role === null} onclick={() => (role = null)}>{t("meta.allTypes")}</button>
      {#each roles as r (r)}
        <button class:on={role === r} onclick={() => (role = r)}>{roleName(r)}</button>
      {/each}
    </div>
  {/if}
  <ModeSwitch />
  <span class="muted scope">{scopeText(tierName)}</span>
  <span class="muted note" title={scopeHint()}>ⓘ</span>
</div>

{#if error}
  <p class="down">{t("common.error", { error })} <button class="link" onclick={() => load()}>{t("common.retry")}</button></p>
{:else if !list}
  <p class="muted">{t("common.loading")}</p>
{:else}
  <table class="lc-card">
    <thead>
      <tr>
        <th title={t("meta.gradeHint")}><button class="link" onclick={() => by("grade")}>{t("meta.grade")}</button></th>
        <th><button class="link" onclick={() => by("name")}>{t("heroes.hero")}</button></th>
        <th><button class="link" onclick={() => by("wr")}>{t("heroes.wr")}</button></th>
        {#if trends.size}<th title={t("meta.trendHint")}><button class="link" onclick={() => by("trend")}>{t("meta.trend")}</button></th>{/if}
        <th><button class="link" onclick={() => by("pick")}>{t("heroes.pick")}</button></th>
        <th><button class="link" onclick={() => by("matches")}>{t("heroes.matches")}</button></th>
        <th><button class="link" onclick={() => by("kda")}>{t("heroes.kda")}</button></th>
        <th><button class="link" onclick={() => by("souls")}>{t("heroes.souls")}</button></th>
      </tr>
    </thead>
    <tbody>
      {#each rows as r (r.hero.id)}
        <tr>
          <td><span class="grade g{GRADES.indexOf(r.grade)}" title={t("meta.adjusted", { wr: pct(r.score) })}>{r.grade}</span></td>
          <td>
            <button class="hero" onclick={() => openMatchups(r.hero.id)} title={t("meta.nav")}>
              {#if r.hero.icon}<img src={r.hero.icon} alt="" />{/if}{r.hero.name}
            </button>
          </td>
          <td class:up={r.wr >= 51} class:down={r.wr <= 49}>{pct(r.wr)}</td>
          {#if trends.size}
            <td class="trend" class:up={(r.trend ?? 0) >= 0.5} class:down={(r.trend ?? 0) <= -0.5}>
              {#if r.points.length > 1}<svg width="48" height="16" aria-hidden="true"><polyline points={spark(r.points)} /></svg>{/if}
              {r.trend == null ? "—" : pts(r.trend, 1)}
            </td>
          {/if}
          <td class="muted">{pct(r.pick)}</td>
          <td class="muted">{num(r.matches)}</td>
          <td>{fixed(r.kda, 2)}</td>
          <td class="muted">{num(Math.round(r.souls))}</td>
        </tr>
      {/each}
    </tbody>
  </table>
{/if}

<style>
  .head { display: flex; align-items: center; flex-wrap: wrap; gap: 8px 12px; margin-bottom: 10px; }
  .head input { width: 200px; }
  .roles { flex: 0 1 auto; }
  .note { cursor: help; }
  table { width: 100%; border-collapse: collapse; }
  th { text-align: start; padding: 8px 10px; font-size: var(--t-xs); border-bottom: 1px solid var(--line); white-space: nowrap; }
  th[title] { cursor: help; }
  th .link { padding: 0; font-weight: 600; }
  td { padding: 5px 10px; border-bottom: 1px solid color-mix(in srgb, var(--line) 50%, transparent); }
  .hero { display: flex; align-items: center; gap: 8px; font-weight: 600; padding: 0; border: none; background: none; color: inherit; text-align: start; }
  .hero:hover:not(:disabled) { color: var(--gold); }
  .hero img { width: 26px; height: 26px; border-radius: 50%; object-fit: cover; }
  .grade { display: inline-block; min-width: 2.2em; padding: 1px 4px; border-radius: var(--r-sm); text-align: center; font-weight: 700; cursor: help;
    border: 1px solid currentColor; background: color-mix(in srgb, currentColor 14%, transparent); }
  .g0 { color: var(--gold); }
  .g1 { color: var(--good); }
  .g2 { color: color-mix(in srgb, var(--good) 55%, var(--text)); }
  .g3 { color: var(--muted); }
  .g4 { color: color-mix(in srgb, var(--bad) 55%, var(--text)); }
  .g5 { color: var(--bad); }
  .trend { white-space: nowrap; font-variant-numeric: tabular-nums; }
  .trend svg { vertical-align: middle; margin-inline-end: 6px; }
  .trend polyline { fill: none; stroke: currentColor; stroke-width: 1.4; stroke-linejoin: round; opacity: 0.8; }
</style>
