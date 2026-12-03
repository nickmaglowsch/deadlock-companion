<script lang="ts">
  // Itens por fase (minuto da compra): WR ou WPA, escolha e compras, com custo e cor do tipo.
  import { num, pct } from "$lib/api";
  import { fixed, pts, t } from "$lib/i18n/index.svelte";
  import { builds } from "$lib/builds/state.svelte";
  import type { ItemRow, PhaseKey } from "$lib/builds/api";
  import ItemIcon from "./ItemIcon.svelte";

  type Key = "metric" | "pick" | "matches" | "cost";
  let phaseKey = $state<PhaseKey>("early");
  let sort = $state<Key>("metric");

  const phase = $derived(builds.data?.phases.find((p) => p.key === phaseKey) ?? null);
  // WR médio da fase (ponderado pelas compras): a cor do WR de cada item é relativa a ele.
  const avg = $derived.by(() => {
    const items = phase?.items ?? [];
    const m = items.reduce((s, r) => s + r.matches, 0);
    return m ? (100 * items.reduce((s, r) => s + r.wins, 0)) / m : 50;
  });

  const value = (r: ItemRow, k: Key): number => {
    if (k === "pick") return r.pick;
    if (k === "matches") return r.matches;
    if (k === "cost") return builds.itemById.get(r.id)?.cost ?? 0;
    return builds.metric === "wr" ? r.wr : (r.wpa?.value ?? -Infinity);
  };
  const rows = $derived([...(phase?.items ?? [])].sort((a, b) => value(b, sort) - value(a, sort)));

  const range = (from: number, to: number | null) => (to == null ? t("builds.rangeFrom", { from }) : t("builds.range", { from, to }));
</script>

<section class="lc-card phases">
  <div class="head">
    <span class="lc-label">{t("builds.phaseItems")}</span>
    <div class="lc-seg" role="tablist">
      {#each builds.data?.phases ?? [] as p (p.key)}
        <button role="tab" aria-selected={p.key === phaseKey} class:on={p.key === phaseKey} onclick={() => (phaseKey = p.key)}>
          {t(`builds.${p.key}`)} <small>{range(p.fromMin, p.toMin)}</small>
        </button>
      {/each}
    </div>
  </div>
  {#if !rows.length}
    <p class="muted">{t("builds.noItems")}</p>
  {:else}
    <table>
      <thead>
        <tr>
          <th>{t("builds.item")}</th>
          <th><button class="link" class:on={sort === "cost"} onclick={() => (sort = "cost")}>{t("builds.cost")}</button></th>
          <th><button class="link" class:on={sort === "metric"} onclick={() => (sort = "metric")}>{builds.metric === "wr" ? t("builds.wr") : t("builds.wpa")}</button></th>
          <th><button class="link" class:on={sort === "pick"} onclick={() => (sort = "pick")}>{t("builds.pick")}</button></th>
          <th><button class="link" class:on={sort === "matches"} onclick={() => (sort = "matches")}>{t("builds.purchases")}</button></th>
        </tr>
      </thead>
      <tbody>
        {#each rows as r (r.id)}
          {@const item = builds.itemById.get(r.id)}
          <tr>
            <td class="name"><ItemIcon {item} id={r.id} size={26} /><span>{item?.name ?? `#${r.id}`}</span></td>
            <td class="muted">{item ? num(item.cost) : "—"}</td>
            {#if builds.metric === "wr"}
              <td class:up={r.wr >= avg + 2} class:down={r.wr <= avg - 2}>{pct(r.wr)}</td>
            {:else if r.wpa}
              <td class:up={r.wpa.low > 0} class:down={r.wpa.high < 0} class:muted={r.wpa.low <= 0 && r.wpa.high >= 0}
                title={t("builds.wpaInterval", { low: pts(r.wpa.low, 1), high: pts(r.wpa.high, 1) })}>{pts(r.wpa.value, 1)}</td>
            {:else}
              <td class="muted">—</td>
            {/if}
            <td class="muted">{pct(r.pick)}</td>
            <td class="muted">{num(r.matches)}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    <p class="muted note">{t("builds.sampleNote")} {builds.metric === "wpa" ? t("builds.wpaNote") : t("builds.wrNote", { avg: fixed(avg, 1) })}</p>
  {/if}
</section>

<style>
  .phases { padding: 10px 12px; min-width: 0; }
  .head { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; margin-bottom: 8px; }
  .head small { font-weight: 400; opacity: 0.75; }
  table { width: 100%; border-collapse: collapse; }
  th { text-align: start; padding: 4px 6px; font-size: var(--t-xs); border-bottom: 1px solid var(--line); white-space: nowrap; }
  th .link { padding: 0; font-weight: 600; color: var(--muted); }
  th .link.on { color: var(--gold); }
  td { padding: 3px 6px; border-bottom: 1px solid color-mix(in srgb, var(--line) 50%, transparent); white-space: nowrap; }
  .name { display: flex; align-items: center; gap: 8px; white-space: normal; }
  .note { margin: 8px 0 0; font-size: var(--t-2xs); }
  p { margin: 0; }
</style>
