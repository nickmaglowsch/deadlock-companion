<script lang="ts">
  // Configurações: idioma, elo e período das estatísticas, atualizações, temas.
  import { app } from "$lib/app.svelte";
  import { api, type Settings } from "$lib/api";
  import { LOCALES, t } from "$lib/i18n/index.svelte";
  import { isOfficialId, official } from "$lib/theme/official.svelte";
  import { normalize, type Theme } from "$lib/theme/schema";
  import OverlaySettings from "$lib/overlay/OverlaySettings.svelte";

  let dialog = $state<HTMLDialogElement>();
  let draft = $state<Settings | null>(null);
  let version = $state("");
  /** Os temas do usuário (pasta `themes/`), feitos no estúdio. */
  let own = $state.raw<Theme[]>([]);
  const themes = $derived([...official.list, ...own]);

  async function loadOwn() {
    const files = await api.themes().catch(() => []);
    own = files
      .map(({ file, theme }) => ({ file, theme: theme === null ? null : normalize(theme).theme }))
      .filter((x): x is { file: string; theme: Theme } => !!x.theme && x.theme.id === x.file && !isOfficialId(x.file))
      .map((x) => x.theme);
  }

  $effect(() => {
    if (!dialog) return;
    if (app.settingsOpen && !dialog.open) {
      draft = app.settings ? $state.snapshot(app.settings) : null;
      void api.version().then((v) => (version = v));
      void loadOwn();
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
        const th = themes.find((x) => x.id === e.currentTarget.value);
        void api.chooseTheme(e.currentTarget.value, (th?.app.window as [number, number] | null | undefined) ?? null);
      }}>
        {#each themes as th (th.id)}<option value={th.id}>{th.name}</option>{/each}
      </select>
    </label>
    <p class="studio"><button onclick={() => api.openStudio()}>{t("studio.open")}</button></p>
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
  .studio { margin: -4px 0 10px; text-align: end; }
  .actions { display: flex; align-items: center; gap: 8px; justify-content: flex-end; margin-top: 14px; }
  .actions span { margin-inline-end: auto; font-size: var(--t-xs); }
</style>
