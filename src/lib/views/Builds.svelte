<script lang="ts">
  // Tela de builds (F2): escolha do herói e, no elo e período das configurações, a build sugerida (com o
  // código para "Colar build" no jogo), os itens por fase com WR/WPA, a ordem de habilidades e as builds
  // do alto elo e da comunidade. Outras telas abrem um herói aqui por `openHero` (`$lib/builds/state.svelte`).
  import { untrack } from "svelte";
  import { app } from "$lib/app.svelte";
  import { num } from "$lib/api";
  import { t } from "$lib/i18n/index.svelte";
  import { builds } from "$lib/builds/state.svelte";
  import { mine } from "$lib/builds/mine.svelte";
  import HeroPicker from "./builds/HeroPicker.svelte";
  import SuggestedBuild from "./builds/SuggestedBuild.svelte";
  import CopySteps from "./builds/CopySteps.svelte";
  import PhaseItems from "./builds/PhaseItems.svelte";
  import AbilityOrder from "./builds/AbilityOrder.svelte";
  import CommunityBuilds from "./builds/CommunityBuilds.svelte";
  import TopBuilds from "./builds/TopBuilds.svelte";
  import MyBuilds from "./builds/MyBuilds.svelte";
  import { scopeHint, scopeText } from "$lib/mode/mode";
  import ModeSwitch from "./parts/ModeSwitch.svelte";

  // Relê quando muda o herói, o elo, o período, o modo ou o idioma (os dados guardados valem para um filtro só).
  $effect(() => {
    void [builds.heroId, app.settings?.rankTier, app.settings?.days, app.settings?.gameMode, app.status?.locale];
    untrack(() => void builds.ensure());
  });

  const hero = $derived(builds.heroId == null ? null : (app.heroById.get(builds.heroId) ?? null));
  const tierName = $derived(app.ranks.find((r) => r.tier === app.settings?.rankTier)?.name ?? "");
  const data = $derived(builds.data?.heroId === builds.heroId ? builds.data : null);

  // Minhas builds depois dos dados da tela (a comparação usa a mesma estatística, já calculada).
  $effect(() => {
    const d = data;
    if (d && !builds.loading) untrack(() => void mine.load(d.heroId));
  });
</script>

{#if builds.picking || builds.heroId == null}
  <HeroPicker />
{/if}

{#if builds.heroId != null}
  <div class="head">
    {#if hero?.icon}<img src={hero.icon} alt="" />{/if}
    <h2>{hero?.name ?? ""}</h2>
    {#if !builds.picking}<button class="link" onclick={() => (builds.picking = true)}>{t("builds.change")}</button>{/if}
    <span class="muted scope">
      {scopeText(tierName)}{#if data} · {t("builds.heroMatches", { count: data.matches })}{/if}
    </span>
    <span class="muted note" title={scopeHint()}>ⓘ</span>
    <div class="modes"><ModeSwitch /></div>
    <div class="lc-seg metric" role="group" aria-label={t("builds.metric")}>
      <button class:on={builds.metric === "wr"} aria-pressed={builds.metric === "wr"} onclick={() => (builds.metric = "wr")} title={t("builds.wrHint")}>WR</button>
      <!-- No Street Brawl o WPA não existe (o endpoint é só do modo normal): o botão fica desligado e diz por quê. -->
      <button class:on={builds.metric === "wpa"} aria-pressed={builds.metric === "wpa"} disabled={!!data && !data.wpa}
        onclick={() => (builds.metric = "wpa")}
        title={data && !data.wpa ? (data.mode === "street_brawl" ? t("mode.wpaOff") : t("builds.wpaOff")) : t("builds.wpaHint")}>WPA</button>
    </div>
  </div>

  {#if builds.error}
    <p class="down">{t("common.error", { error: builds.error })} <button class="link" onclick={() => builds.ensure(true)}>{t("common.retry")}</button></p>
  {:else if !data}
    <p class="muted">{t("common.loading")}</p>
  {:else}
    <div class="stack">
      <SuggestedBuild />
      {#if builds.copied}<CopySteps />{/if}
      <MyBuilds />
      <div class="cols">
        <PhaseItems />
        <div class="side">
          <AbilityOrder />
          <TopBuilds />
          <CommunityBuilds />
        </div>
      </div>
    </div>
    {#if builds.loading}<p class="muted">{t("common.loading")}</p>{/if}
  {/if}
{/if}

<style>
  .head { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; margin-bottom: 10px; }
  .head img { width: 34px; height: 34px; border-radius: 50%; object-fit: cover; }
  .head h2 { margin: 0; font-size: var(--t-xl); }
  .head .link { padding: 0; }
  .scope { font-size: var(--t-xs); }
  .note { cursor: help; }
  .modes { margin-inline-start: auto; }
  .stack { display: grid; gap: 12px; }
  .cols { display: grid; grid-template-columns: minmax(0, 1.5fr) minmax(280px, 1fr); gap: 12px; align-items: start; }
  .side { display: grid; gap: 12px; min-width: 0; }
  @media (max-width: 860px) {
    .cols { grid-template-columns: minmax(0, 1fr); }
  }
</style>
