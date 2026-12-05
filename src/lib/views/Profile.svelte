<script lang="ts">
  // Perfil da conta da Steam aberta (`profile.rs`): onde você está, a evolução do elo, os seus heróis
  // contra o seu elo e você contra o próximo elo. Cada parte carrega sozinha (o deadlock-api responde
  // uma por vez); conta protegida (opt-out) mostra só a explicação.
  import { untrack } from "svelte";
  import { app } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { profileApi, type HeroesView, type Overview, type VsNext as VsData } from "$lib/profile/api";
  import HeroTable from "./profile/HeroTable.svelte";
  import RankCard from "./profile/RankCard.svelte";
  import RankChart from "./profile/RankChart.svelte";
  import VsNext from "./profile/VsNext.svelte";
  import { queue } from "$lib/queue/queue";

  type Part<T> = { data: T | null; loading: boolean; error: string | null };
  const part = <T,>(): Part<T> => ({ data: null, loading: false, error: null });

  let overview = $state<Part<Overview>>(part());
  let heroes = $state<Part<HeroesView>>(part());
  let vs = $state<Part<VsData>>(part());
  /** Cada carga tem um número: resposta de uma conta anterior não sobrescreve a atual. */
  let gen = 0;

  async function fill<T>(p: Part<T>, load: () => Promise<T | null>, g: number) {
    p.loading = true;
    p.error = null;
    try {
      const data = await load();
      if (g === gen) p.data = data;
    } catch (e) {
      if (g === gen) p.error = String(e);
    } finally {
      if (g === gen) p.loading = false;
    }
  }

  function load() {
    const g = ++gen;
    overview.data = heroes.data = vs.data = null;
    void fill(overview, profileApi.overview, g);
    void fill(heroes, profileApi.heroes, g);
    void fill(vs, profileApi.vsNext, g);
  }

  const accountId = $derived(app.status?.accountId ?? null);
  $effect(() => {
    if (accountId != null) untrack(load);
  });

  // Trocou a fila: os heróis e o "próximo elo" mudam (o elo e a evolução são das ranqueadas).
  let shownQueue = queue();
  $effect(() => {
    const q = queue();
    if (q === shownQueue) return;
    shownQueue = q;
    untrack(() => {
      // As tabelas de antes ficam (com o seletor) até as novas chegarem.
      if (accountId == null) return;
      void fill(heroes, profileApi.heroes, gen);
      void fill(vs, profileApi.vsNext, gen);
    });
  });

  const busy = $derived(overview.loading || heroes.loading || vs.loading);
  const isProtected = $derived(overview.data?.protected || heroes.data?.protected);
</script>

{#if app.status && accountId == null}
  <section class="lc-card empty">
    <h2>{t("home.noAccountTitle")}</h2>
    <p class="muted">{t("home.noAccountText")}</p>
  </section>
{:else if isProtected}
  <section class="lc-card empty">
    <h2>{t("profile.protectedTitle")}</h2>
    <p class="muted">{t("profile.protectedText")}</p>
  </section>
{:else}
  <div class="stack">
  <div class="bar">
    <button onclick={load} disabled={busy}>{busy ? t("common.loading") : t("common.refresh")}</button>
  </div>

  {#snippet failed(error: string)}
    <p class="down">{t("common.error", { error })} <button class="link" onclick={load}>{t("common.retry")}</button></p>
  {/snippet}

  {#if overview.error}
    {@render failed(overview.error)}
  {:else if overview.data}
    <div class="top">
      <RankCard data={overview.data} />
      <RankChart points={overview.data.history} />
    </div>
  {:else}
    <p class="muted">{t("common.loading")}</p>
  {/if}

  {#if vs.error}
    {@render failed(vs.error)}
  {:else if vs.data || !vs.loading}
    <VsNext data={vs.data} />
  {/if}

  {#if heroes.error}
    {@render failed(heroes.error)}
  {:else if heroes.data}
    <HeroTable data={heroes.data} />
  {:else if heroes.loading}
    <p class="muted">{t("common.loading")}</p>
  {/if}
  </div>
{/if}

<style>
  .empty { padding: 12px 14px; }
  .empty h2 { margin: 0 0 6px; font-size: var(--t-lg); }
  .stack { display: grid; gap: 12px; }
  .bar { display: flex; justify-content: flex-end; margin-bottom: -4px; }
  .top { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1.4fr); gap: 12px; }
  .stack > p { margin: 0; }
</style>
