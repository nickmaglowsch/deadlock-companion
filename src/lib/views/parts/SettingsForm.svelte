<script lang="ts">
  // Conteúdo das configurações, uma seção por vez (o menu fica em `SettingsDialog.svelte`). Mexe no
  // rascunho (`settings`); o diálogo grava a cada mudança.
  import { app } from "$lib/app.svelte";
  import { api, type Settings } from "$lib/api";
  import { LOCALES, t } from "$lib/i18n/index.svelte";
  import { MODES } from "$lib/mode/mode";
  import type { Theme } from "$lib/theme/schema";
  import OverlaySettings from "$lib/overlay/OverlaySettings.svelte";
  import SettingsRow from "./SettingsRow.svelte";

  let { section, settings = $bindable(), themes, version }: { section: string; settings: Settings; themes: Theme[]; version: string } = $props();

  const DAYS = [7, 14, 30];
  const REPO = "https://github.com/nickmaglowsch/deadlock-companion";

  /** Resultado do "Procurar agora". */
  let check = $state<{ busy: boolean; text: string }>({ busy: false, text: "" });
  async function checkNow() {
    check = { busy: true, text: t("settings.checking") };
    try {
      const found = await api.checkUpdate();
      check = { busy: false, text: found ? t("settings.updateFound", { version: found.version }) : t("settings.upToDate") };
    } catch (e) {
      check = { busy: false, text: t("common.error", { error: String(e) }) };
    }
  }

  function chooseTheme(id: string) {
    const th = themes.find((x) => x.id === id);
    void api.chooseTheme(id, (th?.app.window as [number, number] | null | undefined) ?? null);
  }
</script>

<div class="form" data-ui="settings">
  {#if section === "app"}
    <div class="group" data-ui="settings-group">
      <SettingsRow title={t("settings.theme")} desc={t("settings.d.theme")}>
        <select value={app.settings?.theme} onchange={(e) => chooseTheme(e.currentTarget.value)} aria-label={t("settings.theme")}>
          {#each themes as th (th.id)}<option value={th.id}>{th.name}</option>{/each}
        </select>
      </SettingsRow>
      <SettingsRow title={t("studio.open")} desc={t("settings.d.studio")}>
        <button onclick={() => api.openStudio()}>{t("settings.openStudio")}</button>
      </SettingsRow>
      <SettingsRow title={t("settings.language")} desc={t("settings.d.language")}>
        <select bind:value={settings.language} aria-label={t("settings.language")}>
          <option value="">{t("settings.languageAuto")}</option>
          {#each LOCALES as [id, name] (id)}<option value={id}>{name}</option>{/each}
        </select>
      </SettingsRow>
    </div>
    <div class="group" data-ui="settings-group">
      <SettingsRow title={t("settings.checkUpdates")} desc={t("settings.d.checkUpdates")} bind:checked={settings.checkUpdates} />
    </div>
  {:else if section === "data"}
    <div class="group" data-ui="settings-group">
      <SettingsRow title={t("mode.label")} desc={t("settings.d.mode")}>
        <span class="lc-seg" role="group" aria-label={t("mode.label")}>
          {#each MODES as m (m)}
            <button class:on={settings.gameMode === m} aria-pressed={settings.gameMode === m} onclick={() => (settings.gameMode = m)}>{t(m === "normal" ? "mode.normal" : "mode.streetBrawl")}</button>
          {/each}
        </span>
      </SettingsRow>
      <SettingsRow title={t("settings.rankTier")} desc={t("heroes.badgeHint")} note={settings.gameMode === "street_brawl" ? t("mode.noBadgeHint") : ""}>
        <select bind:value={settings.rankTier} aria-label={t("settings.rankTier")}>
          {#each app.ranks.filter((r) => r.tier > 0) as r (r.tier)}<option value={r.tier}>{t("settings.rankPlus", { rank: r.name })}</option>{/each}
          <option value={0}>{t("settings.rankAll")}</option>
        </select>
      </SettingsRow>
      <SettingsRow title={t("settings.days")} desc={t("settings.d.days")}>
        <select bind:value={settings.days} aria-label={t("settings.days")}>
          {#each DAYS as d (d)}<option value={d}>{t("settings.daysN", { count: d })}</option>{/each}
        </select>
      </SettingsRow>
    </div>
  {:else if section === "match"}
    <div class="group" data-ui="settings-group">
      <SettingsRow title={t("match.autoOpen")} desc={t("settings.d.postGame")} bind:checked={settings.postGame} />
    </div>
  {:else if section === "overlay"}
    <OverlaySettings bind:enabled={settings.overlay.enabled} bind:timers={settings.overlay.timers} />
  {:else}
    <div class="group" data-ui="settings-group">
      <SettingsRow title="Deadlock Companion" desc={t("settings.version", { version })} note={check.text}>
        <button disabled={check.busy} onclick={checkNow}>{t("settings.checkNow")}</button>
      </SettingsRow>
      <SettingsRow title="deadlock-api.com" desc={t("settings.d.dataSource")}>
        <button onclick={() => api.openUrl("https://deadlock-api.com")}>{t("settings.openSite")}</button>
      </SettingsRow>
      <SettingsRow title={t("settings.source")} desc={t("settings.d.source")}>
        <button onclick={() => api.openUrl(REPO)}>{t("settings.openSite")}</button>
      </SettingsRow>
      <SettingsRow title={t("app.notAffiliated")} desc={t("settings.d.valve")} />
    </div>
  {/if}
</div>

<style>
  .form { display: grid; gap: 14px; align-content: start; }
  .form :global([data-ui="settings-group"]) { background: var(--panel); background-image: var(--panel-image); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); overflow: hidden; }
</style>
