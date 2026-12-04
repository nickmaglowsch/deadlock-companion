<script lang="ts">
  // Build sugerida pela métrica escolhida: as categorias com o nome que vai para o jogo (com a estatística)
  // e o botão de copiar o código para "Colar build".
  import { t } from "$lib/i18n/index.svelte";
  import { builds } from "$lib/builds/state.svelte";
  import ItemIcon from "./ItemIcon.svelte";
  import CopyButton from "./CopyButton.svelte";
  import SaveMine from "./SaveMine.svelte";

  const s = $derived(builds.data?.suggested.find((x) => x.metric === builds.metric) ?? builds.data?.suggested[0] ?? null);
  const abilityName = $derived(new Map((builds.data?.abilities ?? []).map((a) => [a.id, a.name])));
</script>

<section class="lc-card suggested">
  <div class="head">
    <div>
      <div class="lc-label">{t("builds.suggested")}</div>
      <small class="muted">{t("builds.suggestedHint", { metric: (s?.metric ?? builds.metric).toUpperCase() })}</small>
    </div>
    <div class="btns">
      {#if s && s.categories.length}<SaveMine source={{ kind: "suggested", metric: s.metric }} name={t("builds.mine.defaultName", { metric: s.metric.toUpperCase() })} />{/if}
      {#if s?.code}<CopyButton code={s.code} id={`suggested:${s.metric}`} primary />{/if}
    </div>
  </div>
  {#if !s || !s.categories.length}
    <p class="muted">{t("builds.noSuggestion")}</p>
  {:else}
    <div class="cats">
      {#each s.categories as c (c.key)}
        <div class="cat" class:optional={c.optional}>
          <div class="name" title={c.name}>{c.name}</div>
          <div class="items">
            {#each c.items as i (i.id)}
              <ItemIcon item={builds.itemById.get(i.id)} id={i.id} note={i.annotation} size={36} />
            {/each}
          </div>
        </div>
      {/each}
    </div>
    {#if s.abilities.length}
      <p class="muted order" title={s.abilities.map((a) => abilityName.get(a) ?? a).join(" → ")}>{t("builds.includesAbilities")}</p>
    {/if}
  {/if}
</section>

<style>
  .suggested { padding: 10px 12px; }
  .head { display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; margin-bottom: 8px; }
  .head small { font-size: var(--t-xs); }
  .btns { display: flex; gap: 6px; flex: none; }
  .cats { display: flex; flex-wrap: wrap; gap: 10px; }
  .cat { display: grid; gap: 4px; padding: 6px 8px; border: 1px solid var(--line); border-radius: var(--r-sm); background: var(--panel-2); }
  .cat.optional { border-style: dashed; }
  .name { font-size: var(--t-xs); font-weight: 600; white-space: nowrap; }
  .items { display: flex; gap: 4px; }
  .order { margin: 8px 0 0; font-size: var(--t-xs); }
  p { margin: 0; }
</style>
