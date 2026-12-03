<script lang="ts">
  // Escolha do herói: grade com ícones e busca pelo nome (sem diferença de acento nem de maiúscula).
  import { app } from "$lib/app.svelte";
  import { i18n, t } from "$lib/i18n/index.svelte";
  import { builds } from "$lib/builds/state.svelte";

  let query = $state("");
  let input = $state<HTMLInputElement>();

  const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLocaleLowerCase(i18n.tag);
  const list = $derived.by(() => {
    const q = fold(query.trim());
    return q ? app.heroes.filter((h) => fold(h.name).includes(q)) : app.heroes;
  });

  $effect(() => input?.focus());

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Enter" && list.length) builds.select(list[0].id);
    else if (e.key === "Escape" && builds.heroId != null) builds.picking = false;
  }
</script>

<section class="lc-card picker">
  <div class="bar">
    <span class="lc-label">{t("builds.pickHero")}</span>
    <input type="search" placeholder={t("heroes.search")} bind:value={query} bind:this={input} {onkeydown} aria-label={t("heroes.search")} />
  </div>
  {#if !app.heroes.length}
    <p class="muted">{t("common.loading")}</p>
  {:else if !list.length}
    <p class="muted">{t("builds.noHero")}</p>
  {/if}
  <div class="grid">
    {#each list as h (h.id)}
      <button class="hero" class:on={h.id === builds.heroId} onclick={() => builds.select(h.id)} title={h.name}>
        {#if h.icon}<img src={h.icon} alt="" loading="lazy" />{/if}
        <span>{h.name}</span>
      </button>
    {/each}
  </div>
</section>

<style>
  .picker { padding: 10px 12px; margin-bottom: 12px; }
  .bar { display: flex; align-items: center; gap: 12px; margin-bottom: 10px; }
  .bar input { width: 220px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(84px, 1fr)); gap: 6px; }
  .hero { display: grid; justify-items: center; gap: 4px; padding: 6px 4px; background: var(--panel-2); }
  .hero.on { border-color: var(--gold); }
  .hero img { width: 44px; height: 44px; border-radius: 50%; object-fit: cover; }
  .hero span { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--t-xs); }
  p { margin: 0 0 8px; }
</style>
