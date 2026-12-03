<script lang="ts">
  // Gráficos: almas dos times, a diferença e a sua rota contra os oponentes (instantâneos do
  // deadlock-api, a cada 3–5 min; entre eles a linha é reta).
  import { app } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import type { MatchData } from "$lib/match/api";
  import { diff, laneOf, teamSouls, type Series } from "$lib/match/calc";
  import LineChart from "./LineChart.svelte";

  let { data }: { data: MatchData } = $props();

  const myTeam = $derived(data.me != null ? data.players[data.me].team : 0);
  const mine = $derived(teamSouls(data, myTeam));
  const theirs = $derived(teamSouls(data, 1 - myTeam));
  const teams = $derived<Series[]>([
    { label: t("match.team.yours"), color: "var(--ally, var(--good))", points: mine, bold: true },
    { label: t("match.team.enemy"), color: "var(--enemy, var(--bad))", points: theirs },
  ]);
  const gap = $derived<Series[]>([{ label: t("match.chart.diff"), color: "var(--gold)", points: diff(mine, theirs), bold: true }]);

  const heroName = (id: number) => app.heroById.get(id)?.name ?? `#${id}`;
  const lane = $derived(laneOf(data));
  const ENEMY = ["var(--enemy, var(--bad))", "var(--magic, #b48cff)"];
  const laneSeries = $derived<Series[]>(
    lane
      ? [
          { label: `${t("match.you")} (${heroName(lane.me.heroId)})`, color: "var(--gold)", points: lane.me.souls, bold: true },
          ...lane.partners.map((p) => ({ label: heroName(p.heroId), color: "var(--ally, var(--good))", points: p.souls, dashed: true })),
          ...lane.enemies.map((p, i) => ({ label: heroName(p.heroId), color: ENEMY[i % ENEMY.length], points: p.souls })),
        ]
      : [],
  );
</script>

<section class="lc-card">
  <div class="lc-label">{t("match.chart.teamSouls")}</div>
  <LineChart series={teams} label={t("match.chart.teamSouls")} />
</section>

<section class="lc-card">
  <div class="lc-label">{t("match.chart.diff")}</div>
  <LineChart series={gap} area height={150} label={t("match.chart.diff")} />
</section>

<section class="lc-card">
  <div class="lc-label">{t("match.chart.lane")}</div>
  {#if lane}
    <LineChart series={laneSeries} label={t("match.chart.lane")} />
  {:else}
    <p class="muted">{t("match.chart.noLane")}</p>
  {/if}
</section>
<p class="muted note">{t("match.chart.note")}</p>

<style>
  section { padding: 12px 14px; margin-bottom: 12px; }
  .lc-label { margin-bottom: 6px; }
  .note { font-size: var(--t-xs); text-align: center; }
</style>
