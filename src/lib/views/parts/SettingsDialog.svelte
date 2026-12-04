<script lang="ts">
  // Configurações: idioma, elo e período das estatísticas, atualizações, temas.
  import { app } from "$lib/app.svelte";
  import { api, type Settings } from "$lib/api";
  import { LOCALES, t } from "$lib/i18n/index.svelte";
  import { official } from "$lib/theme/official.svelte";
  import OverlaySettings from "$lib/overlay/OverlaySettings.svelte";

  let dialog = $state<HTMLDialogElement>();
  let draft = $state<Settings | null>(null);
  let version = $state("");

  $effect(() => {
    if (!dialog) return;
    if (app.settingsOpen && !dialog.open) {
      draft = app.settings ? $state.snapshot(app.settings) : null;
      void api.version().then((v) => (version = v));
      dialog.showModal();
    } else if (!app.settingsOpen && dialog.open) dialog.close();
  });

  async function save() {
    if (draft) await app.save({ ...draft, rankTier: Number(draft.rankTier), days: Number(draft.days) });
    app.settingsOpen = false;
  }

  const DAYS = [7, 14, 30];
</script>

<dialog bind:this={dialog} class="lc-card" onclose={() => (app.settingsOpen = false)}>
  {#if draft}
    <h2>{t("settings.title")}</h2>
    <label>
      <span>{t("settings.language")}</span>
      <select bind:value={draft.language}>
        <option value="">{t("settings.languageAuto")}</option>
        {#each LOCALES as [id, name] (id)}<option value={id}>{name}</option>{/each}
      </select>
    </label>
    <label>
      <span>{t("settings.rankTier")}</span>
      <select bind:value={draft.rankTier}>
        {#each app.ranks.filter((r) => r.tier > 0) as r (r.tier)}<option value={r.tier}>{t("settings.rankPlus", { rank: r.name })}</option>{/each}
        <option value={0}>{t("settings.rankAll")}</option>
      </select>
    </label>
    <p class="muted hint">{t("heroes.badgeHint")}</p>
    <label>
      <span>{t("settings.days")}</span>
      <select bind:value={draft.days}>
        {#each DAYS as d (d)}<option value={d}>{t("settings.daysN", { count: d })}</option>{/each}
      </select>
    </label>
    <label class="check"><input type="checkbox" bind:checked={draft.checkUpdates} /> {t("settings.checkUpdates")}</label>
    <OverlaySettings bind:enabled={draft.overlay.enabled} bind:timers={draft.overlay.timers} />
    <label class="check"><input type="checkbox" bind:checked={draft.postGame} /> {t("match.autoOpen")}</label>
    <label>
      <span>{t("settings.theme")}</span>
      <select value={app.settings?.theme} onchange={(e) => {
        const th = official.list.find((x) => x.id === e.currentTarget.value);
        void api.chooseTheme(e.currentTarget.value, (th?.app.window as [number, number] | null | undefined) ?? null);
      }}>
        {#each official.list as th (th.id)}<option value={th.id}>{th.name}</option>{/each}
      </select>
    </label>
    <div class="actions">
      <span class="muted">v{version}</span>
      <button onclick={() => (app.settingsOpen = false)}>{t("common.cancel")}</button>
      <button class="primary" onclick={save}>{t("common.save")}</button>
    </div>
  {/if}
</dialog>

<style>
  dialog { width: 420px; padding: 16px 18px; color: var(--text); }
  dialog::backdrop { background: rgb(0 0 0 / 0.5); }
  h2 { margin: 0 0 12px; font-size: var(--t-lg); }
  label { display: grid; grid-template-columns: 1fr 1.2fr; align-items: center; gap: 10px; margin-bottom: 10px; }
  label.check { display: flex; }
  .hint { margin: -6px 0 10px; font-size: var(--t-xs); }
  .actions { display: flex; align-items: center; gap: 8px; justify-content: flex-end; margin-top: 14px; }
  .actions span { margin-inline-end: auto; font-size: var(--t-xs); }
</style>
