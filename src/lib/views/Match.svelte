<script lang="ts">
  // Análise de uma partida (PLAN F4): aberta pelo histórico da tela inicial ou sozinha no fim da
  // partida (`postgame.rs`). Só heróis e números: nenhum dado de outros jogadores.
  import { onDestroy } from "svelte";
  import { app } from "$lib/app.svelte";
  import { num } from "$lib/api";
  import { i18n, t } from "$lib/i18n/index.svelte";
  import { matchApi, type MatchData } from "$lib/match/api";
  import { clock } from "$lib/match/calc";
  import { matchView } from "$lib/match/state.svelte";
  import { query } from "$lib/env";
  import Summary from "./match/Summary.svelte";
  import Scoreboard from "./match/Scoreboard.svelte";
  import Charts from "./match/Charts.svelte";
  import Items from "./match/Items.svelte";
  import Deaths from "./match/Deaths.svelte";

  type Tab = "summary" | "scoreboard" | "charts" | "items" | "deaths";
  const TABS: Tab[] = ["summary", "scoreboard", "charts", "items", "deaths"];
  /** `?aba=` no navegador e nas prévias do estúdio. */
  const FIRST_TAB: Tab = TABS.find((x) => x === query.get("aba")) ?? "summary";

  let tab = $state<Tab>("summary");
  let data = $state.raw<MatchData | null>(null);
  let missing = $state(false);
  let error = $state<string | null>(null);
  let loading = $state(false);

  async function load(id: number) {
    loading = true;
    error = null;
    missing = false;
    data = null;
    try {
      const d = await matchApi.get(id);
      if (matchView.id !== id) return;
      data = d;
      missing = d == null;
    } catch (e) {
      if (matchView.id === id) error = String(e);
    } finally {
      if (matchView.id === id) loading = false;
    }
  }

  $effect(() => {
    const id = matchView.id;
    if (id != null) {
      tab = FIRST_TAB;
      void load(id);
    }
  });

  // Saiu da tela (outra aba do topo): a partida fecha e a tela inicial volta da próxima vez.
  onDestroy(() => matchView.close());

  const me = $derived(data?.me != null ? data.players[data.me] : null);
  const hero = $derived(me ? app.heroById.get(me.heroId) : undefined);
  const won = $derived(me != null && data != null && me.team === data.winningTeam);
  const when = (unix: number) => new Date(unix * 1000).toLocaleString(i18n.tag, { dateStyle: "short", timeStyle: "short" });
</script>

<section class="lc-card head">
  <button class="back" onclick={() => matchView.close()}>← {t("match.back")}</button>
  {#if data && me}
    {#if hero?.icon}<img src={hero.icon} alt="" />{/if}
    <div class="who">
      <b class="lc-head">{hero?.name ?? `#${me.heroId}`}</b>
      <span class:up={won} class:down={!won}>{won ? t("home.win") : t("home.loss")}</span>
    </div>
    <div class="lc-stats">
      <div><b>{me.kills}/{me.deaths}/{me.assists}</b><span>{t("heroes.kda")}</span></div>
      <div><b>{num(me.netWorth)}</b><span>{t("match.col.souls")}</span></div>
      <div><b>{clock(data.durationS)}</b><span>{t("match.duration")}</span></div>
      <div><b class="date">{when(data.startTime)}</b><span>#{data.matchId}</span></div>
    </div>
  {:else if data}
    <span class="muted">#{data.matchId} · {clock(data.durationS)}</span>
  {/if}
</section>

{#if loading}
  <p class="muted">{t("common.loading")}</p>
{:else if error}
  <p class="down">{t("common.error", { error })} <button class="link" onclick={() => matchView.id != null && load(matchView.id)}>{t("common.retry")}</button></p>
{:else if missing}
  <p class="muted">{t("match.notFound")} <button class="link" onclick={() => matchView.id != null && load(matchView.id)}>{t("common.retry")}</button></p>
{:else if data && !me}
  <p class="muted">{t("match.notYours")}</p>
  <Scoreboard {data} />
{:else if data && me}
  <nav class="lc-seg tabs" aria-label={t("match.tabs")}>
    {#each TABS as k (k)}
      <button class:on={tab === k} aria-pressed={tab === k} onclick={() => (tab = k)}>{t(`match.tab.${k}`)}</button>
    {/each}
  </nav>
  {#if tab === "summary"}<Summary {data} {me} />
  {:else if tab === "scoreboard"}<Scoreboard {data} />
  {:else if tab === "charts"}<Charts {data} />
  {:else if tab === "items"}<Items {data} {me} />
  {:else}<Deaths {me} />{/if}
{/if}

<style>
  section { padding: 10px 14px; margin-bottom: 12px; }
  .head { display: flex; align-items: center; gap: 12px; }
  .head img { width: 44px; height: 44px; border-radius: 50%; object-fit: cover; background: var(--panel-2); }
  .who { display: grid; }
  .who b { font-size: var(--t-xl); }
  .head .lc-stats { margin-inline-start: auto; min-width: 380px; }
  .date { font-size: var(--t-sm) !important; }
  .tabs { margin-bottom: 12px; }
  .tabs > button { text-transform: uppercase; letter-spacing: 0.06em; }
</style>
