<script lang="ts">
  // Janela principal: barra do topo (arrasto, status, navegação) e a tela escolhida.
  import { onMount } from "svelte";
  import { app } from "$lib/app.svelte";
  import { api } from "$lib/api";
  import { t } from "$lib/i18n/index.svelte";
  import UpdateBanner from "$lib/UpdateBanner.svelte";
  import Home from "./Home.svelte";
  import Heroes from "./Heroes.svelte";
  import Matchups from "./Matchups.svelte";
  import Profile from "./Profile.svelte";
  import Match from "./Match.svelte";
  import { matchView, startMatch } from "$lib/match/state.svelte";
  import Builds from "./Builds.svelte";
  import SettingsDialog from "./parts/SettingsDialog.svelte";
  import WindowControls from "./parts/WindowControls.svelte";
  import logo from "$lib/assets/logo.png";

  onMount(() => {
    let un: (() => void) | undefined;
    let gone = false;
    const init = app.init().then((u) => (gone ? u() : (un = u)));
    const stopMatch = startMatch();
    // A janela nasce escondida: aparece depois do primeiro desenho com os dados (ou do erro).
    init.catch(() => {}).then(() => requestAnimationFrame(() => setTimeout(() => void api.mainReady().catch(() => {}))));
    return () => {
      gone = true;
      un?.();
      stopMatch();
    };
  });

  const steamState = $derived(
    !app.status?.installed ? "noSteam" : app.status.accountId == null ? "noAccount" : app.status.gameRunning ? "playing" : "ready",
  );
</script>

{#if app.settings}
  <header class="top" data-tauri-drag-region data-ui="topbar">
    <img class="logo" src={logo} alt="" data-tauri-drag-region />
    <nav class="lc-seg" aria-label={t("nav.label")}>
      <button class:on={app.screen === "home"} onclick={() => (app.screen = "home")}>{t("nav.home")}</button>
      <button class:on={app.screen === "heroes"} onclick={() => (app.screen = "heroes")}>{t("nav.heroes")}</button>
      <button class:on={app.screen === "builds"} onclick={() => (app.screen = "builds")}>{t("builds.nav")}</button>
      <button class:on={app.screen === "matchups"} onclick={() => (app.screen = "matchups")}>{t("meta.nav")}</button>
      <button class:on={app.screen === "profile"} onclick={() => (app.screen = "profile")}>{t("profile.nav")}</button>
    </nav>
    <span class="status {steamState}" data-tauri-drag-region title={t(`status.${steamState}Hint`)}>
      <i></i>{t(`status.${steamState}`)}
    </span>
    <button class="gear" onclick={() => (app.settingsOpen = true)} aria-label={t("settings.title")} title={t("settings.title")}>⚙</button>
  </header>
  <main>
    {#if app.screen === "home" && matchView.id != null}<Match />{:else if app.screen === "home"}<Home />{:else if app.screen === "builds"}<Builds />{:else if app.screen === "matchups"}<Matchups />{:else if app.screen === "profile"}<Profile />{:else}<Heroes />{/if}
  </main>
  <footer class="credits muted">
    {t("app.dataFrom")}
    <button class="link" onclick={() => api.openUrl("https://deadlock-api.com")}>deadlock-api.com</button>
    · {t("app.notAffiliated")}
  </footer>
  <UpdateBanner inChampSelect={app.status?.gameRunning ?? false} floating />
  <SettingsDialog />
{/if}
<WindowControls />

<style>
  .top { display: flex; align-items: center; gap: 12px; height: 44px; padding: 0 140px 0 12px; border-bottom: 1px solid var(--line); background: var(--topbar-bg, var(--panel)); background-image: var(--topbar-image); }
  .logo { width: var(--logo-size, 24px); height: var(--logo-size, 24px); }
  .lc-seg > button { text-transform: uppercase; letter-spacing: 0.08em; }
  .status { display: inline-flex; align-items: center; gap: 6px; margin-inline-start: auto; font-size: var(--t-xs); color: var(--muted); }
  .status i { width: 8px; height: 8px; border-radius: 50%; background: var(--muted); }
  .status.ready i { background: var(--good); }
  .status.playing i { background: var(--gold); box-shadow: 0 0 6px var(--gold); }
  .status.noSteam i, .status.noAccount i { background: var(--bad); }
  .gear { padding: 2px 8px; font-size: var(--t-lg); line-height: 1; }
  main { height: calc(100vh - 44px - 28px); overflow: auto; padding: 14px; box-sizing: border-box; }
  .credits { height: 28px; display: flex; align-items: center; justify-content: center; gap: 4px; font-size: var(--t-2xs); }
  .credits .link { padding: 0; font-size: inherit; }
</style>
