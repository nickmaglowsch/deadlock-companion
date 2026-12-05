<script lang="ts">
  // Você contra o próximo elo: médias por minuto das suas últimas partidas contra a média dos mesmos
  // heróis no tier seguinte, com a margem de 95%. Só diferença fora da margem é destacada. Segue a fila
  // das configurações (as suas partidas e a referência); no Street Brawl não há elo e a seção explica.
  import { fixed, num } from "$lib/api";
  import { pts, t } from "$lib/i18n/index.svelte";
  import type { Metric, MetricKey, VsNext } from "$lib/profile/api";
  import { tierColor, tierName } from "./rank";
  import { noneInQueue, queue } from "$lib/queue/queue";
  import QueueSwitch from "../parts/QueueSwitch.svelte";

  let { data }: { data: VsNext | null } = $props();

  const NAMES: Record<MetricKey, string> = { kills: "profile.mKills", deaths: "profile.mDeaths", assists: "profile.mAssists", souls: "profile.mSouls", lastHits: "profile.mLastHits" };
  const DIGITS: Record<MetricKey, number> = { kills: 2, deaths: 2, assists: 2, souls: 0, lastHits: 1 };
  const fmt = (m: Metric, x: number) => (DIGITS[m.key] ? fixed(x, DIGITS[m.key]) : num(Math.round(x)));
  const verdict = (m: Metric) => {
    if (!m.clear) return "none";
    return (m.lowerIsBetter ? m.delta < 0 : m.delta > 0) ? "good" : "bad";
  };

  const tier = $derived(data ? tierName(data.tier) : "");
  const period = $derived(data ? t("settings.daysN", { count: data.days }) : "");
  const queueLabel = $derived(t(`queue.${data?.queue ?? queue()}`));
</script>

<section class="lc-card card">
  <div class="head">
    <div class="lc-label">{t("profile.vsTitle")}</div>
    <QueueSwitch />
  </div>
  {#if data?.queue === "street_brawl"}
    <p class="muted">{t("profile.vsBrawl")}</p>
  {:else if !data}
    <p class="muted">{t("profile.vsNoRank")}</p>
  {:else}
    <p class="muted note">
      {t("profile.vsQueue", { queue: queueLabel })} · {t("profile.vsScope", { tier, period })} · {t("profile.vsMatches", { n: data.matches })}
      <span class="hint" title={t("heroes.badgeHint")}>ⓘ</span>
    </p>
    {#if data.sameTier}<p class="muted note">{t("profile.vsSameTier", { tier })}</p>{/if}
    {#if !data.metrics.length}
      <!-- Nenhuma partida na fila escolhida não é "poucas partidas (0 de 5)": o vazio é da fila (issue #18). -->
      <p class="muted">{data.matches === 0 && data.queue !== "all" ? noneInQueue(data.queue, "profile.vsNoQueue") : t("profile.vsFew", { n: data.matches, min: data.minMatches })}</p>
    {:else}
      <table>
        <thead>
          <tr>
            <th>{t("profile.metric")}</th>
            <th>{t("profile.you")}</th>
            <th style:color={tierColor(data.tier)}>{tier}</th>
            <th>{t("profile.diff")}</th>
            <th></th>
          </tr>
        </thead>
        <tbody>
          {#each data.metrics as m (m.key)}
            {@const v = verdict(m)}
            <tr class={v}>
              <td>{t(NAMES[m.key])}</td>
              <td><b>{fmt(m, m.you)}</b></td>
              <td class="muted">{fmt(m, m.reference)}</td>
              <td class="diff">{pts(m.delta, DIGITS[m.key])} <span class="muted">± {fmt(m, m.margin)}</span></td>
              <td class="verdict">{t(v === "good" ? "profile.gapGood" : v === "bad" ? "profile.gapBad" : "profile.gapNone")}</td>
            </tr>
          {/each}
        </tbody>
      </table>
      <p class="muted how">{t("profile.vsHow", { tier })}</p>
    {/if}
  {/if}
</section>

<style>
  .card { padding: 12px 14px; }
  .head { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; }
  .note { margin: 4px 0 8px; font-size: var(--t-xs); }
  .hint { cursor: help; }
  table { width: 100%; border-collapse: collapse; }
  th { text-align: start; padding: 6px 8px; font-size: var(--t-xs); border-bottom: 1px solid var(--line); }
  td { padding: 5px 8px; border-bottom: 1px solid color-mix(in srgb, var(--line) 50%, transparent); white-space: nowrap; }
  tr { border-inline-start: 3px solid transparent; }
  tr.good { border-inline-start-color: var(--good); }
  tr.bad { border-inline-start-color: var(--bad); }
  tr.good .verdict, tr.good .diff { color: var(--good); }
  tr.bad .verdict, tr.bad .diff { color: var(--bad); }
  tr.none .verdict { color: var(--muted); }
  .how { margin: 8px 0 0; font-size: var(--t-2xs); }
</style>
