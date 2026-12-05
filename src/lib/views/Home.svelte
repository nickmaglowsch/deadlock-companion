<script lang="ts">
  // Tela inicial: o seu elo e as suas últimas partidas (conta da Steam aberta, pelo deadlock-api), na fila
  // escolhida (todas, ranqueadas, casuais ou Street Brawl); o V–D e o WR são das partidas da lista (lista
  // vazia: sem resumo, e o texto diz se o vazio é da fila ou da conta, `emptyText`).
  import { app } from "$lib/app.svelte";
  import { api, num, pct, winRate, won, type MatchRow } from "$lib/api";
  import { i18n, t } from "$lib/i18n/index.svelte";
  import { matchView } from "$lib/match/state.svelte";
  import { emptyText, inQueue, queue, queueOf } from "$lib/queue/queue";
  import { rankOf } from "./profile/rank";
  import QueueSwitch from "./parts/QueueSwitch.svelte";

  /** Partidas mostradas (o backend manda mais, para o filtro ter de onde tirar). */
  const SHOW = 50;
  /** Prioridade do deadlock-api (Patreon): lá a conta ganha o convite de amizade de um bot e o histórico ao vivo. */
  const PATRON = "https://deadlock-api.com/patron";
  /** Ferramenta de ingestão (grátis, de código aberto): envia cada partida nova assim que o jogo a carrega. */
  const INGEST = "https://deadlock-api.com/ingest-cache";

  const rank = $derived(app.player?.rank?.badge ? rankOf(app.player.rank.badge) : null);

  const matches = $derived((app.player?.matches ?? []).filter((m) => inQueue(m, queue())).slice(0, SHOW));
  const wins = $derived(matches.filter(won).length);
  const tag = (m: MatchRow) => {
    const q = queueOf(m);
    return q ? t(`queue.tag.${q}`) : t("queue.tag.other");
  };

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
    {#if rank}
      {#if rank.image}<img src={rank.image} alt="" />{/if}
      <div>
        <div class="lc-label">{t("home.rank")}</div>
        <b class="lc-head" style:color={rank.color}>{rank.label}</b>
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
        <div><b class:up={wins * 2 > matches.length} class:down={wins * 2 < matches.length}>{pct(winRate(wins, matches.length))}</b><span>{t("home.winRate")}</span></div>
      </div>
    {/if}
    <button class="refresh" onclick={() => app.loadPlayer(true)} disabled={app.playerLoading} title={t("home.refreshHint")}>
      {app.playerLoading ? t("common.loading") : t("common.refresh")}
    </button>
  </section>

  {#if app.playerError}
    <p class="down">{t("common.error", { error: app.playerError })}</p>
  {/if}

  <!-- Por que a partida nova demora (issue #19): só quem é amigo de um bot do deadlock-api tem o histórico lido
       ao vivo da Steam. O app só explica e abre as páginas; não fala com a Steam nem com o bot. -->
  <details class="lc-card slow">
    <summary>{t("home.slowTitle")}</summary>
    <p class="muted">{t("home.slowText")}</p>
    <div class="slow-links">
      <button onclick={() => api.openUrl(PATRON)}>{t("home.slowPatron")}</button>
      <button onclick={() => api.openUrl(INGEST)}>{t("home.slowIngest")}</button>
    </div>
  </details>

  <section class="lc-card list">
    <div class="list-head">
      <div class="lc-label">{t("home.recent")}</div>
      <QueueSwitch />
    </div>
    {#if !matches.length && !app.playerLoading}
      <p class="muted">{emptyText(queue(), "home.noMatches")}</p>
    {/if}
    {#each matches as m (m.match_id)}
      {@const hero = app.heroById.get(m.hero_id)}
      <button type="button" class="row" class:win={won(m)} class:loss={!won(m)} onclick={() => matchView.open(m.match_id)} title={t("match.open")}>
        {#if hero?.icon}<img src={hero.icon} alt="" />{:else}<span class="ph"></span>{/if}
        <span class="hero">{hero?.name ?? `#${m.hero_id}`}</span>
        <span class="result">{won(m) ? t("home.win") : t("home.loss")}</span>
        <span class="tag" class:ranked={queueOf(m) === "ranked"}>{tag(m)}</span>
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
  .summary { margin-inline-start: auto; min-width: 280px; }
  .refresh { margin-inline-start: 8px; }
  .slow { padding: 8px 14px; }
  .slow summary { cursor: pointer; color: var(--gold); font-size: var(--t-sm); }
  .slow p { margin: 8px 0; font-size: var(--t-sm); }
  .slow-links { display: flex; gap: 8px; flex-wrap: wrap; }
  .list { display: grid; gap: 4px; }
  .list-head { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; margin-bottom: 4px; }
  .row { display: grid; grid-template-columns: 28px 1.4fr 0.8fr 0.8fr 0.9fr 1fr 0.6fr 1.2fr; align-items: center; gap: 10px; padding: 4px 6px; border-radius: var(--r-sm); border-inline-start: 3px solid transparent; }
  button.row { width: 100%; text-align: start; color: inherit; background: none; border: none; border-inline-start: 3px solid transparent; }
  button.row:hover { background: var(--panel-2); }
  .row.win { border-inline-start-color: var(--good); }
  .row.loss { border-inline-start-color: var(--bad); }
  .row img, .ph { width: 28px; height: 28px; border-radius: 50%; object-fit: cover; background: var(--panel-2); }
  .row.win .result { color: var(--good); }
  .row.loss .result { color: var(--bad); }
  .hero { font-weight: 600; }
  .tag { justify-self: start; padding: 1px 6px; border: 1px solid var(--line); border-radius: var(--r-pill); font-size: var(--t-2xs); color: var(--muted); }
  .tag.ranked { color: var(--gold); border-color: var(--gold-dim); }
  .when { text-align: end; font-size: var(--t-xs); }
</style>
