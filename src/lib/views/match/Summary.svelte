<script lang="ts">
  // Resumo (relatório da partida): você nesta partida contra uma referência sua (a última vitória com
  // o mesmo herói ou a média das últimas, com as contagens levadas à duração desta partida) e contra a
  // média do herói no próximo elo, em partidas de duração parecida. No topo, 2 ou 3 frases com o que
  // mais mudou. Só marca o que passa da variação normal (`postgame::metrics`, `$lib/match/report`).
  import { app } from "$lib/app.svelte";
  import { fixed, num, pct, type Settings } from "$lib/api";
  import { i18n, pts, t } from "$lib/i18n/index.svelte";
  import { matchApi, type Compare, type MatchData, type MatchPlayer, type MetricId, type Wins } from "$lib/match/api";
  import { clock, diff, leadStats, phaseOf, teamSouls } from "$lib/match/calc";
  import { IDS, RATE, mineOf, report, verdict, vsRank, vsWins, type Cmp, type ReportLine } from "$lib/match/report";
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

  // As suas vitórias anteriores com o herói (pelo histórico; a partida da última fica no cache como as outras).
  let wins = $state.raw<Wins | null>(null);
  let winsLoading = $state(false);
  $effect(() => {
    const id = data.matchId;
    wins = null;
    winsLoading = true;
    matchApi.wins(id).then(
      (w) => { if (data.matchId === id) wins = w; },
      () => {},
    ).finally(() => { if (data.matchId === id) winsLoading = false; });
  });

  // Referência: a escolhida (lembrada nas configurações); se ela faltar, a outra.
  type Ref = Settings["matchReference"];
  const chosenRef = $derived<Ref>(app.settings?.matchReference ?? "last_win");
  function setRef(r: Ref) {
    if (app.settings && r !== chosenRef) void app.save({ ...app.settings, matchReference: r });
  }
  const last = $derived(wins?.last ?? null);
  const recent = $derived(wins?.recent ?? null);
  const ref = $derived<Ref | null>(
    chosenRef === "recent_wins" && recent ? "recent_wins" : last ? "last_win" : recent ? "recent_wins" : null,
  );
  const refValues = $derived(ref === "recent_wins" ? (recent?.values ?? []) : ref === "last_win" ? (last?.values ?? []) : []);
  const refLabel = $derived(ref === "recent_wins" ? t("match.recentWins", { n: recent?.count ?? 0 }) : t("match.lastWin"));

  const mine = $derived(mineOf(me, data.durationS));
  const winCmps = $derived(vsWins(mine, refValues));
  const winById = $derived(new Map(winCmps.map((c) => [c.id, c])));

  const hasCmp = $derived(!!cmp && cmp.matches > 0);
  const rankCmps = $derived(hasCmp && cmp && !cmp.smallSample ? vsRank(cmp.metrics) : []);
  const byId = $derived(new Map((cmp?.metrics ?? []).map((m) => [m.id, m])));

  const date = (unix: number) => new Date(unix * 1000).toLocaleDateString(i18n.tag, { dateStyle: "short" });
  const rankName = (tier: number | null | undefined) => (tier == null ? t("settings.rankAll") : (app.ranks.find((r) => r.tier === tier)?.name ?? String(tier)));
  const heroName = $derived(app.heroById.get(me.heroId)?.name ?? `#${me.heroId}`);

  /** Por minuto: inteiro (last hits com uma casa); contagens: inteiras as suas, com uma casa as de referência (ajustadas). */
  const fmt = (id: MetricId, x: number) => (id === "lastHits" ? fixed(x, 1) : RATE.has(id) ? num(Math.round(x)) : fixed(x, 1));
  const mineText = (id: MetricId) => (RATE.has(id) ? fmt(id, mine[id]) : num(mine[id]));
  /** Diferença: em % para o que é por minuto, em unidades para as contagens. */
  function change(id: MetricId, a: number, b: number): string {
    const d = a - b;
    if (!RATE.has(id)) return pts(d, 1);
    const rel = b ? (100 * d) / b : 0;
    return `${rel >= 0 ? "+" : "−"}${pct(Math.abs(rel))}`;
  }
  const delta = (c: Cmp) => change(c.id, c.mine, c.ref);
  const line = (c: Cmp) => t("match.line", { metric: t(`match.metric.${c.id}`), mine: mineText(c.id), avg: fmt(c.id, c.ref), diff: delta(c) });
  const lineWin = (c: Cmp) =>
    t(ref === "recent_wins" ? "match.lineRecent" : "match.lineWin", { metric: t(`match.metric.${c.id}`), mine: mineText(c.id), win: fmt(c.id, c.ref), diff: delta(c) });

  const good = $derived(rankCmps.filter((c) => verdict(c) === "better"));
  const bad = $derived(rankCmps.filter((c) => verdict(c) === "worse"));
  const goodWin = $derived(winCmps.filter((c) => verdict(c) === "better"));
  const badWin = $derived(winCmps.filter((c) => verdict(c) === "worse"));

  // Relatório: contra a sua referência; sem vitória anterior, contra a média do elo.
  const reportOn = $derived<"win" | "rank" | null>(ref ? "win" : !winsLoading && rankCmps.length ? "rank" : null);
  const lines = $derived(report(reportOn === "win" ? winCmps : rankCmps));
  const reportTitle = $derived(
    reportOn === "rank"
      ? t("match.report.vsRank", { rank: rankName(cmp?.tier) })
      : ref === "recent_wins"
        ? t("match.report.vsRecent", { n: recent?.count ?? 0 })
        : t("match.report.vsLast"),
  );
  const sentence = (l: ReportLine) =>
    RATE.has(l.id)
      ? t(`match.report.${l.id}.${l.verdict}`, { diff: delta(l) })
      : t(`match.report.${l.id}.${l.verdict}`, { mine: num(l.mine), ref: fixed(l.ref, 1) });

  // Da própria partida: quanto tempo o seu time ficou na frente em almas e as mortes nas rotas.
  const lead = $derived.by(() => {
    const mineSouls = teamSouls(data, me.team);
    const other = teamSouls(data, 1 - me.team);
    return leadStats(diff(mineSouls, other));
  });
  const earlyDeaths = $derived(me.deathList.filter((d) => phaseOf(d.t) === "lane").length);
