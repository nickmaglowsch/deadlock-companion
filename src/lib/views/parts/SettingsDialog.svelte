<script lang="ts">
  // Configurações no formato do lobby-companion: as categorias num menu ao lado e uma por vez à
  // direita (`SettingsForm.svelte`). Toda mudança grava na hora (sem "Salvar"); o tema vai direto
  // pelo `choose_theme`.
  import { untrack } from "svelte";
  import { app } from "$lib/app.svelte";
  import { api, type Settings } from "$lib/api";
  import { query } from "$lib/env";
  import { t } from "$lib/i18n/index.svelte";
  import { isOfficialId, official } from "$lib/theme/official.svelte";
  import { normalize, type Theme } from "$lib/theme/schema";
  import SettingsForm from "./SettingsForm.svelte";

  // Ícones do menu (traço, 16×16).
  const SECTIONS: [string, string, string][] = [
    ["app", "settings.sec.app", "M2.5 3.5h11v9h-11zM2.5 6h11M5 4.75h.01M7 4.75h.01"],
    ["data", "settings.sec.data", "M3 13V8.5M6.5 13V5M10 13V7M13.5 13V3"],
    ["match", "settings.sec.match", "M3.5 14V2.5M3.5 3h8.5l-2 2.75 2 2.75H3.5"],
    ["overlay", "settings.sec.overlay", "M8 2.5l6 3-6 3-6-3zM2 8.2l6 3 6-3M2 10.9l6 3 6-3"],
    ["about", "settings.sec.about", "M8 14A6 6 0 108 2a6 6 0 000 12zM8 7.2v3.8M8 5h.01"],
  ];
  /** `?secao=` no navegador abre direto numa categoria. */
  const FROM_QUERY: Record<string, string> = { app: "app", dados: "data", partida: "match", overlay: "overlay", sobre: "about" };

  let dialog = $state<HTMLDialogElement>();
  let body = $state<HTMLElement>();
  let section = $state(FROM_QUERY[query.get("secao") ?? ""] ?? "app");
  const label = $derived(SECTIONS.find(([id]) => id === section)?.[1] ?? "settings.title");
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

  /** O que já foi gravado (JSON do rascunho), para gravar só o que mudou, uma gravação por vez. */
  let saved = "";
  let queue: Promise<unknown> = Promise.resolve();

  $effect(() => {
    if (!dialog) return;
    if (app.settingsOpen && !dialog.open) {
      untrack(() => {
        draft = app.settings ? $state.snapshot(app.settings) : null;
        saved = JSON.stringify(draft);
      });
      void api.version().then((v) => (version = v));
      void loadOwn();
      dialog.showModal();
    } else if (!app.settingsOpen && dialog.open) dialog.close();
  });

  $effect(() => {
    if (!draft) return;
    const next = $state.snapshot(draft) as Settings;
    const json = JSON.stringify(next);
    if (json === saved) return;
    saved = json;
    queue = queue.then(() => app.save({ ...next, rankTier: Number(next.rankTier), days: Number(next.days) })).catch(() => {});
  });

  function go(id: string) {
    section = id;
    body?.scrollTo(0, 0);
  }
</script>

<dialog bind:this={dialog} data-ui="dialog" aria-label={t("settings.title")} oncancel={() => (app.settingsOpen = false)} onclose={() => (app.settingsOpen = false)}>
  <div class="shell">
    <nav data-ui="settings-nav">
      <h2>{t("settings.title")}</h2>
      {#each SECTIONS as [id, name, d] (id)}
        <button class:on={section === id} aria-current={section === id ? "page" : undefined} onclick={() => go(id)}>
          <svg viewBox="0 0 16 16" aria-hidden="true"><path {d} /></svg><span>{t(name)}</span>
        </button>
      {/each}
    </nav>
    <div class="page">
      <div class="head">
        <b>{t(label)}</b>
        <button class="close" onclick={() => (app.settingsOpen = false)} title={t("settings.close")} aria-label={t("settings.close")}>✕</button>
      </div>
      <div class="body" bind:this={body}>
        {#if draft}<SettingsForm {section} bind:settings={draft} {themes} {version} />{/if}
      </div>
    </div>
  </div>
</dialog>

<style>
  dialog { width: min(960px, calc(100vw - 32px)); height: min(720px, calc(100vh - 32px)); max-width: none; max-height: none; padding: 0; border: var(--bw) solid var(--card-border); border-radius: calc(var(--r-md) + 2px); background: var(--bg); color: var(--text); box-shadow: var(--dialog-shadow); overflow: hidden; }
  dialog::backdrop { background: color-mix(in srgb, var(--bg) 70%, transparent); }
  .shell { display: grid; grid-template-columns: 190px minmax(0, 1fr); height: 100%; }
  nav { display: flex; flex-direction: column; gap: 2px; padding: 16px 10px; background: var(--panel); background-image: var(--panel-image); border-inline-end: 1px solid var(--line); overflow-y: auto; }
  h2 { margin: 0 0 10px; padding: 0 10px; font-size: calc(var(--t-sm) * var(--hs, 1)); text-transform: uppercase; letter-spacing: 0.08em; }
  nav button { display: flex; align-items: center; gap: 10px; border: none; background: none; color: var(--muted); padding: 8px 10px; border-radius: var(--r-sm); text-align: start; font-size: var(--t-md); line-height: 1.25; }
  nav button:hover:not(:disabled) { color: var(--text); }
  nav .on { background: var(--active); color: var(--text); font-weight: 600; }
  svg { width: 16px; height: 16px; flex: none; fill: none; stroke: currentColor; stroke-width: 1.3; stroke-linecap: round; stroke-linejoin: round; }
  .on svg { color: var(--gold); }
  .page { display: grid; grid-template-rows: auto minmax(0, 1fr); min-width: 0; min-height: 0; }
  .head { display: flex; justify-content: space-between; align-items: center; padding: 8px 12px 8px 18px; border-bottom: 1px solid var(--line); font-size: var(--t-base); }
  .close { border: none; background: none; color: var(--muted); font-size: var(--t-lg); line-height: 1; padding: 4px 8px; }
  .close:hover:not(:disabled) { color: var(--text); }
  .body { padding: 16px 18px 20px; overflow-y: auto; scrollbar-gutter: stable; }
  /* Janela estreita (prévia pequena do estúdio): o menu vira uma linha em cima. */
  @media (max-width: 640px) {
    dialog { width: calc(100vw - 16px); height: calc(100vh - 16px); }
    .shell { grid-template-columns: minmax(0, 1fr); grid-template-rows: auto minmax(0, 1fr); }
    nav { flex-direction: row; padding: 8px; border: none; border-bottom: 1px solid var(--line); overflow: auto hidden; }
    nav h2 { display: none; }
    nav button { flex: none; padding: 6px 8px; }
    .body { padding: 12px; }
  }
</style>
