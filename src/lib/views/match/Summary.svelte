<script lang="ts">
  // Resumo: você contra a média do seu herói no próximo elo, em partidas de duração parecida.
  // Só marca o que passa da variação normal (`postgame::metrics`); o resto fica neutro.
  import { app } from "$lib/app.svelte";
  import { fixed, num, pct } from "$lib/api";
  import { pts, t } from "$lib/i18n/index.svelte";
  import { matchApi, type Compare, type MatchData, type MatchPlayer, type Metric } from "$lib/match/api";
  import { diff, leadStats, phaseOf, teamSouls } from "$lib/match/calc";

  let { data, me }: { data: MatchData; me: MatchPlayer } = $props();

  /** "auto" = o próximo elo (sugerido), "-1" = todos, "0"–"11" = o tier. */
  let choice = $state("auto");
  let cmp = $state.raw<Compare | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);

  async function load(matchId: number, c: string) {
    loading = true;
    error = null;
    try {
      const r = await matchApi.compare(matchId, c === "auto" ? undefined : Number(c));
      if (c === choice) cmp = r;
    } catch (e) {
      if (c === choice) error = String(e);
    } finally {
      if (c === choice) loading = false;
    }
  }

  $effect(() => {
    void load(data.matchId, choice);
  });

  const rankName = (tier: number | null | undefined) => (tier == null ? t("settings.rankAll") : (app.ranks.find((r) => r.tier === tier)?.name ?? String(tier)));
  const heroName = $derived(app.heroById.get(me.heroId)?.name ?? `#${me.heroId}`);

  const RATE = new Set(["souls", "lastHits", "damage"]);
  const value = (m: Metric, x: number) => (m.id === "lastHits" ? fixed(x, 1) : RATE.has(m.id) ? num(Math.round(x)) : fixed(x, 1));
  const mine = (m: Metric) => (RATE.has(m.id) ? value(m, m.mine) : num(m.mine));
  /** Diferença: em % para o que é por minuto, em unidades para as contagens. */
  function delta(m: Metric): string {
    const d = m.mine - m.avg;
    if (!RATE.has(m.id)) return pts(d, 1);
    const rel = m.avg ? (100 * d) / m.avg : 0;
    return `${rel >= 0 ? "+" : "−"}${pct(Math.abs(rel))}`;
  }
  const line = (m: Metric) => t("match.line", { metric: t(`match.metric.${m.id}`), mine: mine(m), avg: value(m, m.avg), diff: delta(m) });

  const good = $derived((cmp?.metrics ?? []).filter((m) => m.verdict === "better"));
  const bad = $derived((cmp?.metrics ?? []).filter((m) => m.verdict === "worse"));

  // Da própria partida: quanto tempo o seu time ficou na frente em almas e as mortes nas rotas.
  const lead = $derived.by(() => {
    const mine = teamSouls(data, me.team);
    const other = teamSouls(data, 1 - me.team);
    return leadStats(diff(mine, other));
  });
  const earlyDeaths = $derived(me.deathList.filter((d) => phaseOf(d.t) === "lane").length);
</script>

<section class="lc-card">
  <div class="bar">
    <label>
      <span class="lc-label">{t("match.compareWith")}</span>
      <select bind:value={choice}>
        <option value="auto">{t("match.nextRank", { rank: rankName(cmp?.suggested) })}</option>
        {#each app.ranks as r (r.tier)}<option value={String(r.tier)}>{r.name}</option>{/each}
        <option value="-1">{t("settings.rankAll")}</option>
      </select>
    </label>
    {#if cmp}
      <span class="muted scope">
        {t("match.scope", { hero: heroName, rank: rankName(cmp.tier), min: cmp.minMinutes, max: cmp.maxMinutes, days: cmp.days })}
        · {t("match.sample", { count: cmp.matches })}
      </span>
      <span class="muted note" title={t("heroes.badgeHint")}>ⓘ</span>
    {/if}
  </div>

  {#if error}
    <p class="down">{t("common.error", { error })} <button class="link" onclick={() => load(data.matchId, choice)}>{t("common.retry")}</button></p>
  {:else if loading && !cmp}
    <p class="muted">{t("common.loading")}</p>
  {:else if !cmp || !cmp.matches}
    <p class="muted">{t("match.noCompare")}</p>
  {:else}
    <table class:dim={loading}>
      <thead>
        <tr><th></th><th>{t("match.you")}</th><th>{t("match.average")}</th><th>{t("match.difference")}</th></tr>
      </thead>
      <tbody>
        {#each cmp.metrics as m (m.id)}
          <tr>
            <td>{t(`match.metric.${m.id}`)}</td>
            <td><b>{mine(m)}</b></td>
            <td class="muted">{value(m, m.avg)}</td>
            <td class:up={m.verdict === "better"} class:down={m.verdict === "worse"} class:muted={m.verdict === "even"}>{delta(m)}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    {#if cmp.smallSample}<p class="muted small">{t("match.smallSample")}</p>{/if}
    <p class="muted small">{t("match.varianceHint")}</p>
  {/if}
</section>

<div class="cols">
  <section class="lc-card">
    <div class="lc-label up">{t("match.wentWell")}</div>
    {#if good.length}
      <ul>{#each good as m (m.id)}<li>{line(m)}</li>{/each}</ul>
    {:else}
      <p class="muted">{t("match.nothingNotable")}</p>
    {/if}
  </section>
  <section class="lc-card">
    <div class="lc-label down">{t("match.toImprove")}</div>
    {#if bad.length || earlyDeaths >= 3}
      <ul>
        {#each bad as m (m.id)}<li>{line(m)}</li>{/each}
        {#if earlyDeaths >= 3}<li>{t("match.earlyDeaths", { count: earlyDeaths })}</li>{/if}
      </ul>
    {:else}
      <p class="muted">{t("match.nothingNotable")}</p>
    {/if}
  </section>
</div>

<section class="lc-card">
  <div class="lc-label">{t("match.inMatch")}</div>
  <p>{t("match.leadShare", { pct: pct(100 * lead.share), max: num(Math.round(lead.max)), min: num(Math.abs(Math.round(lead.min))) })}</p>
</section>

<style>
  section { padding: 12px 14px; margin-bottom: 12px; }
  .bar { display: flex; align-items: center; flex-wrap: wrap; gap: 10px; margin-bottom: 10px; }
  .bar label { display: inline-flex; align-items: center; gap: 8px; }
  .scope { font-size: var(--t-sm); }
  .note { cursor: help; }
  table { width: 100%; border-collapse: collapse; transition: opacity var(--speed); }
  table.dim { opacity: 0.5; }
  th { font-size: var(--t-2xs); font-weight: 600; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); text-align: end; padding: 4px 8px; }
  td { padding: 5px 8px; text-align: end; border-top: 1px solid var(--line); }
  th:first-child, td:first-child { text-align: start; }
  .small { font-size: var(--t-xs); margin: 8px 0 0; }
  .cols { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .cols section { margin-bottom: 12px; }
  ul { margin: 8px 0 0; padding-inline-start: 18px; display: grid; gap: 4px; }
  p { margin: 6px 0 0; }
</style>
