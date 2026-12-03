<script lang="ts">
  // Heróis no elo e no período das configurações: WR, partidas e médias (deadlock-api, `hero-stats`).
  // Base da tier list e da tela do herói (F2/F3).
  import { onMount } from "svelte";
  import { app } from "$lib/app.svelte";
  import { fixed, num, pct, winRate } from "$lib/api";
  import { lower, t } from "$lib/i18n/index.svelte";

  type Key = "name" | "wr" | "matches" | "kda" | "souls";
  let sort = $state<Key>("wr");
  let desc = $state(true);
  let filter = $state("");

  onMount(() => {
    if (!app.stats) void app.loadStats();
  });

  const total = $derived((app.stats ?? []).reduce((s, r) => s + r.matches, 0));

  const rows = $derived.by(() => {
    const f = lower(filter.trim());
    const list = (app.stats ?? []).flatMap((s) => {
      const hero = app.heroById.get(s.heroId);
      if (!hero || (f && !lower(hero.name).includes(f))) return [];
      return [{
        hero,
        wr: winRate(s.wins, s.matches),
        matches: s.matches,
        // Cada partida tem 12 jogadores, 6 por time: a escolha é a fração de partidas com o herói.
        pick: total ? (100 * 12 * s.matches) / total : 0,
        kda: (s.totalKills + s.totalAssists) / Math.max(1, s.totalDeaths),
        souls: s.totalNetWorth / Math.max(1, s.matches),
      }];
    });
    const dir = desc ? -1 : 1;
    return list.sort((a, b) => (sort === "name" ? a.hero.name.localeCompare(b.hero.name) : a[sort] - b[sort]) * dir);
  });

  function by(k: Key) {
    if (sort === k) desc = !desc;
    else {
      sort = k;
      desc = k !== "name";
    }
  }

  const tierName = $derived(app.ranks.find((r) => r.tier === app.settings?.rankTier)?.name ?? "");
</script>

<div class="head">
  <input type="search" placeholder={t("heroes.search")} bind:value={filter} />
  <span class="muted">{t("heroes.scope", { tier: tierName, days: app.settings?.days ?? 0 })}</span>
  <span class="muted note" title={t("heroes.badgeHint")}>ⓘ</span>
</div>

{#if app.statsError}
  <p class="down">{t("common.error", { error: app.statsError })} <button class="link" onclick={() => app.loadStats()}>{t("common.retry")}</button></p>
{:else if !app.stats}
  <p class="muted">{t("common.loading")}</p>
{:else}
  <table class="lc-card">
    <thead>
      <tr>
        <th><button class="link" onclick={() => by("name")}>{t("heroes.hero")}</button></th>
        <th><button class="link" onclick={() => by("wr")}>{t("heroes.wr")}</button></th>
        <th>{t("heroes.pick")}</th>
        <th><button class="link" onclick={() => by("matches")}>{t("heroes.matches")}</button></th>
        <th><button class="link" onclick={() => by("kda")}>{t("heroes.kda")}</button></th>
        <th><button class="link" onclick={() => by("souls")}>{t("heroes.souls")}</button></th>
      </tr>
    </thead>
    <tbody>
      {#each rows as r (r.hero.id)}
        <tr>
          <td class="hero">{#if r.hero.icon}<img src={r.hero.icon} alt="" />{/if}{r.hero.name}</td>
          <td class:up={r.wr >= 51} class:down={r.wr <= 49}>{pct(r.wr)}</td>
          <td class="muted">{pct(r.pick)}</td>
          <td class="muted">{num(r.matches)}</td>
          <td>{fixed(r.kda, 2)}</td>
          <td class="muted">{num(Math.round(r.souls))}</td>
        </tr>
      {/each}
    </tbody>
  </table>
{/if}

<style>
  .head { display: flex; align-items: center; gap: 12px; margin-bottom: 10px; }
  .head input { width: 220px; }
  .note { cursor: help; }
  table { width: 100%; border-collapse: collapse; }
  th { text-align: start; padding: 8px 10px; font-size: var(--t-xs); border-bottom: 1px solid var(--line); }
  th .link { padding: 0; font-weight: 600; }
  td { padding: 5px 10px; border-bottom: 1px solid color-mix(in srgb, var(--line) 50%, transparent); }
  .hero { display: flex; align-items: center; gap: 8px; font-weight: 600; }
  .hero img { width: 26px; height: 26px; border-radius: 50%; object-fit: cover; }
</style>
