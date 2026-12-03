<script lang="ts">
  // Itens: as suas compras na ordem, com o minuto (as melhorias de habilidade ficam de fora).
  import { app } from "$lib/app.svelte";
  import { num } from "$lib/api";
  import { t } from "$lib/i18n/index.svelte";
  import type { MatchData, MatchPlayer } from "$lib/match/api";
  import { clock, phaseOf, PHASES } from "$lib/match/calc";
  import { matchView } from "$lib/match/state.svelte";

  let { data, me }: { data: MatchData; me: MatchPlayer } = $props();

  $effect(() => {
    void app.status?.locale;
    void matchView.loadItems();
  });

  const buys = $derived(
    me.items
      .filter((b) => matchView.items.has(b.id))
      .sort((a, b) => a.t - b.t)
      .map((b) => ({ ...b, item: matchView.items.get(b.id)! })),
  );
  const spent = $derived(buys.reduce((s, b) => s + b.item.cost, 0));
  const groups = $derived(PHASES.map((phase) => ({ phase, buys: buys.filter((b) => phaseOf(b.t) === phase) })).filter((g) => g.buys.length));
</script>

<section class="lc-card">
  <div class="title">
    <span class="lc-label">{t("match.items.title")}</span>
    {#if buys.length}<span class="muted">{t("match.items.spent", { souls: num(spent) })} · {clock(data.durationS)}</span>{/if}
  </div>
  {#if !matchView.items.size}
    <p class="muted">{t("common.loading")}</p>
  {:else if !buys.length}
    <p class="muted">{t("match.items.none")}</p>
  {:else}
    {#each groups as g (g.phase)}
      <div class="phase">
        <div class="lc-label">{t(`match.phase.${g.phase}`)}</div>
        <div class="row">
          {#each g.buys as b, i (i)}
            <div class="item {b.item.slot}" class:sold={b.sold != null} title={b.sold != null ? t("match.items.sold", { time: clock(b.sold) }) : b.item.name}>
              {#if b.item.icon}<img src={b.item.icon} alt="" />{:else}<span class="ph"></span>{/if}
              <span class="name">{b.item.name}</span>
              <span class="muted when">{clock(b.t)}{#if b.sold != null} · {t("match.items.sold", { time: clock(b.sold) })}{/if}</span>
            </div>
          {/each}
        </div>
      </div>
    {/each}
  {/if}
</section>

<style>
  section { padding: 12px 14px; }
  .title { display: flex; align-items: baseline; gap: 10px; margin-bottom: 8px; }
  .title .muted { margin-inline-start: auto; font-size: var(--t-sm); }
  .phase + .phase { margin-top: 12px; }
  .row { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 6px; }
  .item { display: grid; justify-items: center; gap: 2px; width: 92px; padding: 6px 4px; border-radius: var(--r-sm); background: var(--panel-2); border-top: 3px solid var(--line); text-align: center; }
  .item.weapon { border-top-color: #d08a3a; }
  .item.vitality { border-top-color: #6fbf4a; }
  .item.spirit { border-top-color: #a46fe0; }
  .item.sold { opacity: 0.55; }
  .item img, .ph { width: 40px; height: 40px; object-fit: contain; }
  .name { font-size: var(--t-xs); font-weight: 600; line-height: 1.2; }
  .when { font-size: var(--t-2xs); }
</style>
