<script lang="ts">
  // Elo atual e onde ele fica entre os jogadores ranqueados (`/v1/players/rank/distribution`).
  import { pct } from "$lib/api";
  import { t } from "$lib/i18n/index.svelte";
  import type { Overview } from "$lib/profile/api";
  import { rankOf, tierColor, tierName } from "./rank";

  let { data }: { data: Overview } = $props();

  const rank = $derived(data.badge ? rankOf(data.badge) : null);
  const p = $derived(data.percentile);
  const peak = $derived(Math.max(1, ...(p?.tiers ?? [])));
</script>

<section class="lc-card card">
  <div class="lc-label">{t("profile.contextTitle")}</div>
  <div class="row">
    {#if rank}
      {#if rank.image}<img src={rank.image} alt="" />{/if}
      <div class="who">
        <b class="lc-head" style:color={rank.color}>{rank.label}</b>
        {#if p}
          <span class="top">{t("profile.top", { pct: pct(p.top) })}</span>
          <span class="muted">{t("profile.percentile", { pct: pct(p.below) })}</span>
        {/if}
      </div>
      {#if p}
        <svg class="dist" viewBox="0 0 240 64" role="img" aria-label={t("profile.percentile", { pct: pct(p.below) })}>
          {#each p.tiers as count, tier (tier)}
            {#if tier > 0}
              {@const h = Math.max(1, (54 * count) / peak)}
              <rect x={(tier - 1) * 22 + 1} y={56 - h} width="18" height={h} rx="2"
                fill={tierColor(tier)} opacity={tier === rank.tier ? 1 : 0.35}>
                <title>{tierName(tier)}</title>
              </rect>
            {/if}
          {/each}
          <rect x={(rank.tier - 1) * 22 + 1} y="59" width="18" height="3" rx="1.5" fill="var(--text)" />
        </svg>
      {/if}
    {:else}
      <span class="muted">{t("profile.contextNone")}</span>
    {/if}
  </div>
  {#if p}<p class="muted note">{t("profile.contextScope")}</p>{/if}
</section>

<style>
  .card { padding: 12px 14px; }
  .row { display: flex; align-items: center; gap: 14px; margin-top: 6px; }
  img { width: 56px; height: 56px; object-fit: contain; }
  .who { display: grid; gap: 2px; }
  .who b { font-size: var(--t-xl); }
  .top { font-weight: 600; }
  .dist { margin-inline-start: auto; width: 240px; height: 64px; }
  .note { margin: 6px 0 0; font-size: var(--t-2xs); }
</style>
