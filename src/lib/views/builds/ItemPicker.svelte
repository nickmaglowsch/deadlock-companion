<script lang="ts">
  // Seletor de item para uma parte da variação: busca pelo nome, filtro por tipo e, quando há estatística,
  // o WR do item na fase e a diferença para a build sugerida (a mesma conta do `my_builds.rs`).
  import { i18n, pct, pts, t } from "$lib/i18n/index.svelte";
  import { builds } from "$lib/builds/state.svelte";
  import { mine } from "$lib/builds/mine.svelte";
  import type { ItemRow, PhaseKey, SectionKey, Slot } from "$lib/builds/api";
  import ItemIcon from "./ItemIcon.svelte";

  let { section, exclude, full, onpick, onclose }: { section: SectionKey; exclude: Set<number>; full: boolean; onpick: (id: number) => void; onclose: () => void } = $props();

  let query = $state("");
  let slot = $state<Slot | "all">("all");
  let sort = $state<"shop" | "delta">("shop");
  let input = $state<HTMLInputElement>();
  $effect(() => input?.focus());

  const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLocaleLowerCase(i18n.tag);

  /** Linha do item na fase da parte; no situacional, a fase em que ele é mais comprado. */
  function stat(id: number): [PhaseKey, ItemRow] | null {
    const phases = builds.data?.phases ?? [];
    const own = phases.find((p) => p.key === section);
    if (own) {
      const r = own.items.find((x) => x.id === id);
      return r ? [own.key, r] : null;
    }
    let best: [PhaseKey, ItemRow] | null = null;
    for (const p of phases) {
      const r = p.items.find((x) => x.id === id);
      if (r && (!best || r.matches > best[1].matches)) best = [p.key, r];
    }
    return best;
  }

  const list = $derived.by(() => {
    const q = fold(query.trim());
    const rows = builds.items
      .filter((i) => (slot === "all" || i.slot === slot) && (!q || fold(i.name).includes(q)))
      .map((item) => {
        const hit = stat(item.id);
        const base = hit ? (mine.view?.bases?.[hit[0]] ?? null) : null;
        return { item, hit, delta: hit && base != null ? hit[1].wr - base : null };
      });
    // Pela diferença, os que já estão na build vão para o fim.
    if (sort === "delta") rows.sort((a, b) => Number(exclude.has(a.item.id)) - Number(exclude.has(b.item.id)) || (b.delta ?? -Infinity) - (a.delta ?? -Infinity));
    return rows;
  });

  const tone = (d: number | null) => (d == null ? "muted" : d >= 1 ? "up" : d <= -1 ? "down" : "muted");
  const sectionName = (k: SectionKey) => (k === "situational" ? t("builds.mine.situational") : t(`builds.${k}`));

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape") onclose();
  }
</script>

<div class="picker" role="dialog" aria-label={t("builds.mine.addTo", { section: sectionName(section) })}>
  <div class="bar">
    <b>{t("builds.mine.addTo", { section: sectionName(section) })}</b>
    <input type="search" placeholder={t("builds.mine.searchItem")} aria-label={t("builds.mine.searchItem")} bind:value={query} bind:this={input} {onkeydown} />
    <div class="lc-seg">
      <button class:on={slot === "all"} onclick={() => (slot = "all")}>{t("builds.mine.all")}</button>
      <button class:on={slot === "weapon"} onclick={() => (slot = "weapon")}><span class="dot weapon"></span>{t("builds.mine.weapon")}</button>
      <button class:on={slot === "vitality"} onclick={() => (slot = "vitality")}><span class="dot vitality"></span>{t("builds.mine.vitality")}</button>
      <button class:on={slot === "spirit"} onclick={() => (slot = "spirit")}><span class="dot spirit"></span>{t("builds.mine.spirit")}</button>
    </div>
    <div class="lc-seg">
      <button class:on={sort === "shop"} onclick={() => (sort = "shop")}>{t("builds.mine.sortShop")}</button>
      <button class:on={sort === "delta"} onclick={() => (sort = "delta")} disabled={!mine.view?.bases}>{t("builds.mine.sortDelta")}</button>
    </div>
    <button class="link close" onclick={onclose} aria-label={t("builds.close")} title={t("builds.close")}>✕</button>
  </div>
  {#if full}<p class="muted">{t("builds.mine.sectionFull", { max: 16 })}</p>{/if}
  {#if !builds.items.length}
    <p class="muted">{t("common.loading")}</p>
  {:else if !list.length}
    <p class="muted">{t("builds.mine.noItem")}</p>
  {/if}
  <div class="grid">
    {#each list as r (r.item.id)}
      {@const taken = exclude.has(r.item.id)}
      {@const note = taken
        ? t("builds.mine.inBuild")
        : r.hit
          ? t("builds.mine.itemStats", { wr: pct(r.hit[1].wr), phase: t(`builds.${r.hit[0]}`), pick: pct(r.hit[1].pick), delta: r.delta == null ? "—" : pts(r.delta, 1) })
          : t("builds.mine.noSample")}
      <button class="item" disabled={taken || full} onclick={() => onpick(r.item.id)} aria-label={`${r.item.name}. ${note}`}>
        <ItemIcon item={r.item} id={r.item.id} {note} size={32} />
        <span class="delta {tone(r.delta)}">{r.delta == null ? "—" : pts(r.delta, 1)}</span>
      </button>
    {/each}
  </div>
</div>

<style>
  .picker { margin-top: 10px; padding: 8px 10px; border: 1px solid var(--gold); border-radius: var(--r-sm); background: var(--panel-2); }
  .bar { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; margin-bottom: 8px; }
  .bar input { width: 180px; }
  .close { margin-inline-start: auto; padding: 0 4px; }
  .dot { display: inline-block; width: 8px; height: 8px; border-radius: 50%; margin-inline-end: 4px; vertical-align: middle; }
  .dot.weapon { background: var(--physical); }
  .dot.vitality { background: var(--mixed); }
  .dot.spirit { background: var(--magic); }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(46px, 1fr)); gap: 4px; max-height: 220px; overflow-y: auto; }
  .item { display: grid; justify-items: center; gap: 2px; padding: 3px 2px; background: transparent; }
  .item:disabled { opacity: 0.35; }
  .delta { font-size: var(--t-2xs); font-variant-numeric: tabular-nums; }
  p { margin: 0 0 6px; }
</style>
