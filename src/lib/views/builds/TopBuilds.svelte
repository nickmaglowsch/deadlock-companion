<script lang="ts">
  // Builds do alto elo (à moda do mod "Better Builds"): as builds publicadas que os jogadores das partidas
  // de elo mais alto mais usaram (`top_builds.rs`), com o WR delas nessas partidas. Sempre do modo normal
  // (o deadlock-api não separa o Street Brawl aqui); a tela diz isso. O nome é texto do autor: só texto.
  import { app } from "$lib/app.svelte";
  import { pct, winRate } from "$lib/api";
  import { t } from "$lib/i18n/index.svelte";
  import { builds } from "$lib/builds/state.svelte";
  import { buildsApi, type TopBuilds } from "$lib/builds/api";
  import ItemIcon from "./ItemIcon.svelte";
  import CopyButton from "./CopyButton.svelte";
  import SaveMine from "./SaveMine.svelte";

  let data = $state.raw<TopBuilds | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let ticket = 0;

  async function load(heroId: number) {
    const my = ++ticket;
    loading = true;
    error = null;
    if (data?.heroId !== heroId) data = null;
    try {
      const d = await buildsApi.topBuilds(heroId);
      if (my === ticket) data = d;
    } catch (e) {
      if (my === ticket) error = String(e);
    } finally {
      if (my === ticket) loading = false;
    }
  }

  $effect(() => {
    const id = builds.heroId;
    void app.status?.locale;
    if (id != null) void load(id);
  });

  const rank = $derived(data ? (app.ranks.find((r) => r.tier === data!.tier)?.name ?? `#${data.tier}`) : "");
  const brawl = $derived(app.settings?.gameMode === "street_brawl");
</script>

<section class="lc-card top">
  <div class="lc-label">{t("builds.top")}</div>
  <small class="muted">
    {#if data}{t("builds.topHint", { rank, days: data.days })}{:else}{t("builds.topHintShort")}{/if}
    <span class="note" title={t("heroes.badgeHint")}>ⓘ</span>
    {#if brawl}<br />{t("builds.topNormalOnly")}{/if}
  </small>
  {#if error}
    <p class="muted">{t("builds.topError")} <button class="link" onclick={() => builds.heroId != null && load(builds.heroId)}>{t("common.retry")}</button></p>
  {:else if loading && !data}
    <p class="muted">{t("common.loading")}</p>
  {:else if data && !data.builds.length}
    <p class="muted">{t("builds.noTop")}</p>
  {/if}
  {#if data}
    <ul>
      {#each data.builds as b (b.id)}
        {@const wr = winRate(b.wins, b.matches)}
        <li>
          <div class="info">
            <div class="name" dir="auto" title={b.name}>{b.name}</div>
            <div class="meta muted">
              <span class:up={wr >= 52} class:down={wr < 48}>{t("builds.topWr", { wr: pct(wr) })}</span>
              <span>· {t("builds.topMatches", { n: b.matches })}</span>
              <span title={t("builds.topPlayersHint")}>· {t("builds.topPlayers", { n: b.players })}</span>
            </div>
            <div class="items">
              {#each b.items.slice(0, 8) as id (id)}<ItemIcon item={builds.itemById.get(id)} {id} size={22} />{/each}
            </div>
          </div>
          <div class="btns">
            {#if b.items.length}<SaveMine source={{ kind: "community", id: b.id }} name={b.name} compact />{/if}
            {#if b.code}<CopyButton code={b.code} id={`top:${b.id}`} />{/if}
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .top { padding: 10px 12px; }
  small { display: block; font-size: var(--t-2xs); margin-top: 2px; }
  .note { cursor: help; }
  ul { list-style: none; margin: 8px 0 0; padding: 0; }
  li { display: flex; align-items: center; gap: 8px; padding: 6px 0; border-top: 1px solid color-mix(in srgb, var(--line) 60%, transparent); }
  .info { flex: 1; min-width: 0; display: grid; gap: 3px; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; unicode-bidi: plaintext; }
  .meta { display: flex; flex-wrap: wrap; gap: 4px; font-size: var(--t-2xs); }
  .items { display: flex; gap: 2px; }
  .btns { display: grid; gap: 4px; flex: none; }
  p { margin: 6px 0 0; }
</style>