</script>

{#if reportOn}
  <section class="lc-card report">
    <div class="head">
      <span class="lc-label">{t("match.report.title")}</span>
      <span class="muted scope">{reportTitle}</span>
    </div>
    {#if lines.length}
      <ul>
        {#each lines as l (l.id)}<li class:up={l.verdict === "better"} class:down={l.verdict === "worse"}><span>{sentence(l)}</span></li>{/each}
      </ul>
    {:else}
      <p class="muted">{t("match.report.even")}</p>
    {/if}
  </section>
{/if}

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
    {#if last || recent}
      <div class="ref">
        <span class="lc-label">{t("match.reference")}</span>
        <div class="lc-seg" role="group" aria-label={t("match.reference")}>
          <button aria-pressed={ref === "last_win"} disabled={!last || !app.settings} title={t("match.lastWinHint")} onclick={() => setRef("last_win")}>{t("match.lastWin")}</button>
          <button aria-pressed={ref === "recent_wins"} disabled={!recent || !app.settings} title={t("match.recentWinsHint")} onclick={() => setRef("recent_wins")}>
            {t("match.recentWins", { n: recent?.count ?? 0 })}
          </button>
        </div>
      </div>
    {/if}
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
  {:else if loading && !cmp && !ref}
    <p class="muted">{t("common.loading")}</p>
  {:else if !hasCmp && !ref}
    <p class="muted">{t("match.noCompare")}</p>
  {/if}
  {#if hasCmp || ref}
    <table class:dim={loading}>
      <thead>
        <tr>
          <th></th>
          <th>{t("match.you")}</th>
          {#if ref}
            <th class="group" title={ref === "recent_wins" ? t("match.recentWinsHint") : t("match.lastWinHint")}>{refLabel}</th><th>{t("match.difference")}</th>
          {/if}
          {#if hasCmp}<th class="group">{t("match.average")}</th><th>{t("match.difference")}</th>{/if}
        </tr>
      </thead>
      <tbody>
        {#each IDS as id (id)}
          {@const m = byId.get(id)}
          {@const w = winById.get(id)}
          {@const v = w ? verdict(w) : "even"}
          <tr>
            <td>{t(`match.metric.${id}`)}</td>
            <td><b>{mineText(id)}</b></td>
            {#if ref}
              {#if w}
                <td class="muted group">{fmt(id, w.ref)}{#if !RATE.has(id)}<sup>*</sup>{/if}</td>
                <td class:up={v === "better"} class:down={v === "worse"} class:muted={v === "even"}>{delta(w)}</td>
              {:else}<td class="muted group" title={t("match.recentNoDamage")}>—</td><td class="muted">—</td>{/if}
            {/if}
            {#if hasCmp}
              {#if m}
                <td class="muted group">{fmt(id, m.avg)}</td>
                <td class:up={m.verdict === "better"} class:down={m.verdict === "worse"} class:muted={m.verdict === "even"}>{change(id, m.mine, m.avg)}</td>
              {:else}<td class="group">—</td><td>—</td>{/if}
            {/if}
          </tr>
        {/each}
      </tbody>
    </table>
    {#if ref === "last_win" && last}
      <p class="muted small">
        {t("match.lastWinScope", { date: date(last.startTime), duration: clock(last.durationS), kda: `${last.kills}/${last.deaths}/${last.assists}` })}
        <button class="link" onclick={() => matchView.open(last.matchId)}>{t("match.openLastWin")}</button>
      </p>
    {:else if ref === "recent_wins" && recent}
      <p class="muted small">
        {t("match.recentWinsScope", { n: recent.count, from: date(recent.fromTime), to: date(recent.toTime), duration: clock(recent.avgDurationS) })}
        {t("match.recentNoDamage")}
      </p>
    {:else if !winsLoading}
      <p class="muted small">{t("match.noLastWin")}</p>
    {/if}
    {#if ref}<p class="muted small">* {t("match.scaledHint", { duration: clock(data.durationS) })}</p>{/if}
    {#if hasCmp && cmp?.smallSample}<p class="muted small">{t("match.smallSample")}</p>{/if}
    <p class="muted small">{t("match.varianceHint")}</p>
  {/if}
</section>

<div class="cols">
  <section class="lc-card">
    <div class="lc-label up">{t("match.wentWell")}</div>
    {#if good.length || goodWin.length}
      <ul>
        {#each good as c (c.id)}<li>{line(c)}</li>{/each}
        {#each goodWin as c (c.id)}<li>{lineWin(c)}</li>{/each}
      </ul>
    {:else}
      <p class="muted">{t("match.nothingNotable")}</p>
    {/if}
  </section>
  <section class="lc-card">
    <div class="lc-label down">{t("match.toImprove")}</div>
    {#if bad.length || badWin.length || earlyDeaths >= 3}
      <ul>
        {#each bad as c (c.id)}<li>{line(c)}</li>{/each}
        {#each badWin as c (c.id)}<li>{lineWin(c)}</li>{/each}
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
  .bar label, .ref { display: inline-flex; align-items: center; gap: 8px; }
  .scope { font-size: var(--t-sm); }
  .note { cursor: help; }
  .report .head { display: flex; align-items: baseline; flex-wrap: wrap; gap: 4px 10px; }
  .report ul { list-style: none; padding: 0; }
  .report li { padding-inline-start: 10px; border-inline-start: 3px solid var(--line); }
  .report li.up { border-inline-start-color: var(--good); }
  .report li.down { border-inline-start-color: var(--bad); }
  .report li > span { color: var(--text); }
  table { width: 100%; border-collapse: collapse; transition: opacity var(--speed); }
  table.dim { opacity: 0.5; }
  th { font-size: var(--t-2xs); font-weight: 600; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); text-align: end; padding: 4px 8px; }
  td { padding: 5px 8px; text-align: end; border-top: 1px solid var(--line); }
  th:first-child, td:first-child { text-align: start; }
  th.group, td.group { border-inline-start: 1px solid var(--line); }
  sup { font-size: 0.75em; margin-inline-start: 1px; }
  .small { font-size: var(--t-xs); margin: 8px 0 0; }
  .cols { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .cols section { margin-bottom: 12px; }
  ul { margin: 8px 0 0; padding-inline-start: 18px; display: grid; gap: 4px; }
  p { margin: 6px 0 0; }
</style>
