<script lang="ts">
  // Ordem de habilidades: uma linha por habilidade, uma coluna por ponto gasto (como no editor do jogo).
  import { num, pct, winRate } from "$lib/api";
  import { t } from "$lib/i18n/index.svelte";
  import { builds } from "$lib/builds/state.svelte";

  let which = $state<"common" | "best">("common");
  const orders = $derived(builds.data?.abilityOrders ?? { common: null, best: null });
  const path = $derived(orders[which] ?? orders.common ?? orders.best);
  const abilities = $derived(builds.data?.abilities ?? []);

  /** Para cada passo: a habilidade e se é o destravar (primeiro ponto nela). */
  const steps = $derived.by(() => {
    const seen = new Set<number>();
    return (path?.abilities ?? []).map((id) => {
      const unlock = !seen.has(id);
      seen.add(id);
      return { id, unlock };
    });
  });
</script>

<section class="lc-card abilities">
  <div class="head">
    <span class="lc-label">{t("builds.abilities")}</span>
    {#if orders.common && orders.best}
      <div class="lc-seg">
        <button class:on={which === "common"} onclick={() => (which = "common")}>{t("builds.common")}</button>
        <button class:on={which === "best"} onclick={() => (which = "best")}>{t("builds.best")}</button>
      </div>
    {/if}
  </div>
  {#if !path || !abilities.length}
    <p class="muted">{t("builds.noAbilities")}</p>
  {:else}
    <div class="grid" style:--n={steps.length}>
      {#each abilities as a (a.id)}
        <div class="ability" title={a.name}>
          {#if a.image}<img src={a.image} alt={a.name} />{:else}<span>{a.name.slice(0, 2)}</span>{/if}
        </div>
        {#each steps as s, i (i)}
          <div class="cell" class:on={s.id === a.id} class:unlock={s.id === a.id && s.unlock}>{s.id === a.id ? i + 1 : ""}</div>
        {/each}
      {/each}
    </div>
    <p class="muted stats">{t("builds.pathStats", { wr: pct(winRate(path.wins, path.matches)), n: num(path.matches) })}</p>
  {/if}
</section>

<style>
  .abilities { padding: 10px 12px; }
  .head { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin-bottom: 8px; }
  .grid { display: grid; grid-template-columns: 30px repeat(var(--n), minmax(0, 1fr)); gap: 3px; align-items: center; }
  .ability { width: 28px; height: 28px; display: grid; place-items: center; border-radius: 50%; background: var(--panel-2); border: 1px solid var(--line); overflow: hidden; }
  .ability img { width: 22px; height: 22px; object-fit: contain; }
  .ability span { font-size: var(--t-2xs); }
  .cell { height: 20px; display: grid; place-items: center; font-size: var(--t-2xs); border-radius: 2px; background: color-mix(in srgb, var(--line) 35%, transparent); }
  .cell.on { background: color-mix(in srgb, var(--gold) 70%, transparent); color: var(--on-accent, #000); font-weight: 700; }
  .cell.unlock { background: transparent; outline: 1px solid var(--gold); color: var(--gold); }
  .stats { margin: 8px 0 0; font-size: var(--t-xs); }
  p { margin: 0; }
</style>
