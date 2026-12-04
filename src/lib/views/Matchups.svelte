<script lang="ts">
  // Confrontos: escolhe um herói e vê contra quem ele vai bem ou mal (counters) e com quem combina
  // (sinergia), como diferença para o WR base dele (`meta.rs`, deadlock-api `hero-counter-stats` e
  // `hero-synergy-stats`, uma consulta para todos os heróis, fatiada no backend).
  import { untrack } from "svelte";
  import { app } from "$lib/app.svelte";
  import { num, pct } from "$lib/api";
  import { lower, pts, t } from "$lib/i18n/index.svelte";
  import { metaApi, type Matchups, type Pair } from "$lib/meta/api";
  import { metaState } from "$lib/meta/state.svelte";
  import { isBrawl, scopeHint, scopeText } from "$lib/mode/mode";
  import ModeSwitch from "./parts/ModeSwitch.svelte";

  /** Quantos heróis em cada lista. */
  const TOP = 8;

  let filter = $state("");
  let data = $state.raw<Matchups | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let token = 0;

  async function load() {
    const hero = metaState.hero;
    const mine = ++token;
    error = null;
    if (hero == null) {
      data = null;
      return;
    }
    loading = true;
    try {
      // O filtro de lane é do modo normal (no Street Brawl o backend também o ignora).
      const d = await metaApi.matchups(hero, metaState.sameLane && !isBrawl());
      if (mine === token) data = d;
    } catch (e) {
      if (mine === token) error = String(e);
    } finally {
      if (mine === token) loading = false;
    }
  }

  // Recarrega ao trocar herói, o filtro de lane, o elo, o período ou o modo.
  $effect(() => {
    void metaState.hero;
    void metaState.sameLane;
    void app.settings?.rankTier;
    void app.settings?.days;
    void app.settings?.gameMode;
    untrack(() => void load());
  });

  const heroes = $derived.by(() => {
    const f = lower(filter.trim());
    return app.heroes.filter((h) => !f || lower(h.name).includes(f));
  });
  const hero = $derived(metaState.hero == null ? undefined : app.heroById.get(metaState.hero));

  /** Os `TOP` melhores (delta > 0) e os `TOP` piores (delta < 0, do pior para cima). */
  function split(pairs: Pair[]) {
    return {
      best: pairs.filter((p) => p.delta > 0).slice(0, TOP),
      worst: pairs.filter((p) => p.delta < 0).slice(-TOP).reverse(),
    };
  }
  const enemies = $derived(data ? split(data.enemies.pairs) : null);
  const allies = $derived(data ? split(data.allies.pairs) : null);

  function pick(id: number) {
    metaState.hero = id;
    filter = "";
  }

  const tierName = $derived(app.ranks.find((r) => r.tier === app.settings?.rankTier)?.name ?? "");
</script>

