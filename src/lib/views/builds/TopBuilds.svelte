<script lang="ts">
  // Builds do alto elo (à moda do mod "Better Builds", `top_builds.rs`), com duas fontes, lembradas nas
  // configurações (`topSource`, `topRegion`):
  // - estatística (padrão): as builds publicadas que os jogadores das partidas de elo mais alto mais usaram,
  //   com o WR delas nessas partidas;
  // - jogadores do topo: as que os primeiros do leaderboard do herói na região usaram e as que publicaram
  //   (o critério da aba "High Elo" do mod). Do autor, só o lugar no leaderboard; nenhum nome.
  // Sempre do modo normal (o deadlock-api não separa o Street Brawl aqui); a tela diz isso. O nome da build
  // é texto do autor: só texto.
  import { app } from "$lib/app.svelte";
  import { pct, winRate } from "$lib/api";
  import { t } from "$lib/i18n/index.svelte";
  import { builds } from "$lib/builds/state.svelte";
  import { buildsApi, TOP_REGIONS, TOP_SOURCES, type TopBuilds, type TopRegion, type TopSource } from "$lib/builds/api";
  import ItemIcon from "./ItemIcon.svelte";
  import CopyButton from "./CopyButton.svelte";
  import SaveMine from "./SaveMine.svelte";

  let data = $state.raw<TopBuilds | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let ticket = 0;

  const source = $derived<TopSource>(app.settings?.topSource ?? "stats");
  const region = $derived<TopRegion>(app.settings?.topRegion ?? "europe");
  // Só depois das configurações (a fonte escolhida); salvar outra configuração não recarrega o cartão.
  const ready = $derived(app.settings != null);

  async function load(heroId: number, src: TopSource, reg: TopRegion) {
    const my = ++ticket;
    loading = true;
    error = null;
    if (data?.heroId !== heroId || data.source !== src || (src === "leaders" && data.region !== reg)) data = null;
    try {
      const d = await buildsApi.topBuilds(heroId, src, reg);
      if (my === ticket) data = d;
    } catch (e) {
      if (my === ticket) error = String(e);
    } finally {
      if (my === ticket) loading = false;
    }
  }

  const reload = () => builds.heroId != null && load(builds.heroId, source, region);

  $effect(() => {
    const id = builds.heroId;
    const [src, reg] = [source, region];
    void app.status?.locale;
    if (id != null && ready) void load(id, src, reg);
  });

  function setSource(s: TopSource) {
    if (app.settings && s !== source) void app.save({ ...app.settings, topSource: s });
  }
  function setRegion(r: TopRegion) {
    if (app.settings && r !== region) void app.save({ ...app.settings, topRegion: r });
  }

  const rank = $derived(data ? (app.ranks.find((r) => r.tier === data!.tier)?.name ?? `#${data.tier}`) : "");
  const brawl = $derived(app.settings?.gameMode === "street_brawl");
  const leaders = $derived(source === "leaders");
</script>

<section class="lc-card top">
  <div class="head">
    <div class="lc-label">{t("builds.top")}</div>
    <div class="lc-seg" role="group" aria-label={t("builds.topSourceLabel")}>
      {#each TOP_SOURCES as s (s)}
        <button class:on={source === s} aria-pressed={source === s} disabled={!app.settings} title={t(`builds.topSourceHint.${s}`)} onclick={() => setSource(s)}>{t(`builds.topSource.${s}`)}</button>
      {/each}
    </div>
  </div>
  {#if leaders}
    <label class="region">
      <span class="muted">{t("builds.topRegion")}</span>
      <select value={region} disabled={!app.settings} onchange={(e) => setRegion(e.currentTarget.value as TopRegion)}>
        {#each TOP_REGIONS as r (r)}<option value={r}>{t(`builds.region.${r}`)}</option>{/each}
      </select>
    </label>
  {/if}
  <small class="muted">
    {#if leaders}
      {#if data?.source === "leaders"}{t("builds.topLeadersHint", { n: data.leaders, days: data.days })}{:else}{t("builds.topLeadersHintShort")}{/if}
    {:else}
      {#if data?.source === "stats"}{t("builds.topHint", { rank, days: data.days })}{:else}{t("builds.topHintShort")}{/if}
      <span class="note" title={t("heroes.badgeHint")}>ⓘ</span>
    {/if}
    {#if brawl}<br />{t("builds.topNormalOnly")}{/if}
  </small>
  {#if error}
    <p class="muted">{t("builds.topError")} <button class="link" onclick={reload}>{t("common.retry")}</button></p>
  {:else if loading && !data}
    <p class="muted">{t("common.loading")}</p>
  {:else if data && !data.builds.length}
    <p class="muted">{t(data.source === "leaders" ? "builds.noTopLeaders" : "builds.noTop")}</p>
  {/if}
  {#if data}
    <ul>
      {#each data.builds as b (b.id)}
        {@const wr = winRate(b.wins, b.matches)}
        <li>
          <div class="info">
            <div class="name" dir="auto" title={b.name}>{b.name}</div>
            <div class="meta muted">
              {#if b.matches > 0}
                <span class:up={wr >= 52} class:down={wr < 48}>{t("builds.topWr", { wr: pct(wr) })}</span>
                <span>· {t("builds.topMatches", { n: b.matches })}</span>
                <span title={t(data.source === "leaders" ? "builds.topLeaderPlayersHint" : "builds.topPlayersHint")}>· {t("builds.topPlayers", { n: b.players })}</span>
              {:else}
                <span>{t("builds.topAuthoredOnly")}</span>
              {/if}
              {#if b.authorRank != null}
                <span class="author" title={t("builds.topAuthorHint", { rank: b.authorRank })}>· {t("builds.topAuthor", { rank: b.authorRank })}</span>
              {/if}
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
  .head { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 6px; }
  .region { display: flex; align-items: center; gap: 6px; margin-top: 6px; font-size: var(--t-2xs); }
  small { display: block; font-size: var(--t-2xs); margin-top: 4px; }
  .note { cursor: help; }
  ul { list-style: none; margin: 8px 0 0; padding: 0; }
  li { display: flex; align-items: center; gap: 8px; padding: 6px 0; border-top: 1px solid color-mix(in srgb, var(--line) 60%, transparent); }
  .info { flex: 1; min-width: 0; display: grid; gap: 3px; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; unicode-bidi: plaintext; }
  .meta { display: flex; flex-wrap: wrap; gap: 4px; font-size: var(--t-2xs); }
  .author { color: var(--gold); cursor: help; }
  .items { display: flex; gap: 2px; }
  .btns { display: grid; gap: 4px; flex: none; }
  p { margin: 6px 0 0; }
</style>
