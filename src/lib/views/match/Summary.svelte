<script lang="ts">
  // Resumo (relatório da partida): você nesta partida contra a sua última vitória com o mesmo herói e
  // contra a média do herói no próximo elo, em partidas de duração parecida. Só marca o que passa da
  // variação normal (`postgame::metrics`); o resto fica neutro.
  import { app } from "$lib/app.svelte";
  import { fixed, num, pct } from "$lib/api";
  import { i18n, pts, t } from "$lib/i18n/index.svelte";
  import { matchApi, type Compare, type LastWin, type MatchData, type MatchPlayer, type Metric, type MetricId } from "$lib/match/api";
  import { clock, diff, leadStats, phaseOf, teamSouls } from "$lib/match/calc";
  import { matchView } from "$lib/match/state.svelte";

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

  // A sua última vitória com o herói (pelo histórico; a partida dela fica no cache como as outras).
  let win = $state.raw<LastWin | null>(null);
  let winLoading = $state(false);
  $effect(() => {
    const id = data.matchId;
    win = null;
    winLoading = true;
    matchApi.lastWin(id).then(
      (w) => { if (data.matchId === id) win = w; },
      () => {},
    ).finally(() => { if (data.matchId === id) winLoading = false; });
  });

  /** Mesma ordem e mesmas medidas do backend (`postgame::metrics`). */
  const IDS: MetricId[] = ["souls", "lastHits", "damage", "deaths", "ka"];
  /** Variação normal (igual à do backend): por minuto em fração, contagens em unidades. */
  const MARGIN: Record<MetricId, number> = { souls: 0.12, lastHits: 0.15, damage: 0.2, deaths: 1, ka: 1.5 };
  const LOWER: Record<MetricId, boolean> = { souls: false, lastHits: false, damage: false, deaths: true, ka: false };
  const minutes = $derived(Math.max(60, data.durationS) / 60);
  const mineOf = (id: MetricId): number =>
    id === "souls" ? me.netWorth / minutes : id === "lastHits" ? me.lastHits / minutes : id === "damage" ? me.damage / minutes : id === "deaths" ? me.deaths : me.kills + me.assists;
  const winOf = (id: MetricId) => win?.values.find((v) => v.id === id)?.value ?? null;
  function vsWin(id: MetricId): "better" | "worse" | "even" {
    const w = winOf(id);
    if (w == null) return "even";
    const d = mineOf(id) - w;
    const margin = RATE.has(id) ? Math.abs(w) * MARGIN[id] : MARGIN[id];
    if (Math.abs(d) <= margin) return "even";
    return d > 0 !== LOWER[id] ? "better" : "worse";
  }
  const date = (unix: number) => new Date(unix * 1000).toLocaleDateString(i18n.tag, { dateStyle: "short" });

  const rankName = (tier: number | null | undefined) => (tier == null ? t("settings.rankAll") : (app.ranks.find((r) => r.tier === tier)?.name ?? String(tier)));
  const heroName = $derived(app.heroById.get(me.heroId)?.name ?? `#${me.heroId}`);

  const RATE = new Set<MetricId>(["souls", "lastHits", "damage"]);
  const fmt = (id: MetricId, x: number) => (id === "lastHits" ? fixed(x, 1) : RATE.has(id) ? num(Math.round(x)) : fixed(x, 1));
  const value = (m: Metric, x: number) => fmt(m.id, x);
  const mineText = (id: MetricId) => (RATE.has(id) ? fmt(id, mineOf(id)) : num(mineOf(id)));
  const mine = (m: Metric) => mineText(m.id);
  /** Diferença: em % para o que é por minuto, em unidades para as contagens. */
  function change(id: MetricId, a: number, b: number): string {
    const d = a - b;
    if (!RATE.has(id)) return pts(d, 1);
    const rel = b ? (100 * d) / b : 0;
    return `${rel >= 0 ? "+" : "−"}${pct(Math.abs(rel))}`;
  }
  const delta = (m: Metric) => change(m.id, m.mine, m.avg);
  const winText = (id: MetricId) => {
    const w = winOf(id);
    return w == null ? "—" : RATE.has(id) ? fmt(id, w) : num(w);
  };
  const line = (m: Metric) => t("match.line", { metric: t(`match.metric.${m.id}`), mine: mine(m), avg: value(m, m.avg), diff: delta(m) });
  const lineWin = (id: MetricId) =>
    t("match.lineWin", { metric: t(`match.metric.${id}`), mine: mineText(id), win: winText(id), diff: change(id, mineOf(id), winOf(id) ?? 0) });

  const good = $derived((cmp?.metrics ?? []).filter((m) => m.verdict === "better"));
  const bad = $derived((cmp?.metrics ?? []).filter((m) => m.verdict === "worse"));
  const goodWin = $derived(win ? IDS.filter((id) => vsWin(id) === "better") : []);
  const badWin = $derived(win ? IDS.filter((id) => vsWin(id) === "worse") : []);
  const hasCmp = $derived(!!cmp && cmp.matches > 0);
  const byId = $derived(new Map((cmp?.metrics ?? []).map((m) => [m.id, m])));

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
  {:else if loading && !cmp && !win}
    <p class="muted">{t("common.loading")}</p>
  {:else if !hasCmp && !win}
    <p class="muted">{t("match.noCompare")}</p>
  {/if}
  {#if hasCmp || win}
    <table class:dim={loading}>
      <thead>
        <tr>
          <th></th>
          <th>{t("match.you")}</th>
          {#if win}
            <th class="group" title={t("match.lastWinHint")}>{t("match.lastWin")}</th><th>{t("match.difference")}</th>
          {/if}
          {#if hasCmp}<th class="group">{t("match.average")}</th><th>{t("match.difference")}</th>{/if}
        </tr>
      </thead>
      <tbody>
        {#each IDS as id (id)}
          {@const m = byId.get(id)}
          {@const v = vsWin(id)}
          <tr>
            <td>{t(`match.metric.${id}`)}</td>
            <td><b>{mineText(id)}</b></td>
            {#if win}
              <td class="muted group">{winText(id)}</td>
              <td class:up={v === "better"} class:down={v === "worse"} class:muted={v === "even"}>{winOf(id) == null ? "—" : change(id, mineOf(id), winOf(id)!)}</td>
            {/if}
            {#if hasCmp}
              {#if m}
                <td class="muted group">{value(m, m.avg)}</td>
                <td class:up={m.verdict === "better"} class:down={m.verdict === "worse"} class:muted={m.verdict === "even"}>{delta(m)}</td>
              {:else}<td class="group">—</td><td>—</td>{/if}
            {/if}
          </tr>
        {/each}
      </tbody>
    </table>
    {#if win}
      <p class="muted small">
        {t("match.lastWinScope", { date: date(win.startTime), duration: clock(win.durationS), kda: `${win.kills}/${win.deaths}/${win.assists}` })}
        <button class="link" onclick={() => matchView.open(win!.matchId)}>{t("match.openLastWin")}</button>
      </p>
    {:else if !winLoading}
      <p class="muted small">{t("match.noLastWin")}</p>
    {/if}
    {#if hasCmp && cmp?.smallSample}<p class="muted small">{t("match.smallSample")}</p>{/if}
    <p class="muted small">{t("match.varianceHint")}</p>
  {/if}
</section>

<div class="cols">
  <section class="lc-card">
    <div class="lc-label up">{t("match.wentWell")}</div>
    {#if good.length || goodWin.length}
      <ul>
        {#each good as m (m.id)}<li>{line(m)}</li>{/each}
        {#each goodWin as id (id)}<li>{lineWin(id)}</li>{/each}
      </ul>
    {:else}
      <p class="muted">{t("match.nothingNotable")}</p>
    {/if}
  </section>
  <section class="lc-card">
    <div class="lc-label down">{t("match.toImprove")}</div>
    {#if bad.length || badWin.length || earlyDeaths >= 3}
      <ul>
        {#each bad as m (m.id)}<li>{line(m)}</li>{/each}
        {#each badWin as id (id)}<li>{lineWin(id)}</li>{/each}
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
  th.group, td.group { border-inline-start: 1px solid var(--line); }
  .small { font-size: var(--t-xs); margin: 8px 0 0; }
  .cols { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .cols section { margin-bottom: 12px; }
  ul { margin: 8px 0 0; padding-inline-start: 18px; display: grid; gap: 4px; }
  p { margin: 6px 0 0; }
</style>
