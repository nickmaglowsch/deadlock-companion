<script lang="ts">
  // Tela inicial: o seu elo e as suas últimas partidas (conta da Steam aberta, pelo deadlock-api).
  import { app, splitBadge } from "$lib/app.svelte";
  import { num, won, type MatchRow } from "$lib/api";
  import { i18n, t } from "$lib/i18n/index.svelte";
  import { matchView } from "$lib/match/state.svelte";

  const rank = $derived.by(() => {
    const r = app.player?.rank;
    if (!r || !r.badge) return null;
    const { tier, division } = splitBadge(r.badge);
    return { tier, division, info: app.ranks.find((x) => x.tier === tier) ?? null };
  });

  const matches = $derived(app.player?.matches ?? []);
  const wins = $derived(matches.filter(won).length);

  const minutes = (s: number) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
  const when = (unix: number) => new Date(unix * 1000).toLocaleString(i18n.tag, { dateStyle: "short", timeStyle: "short" });
  const kda = (m: MatchRow) => `${m.player_kills}/${m.player_deaths}/${m.player_assists}`;
</script>

{#if app.status && app.status.accountId == null}
  <section class="lc-card empty">
    <h2>{t("home.noAccountTitle")}</h2>
    <p class="muted">{t("home.noAccountText")}</p>
  </section>
{:else}
  <section class="lc-card rank">
    {#if rank?.info}
      <img src={rank.info.images.small_webp ?? rank.info.images.small} alt="" />
      <div>
        <div class="lc-label">{t("home.rank")}</div>
        <b class="lc-head" style:color={rank.info.color}>{rank.info.name} {rank.division}</b>
      </div>
    {:else}
      <div>
        <div class="lc-label">{t("home.rank")}</div>
        <b class="muted">{app.playerLoading ? t("common.loading") : t("home.unranked")}</b>
      </div>
    {/if}
    {#if matches.length}
      <div class="lc-stats summary">
        <div><b>{matches.length}</b><span>{t("home.games")}</span></div>
        <div><b class:up={wins * 2 > matches.length} class:down={wins * 2 < matches.length}>{wins}–{matches.length - wins}</b><span>{t("home.record")}</span></div>
      </div>
    {/if}
    <button class="refresh" onclick={() => app.loadPlayer()} disabled={app.playerLoading}>{t("common.refresh")}</button>
  </section>

  {#if app.playerError}
    <p class="down">{t("common.error", { error: app.playerError })}</p>
  {/if}

  <section class="lc-card list">
    <div class="lc-label">{t("home.recent")}</div>
    {#if !matches.length && !app.playerLoading}
      <p class="muted">{t("home.noMatches")}</p>
    {/if}
    {#each matches as m (m.match_id)}
      {@const hero = app.heroById.get(m.hero_id)}
      <button type="button" class="row" class:win={won(m)} class:loss={!won(m)} onclick={() => matchView.open(m.match_id)} title={t("match.open")}>
        {#if hero?.icon}<img src={hero.icon} alt="" />{:else}<span class="ph"></span>{/if}
        <span class="hero">{hero?.name ?? `#${m.hero_id}`}</span>
        <span class="result">{won(m) ? t("home.win") : t("home.loss")}</span>
        <span class="kda">{kda(m)}</span>
        <span class="muted">{num(m.net_worth)} {t("home.souls")}</span>
        <span class="muted">{minutes(m.match_duration_s)}</span>
        <span class="muted when">{when(m.start_time)}</span>
      </button>
    {/each}
  </section>
{/if}

<style>
  section { padding: 12px 14px; margin-bottom: 12px; }
  .empty h2 { margin: 0 0 6px; font-size: var(--t-lg); }
  .rank { display: flex; align-items: center; gap: 14px; }
  .rank img { width: 56px; height: 56px; object-fit: contain; }
  .rank b { font-size: var(--t-xl); }
  .summary { margin-inline-start: auto; min-width: 200px; }
  .refresh { margin-inline-start: 8px; }
  .list { display: grid; gap: 4px; }
  .row { display: grid; grid-template-columns: 28px 1.4fr 0.8fr 0.9fr 1fr 0.6fr 1.2fr; align-items: center; gap: 10px; padding: 4px 6px; border-radius: var(--r-sm); border-inline-start: 3px solid transparent; }
  button.row { width: 100%; text-align: start; color: inherit; background: none; border: none; border-inline-start: 3px solid transparent; }
  button.row:hover { background: var(--panel-2); }
  .row.win { border-inline-start-color: var(--good); }
  .row.loss { border-inline-start-color: var(--bad); }
  .row img, .ph { width: 28px; height: 28px; border-radius: 50%; object-fit: cover; background: var(--panel-2); }
  .row.win .result { color: var(--good); }
  .row.loss .result { color: var(--bad); }
  .hero { font-weight: 600; }
  .when { text-align: end; font-size: var(--t-xs); }
</style>