{#snippet list(title: string, pairs: Pair[])}
  <section class="lc-card list">
    <h3>{title}</h3>
    {#if !pairs.length}
      <p class="muted small">{t("meta.noData")}</p>
    {:else}
      <ol>
        {#each pairs as p (p.heroId)}
          {@const other = app.heroById.get(p.heroId)}
          <li>
            <button class="who" onclick={() => pick(p.heroId)} disabled={!other}>
              {#if other?.icon}<img src={other.icon} alt="" />{/if}<span>{other?.name ?? `#${p.heroId}`}</span>
            </button>
            <b class:up={p.delta > 0} class:down={p.delta < 0} title={t("meta.deltaHint")}>{pts(p.delta, 1)}</b>
            <span class="muted wr">{pct(p.wr)}</span>
            <span class="muted n">{t("meta.matchesN", { count: p.matches })}</span>
          </li>
        {/each}
      </ol>
    {/if}
  </section>
{/snippet}

<div class="head">
  <input type="search" placeholder={t("heroes.search")} bind:value={filter} />
  {#if isBrawl()}
    <label class="lane muted" title={t("mode.sameLaneOff")}>
      <input type="checkbox" checked={false} disabled />{t("meta.sameLane")}
    </label>
  {:else}
    <label class="lane" title={t("meta.sameLaneHint")}>
      <input type="checkbox" bind:checked={metaState.sameLane} />{t("meta.sameLane")}
    </label>
  {/if}
  <ModeSwitch />
  <span class="muted scope">{scopeText(tierName)}</span>
  <span class="muted note" title={scopeHint()}>ⓘ</span>
</div>

<div class="grid" role="listbox" aria-label={t("heroes.hero")}>
  {#each heroes as h (h.id)}
    <button class="pick" class:on={h.id === metaState.hero} role="option" aria-selected={h.id === metaState.hero} title={h.name} onclick={() => pick(h.id)}>
      {#if h.icon}<img src={h.icon} alt={h.name} />{:else}<span>{h.name.slice(0, 2)}</span>{/if}
    </button>
  {/each}
</div>

{#if !hero}
  <p class="muted">{t("meta.pickHero")}</p>
{:else}
  <div class="title">
    {#if hero.icon}<img src={hero.icon} alt="" />{/if}
    <h2>{hero.name}</h2>
    {#if data}
      <span class="muted">{t("meta.counters")} · {t("meta.base", { wr: pct(data.enemies.base) })}</span>
      <span class="muted">{t("meta.synergy")} · {t("meta.base", { wr: pct(data.allies.base) })}</span>
    {/if}
    {#if loading}<span class="muted">{t("common.loading")}</span>{/if}
  </div>
  {#if error}
    <p class="down">{t("common.error", { error })} <button class="link" onclick={() => load()}>{t("common.retry")}</button></p>
  {:else if enemies && allies}
    <div class="cols">
      {@render list(t("meta.beats"), enemies.best)}
      {@render list(t("meta.losesTo"), enemies.worst)}
      {@render list(t("meta.bestAllies"), allies.best)}
      {@render list(t("meta.worstAllies"), allies.worst)}
    </div>
    <p class="muted small">{t("meta.deltaHint")}</p>
  {/if}
{/if}

<style>
  .head { display: flex; align-items: center; flex-wrap: wrap; gap: 8px 12px; margin-bottom: 10px; }
  .head input[type="search"] { width: 200px; }
  .lane { display: inline-flex; align-items: center; gap: 6px; cursor: pointer; }
  .note { cursor: help; }
  .grid { display: flex; flex-wrap: wrap; gap: 4px; margin-bottom: 12px; }
  .pick { width: 38px; height: 38px; padding: 0; border-radius: 50%; overflow: hidden; border: 2px solid transparent; background: var(--panel-2); opacity: 0.75; }
  .pick:hover:not(:disabled) { opacity: 1; }
  .pick.on { border-color: var(--gold); opacity: 1; }
  .pick img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .pick span { font-size: var(--t-xs); }
  .title { display: flex; align-items: center; flex-wrap: wrap; gap: 6px 14px; margin-bottom: 10px; }
  .title img { width: 40px; height: 40px; border-radius: 50%; object-fit: cover; }
  .title h2 { margin: 0; }
  .cols { display: grid; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); gap: 12px; }
  .list { padding: 10px 12px; }
  .list h3 { margin: 0 0 6px; font-size: var(--t-sm, 0.95rem); }
  ol { list-style: none; margin: 0; padding: 0; }
  li { display: grid; grid-template-columns: 1fr auto auto auto; align-items: center; gap: 10px; padding: 3px 0; border-bottom: 1px solid color-mix(in srgb, var(--line) 50%, transparent); }
  li:last-child { border-bottom: none; }
  .who { display: flex; align-items: center; gap: 8px; min-width: 0; padding: 0; border: none; background: none; color: inherit; font-weight: 600; text-align: start; }
  .who:hover:not(:disabled) { color: var(--gold); }
  .who span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .who img { width: 24px; height: 24px; border-radius: 50%; object-fit: cover; }
  li b { font-variant-numeric: tabular-nums; cursor: help; }
  .wr, .n { font-size: var(--t-xs); font-variant-numeric: tabular-nums; text-align: end; }
  .small { font-size: var(--t-xs); }
</style>
