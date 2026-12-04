<script lang="ts">
  // Janela principal (`$lib/views/Main.svelte`). O tema entra antes da primeira tela
  // (`theme/apply.ts` põe as variáveis). Com `#overlay` (no navegador, `?overlay=1`), a janela do
  // overlay (`$lib/overlay`); com `#themes` (`?estudio=1`), o estúdio de temas (`$lib/studio`).
  import type { Component } from "svelte";
  import { startTheme } from "$lib/theme/theme.svelte";
  import { screen } from "$lib/env";

  // Um `import()` por função: num ternário o Vite só liga o CSS de um deles no build
  // (`scripts/check-build.mjs` confere).
  const views: Record<typeof screen, () => Promise<{ default: Component }>> = {
    main: () => import("$lib/views/Main.svelte"),
    overlay: () => import("$lib/overlay/Overlay.svelte"),
    studio: () => import("$lib/studio/Studio.svelte"),
  };
  // Overlay: página transparente desde o primeiro quadro (a janela fica por cima do jogo).
  if (screen === "overlay") document.documentElement.classList.add("overlay");
  const view = startTheme().then(() => views[screen]());
</script>

{#await view then m}<m.default />{/await}

<style>
  :global(:root) {
    color-scheme: var(--scheme, dark);
    /* Escala de texto: todo `font-size` da janela sai daqui (o tema mexe pelo `--fs`). */
    --t-2xs: calc(10px * var(--fs)); --t-xs: calc(11px * var(--fs)); --t-sm: calc(12px * var(--fs)); --t-md: calc(13px * var(--fs));
    --t-base: calc(14px * var(--fs)); --t-lg: calc(16px * var(--fs)); --t-xl: calc(19px * var(--fs)); --t-2xl: calc(24px * var(--fs)); --t-3xl: calc(32px * var(--fs));
  }
  :global(body) { margin: 0; background: var(--bg, #010a13) center / cover fixed; background-image: var(--bg-image); color: var(--text); font: var(--t-base)/1.4 var(--font); font-variant-numeric: tabular-nums; font-optical-sizing: auto; text-rendering: optimizeLegibility; }
  :global(html.overlay), :global(html.overlay body) { background: transparent; }
  /* O overlay é transparente: numa prévia do estúdio (iframe) de outro esquema ele ganharia fundo branco. */
  :global(html.overlay) { color-scheme: dark; }
  :global(input), :global(select), :global(textarea) { background: var(--input-bg, var(--panel)); color: var(--text); caret-color: var(--focus, var(--gold)); border: 1px solid var(--btn-border); border-radius: var(--r-sm); padding: 4px 6px; font: inherit; }
  :global(button) { background: var(--btn-bg); color: var(--text); border: 1px solid var(--btn-border); border-radius: var(--r-sm); padding: 4px 10px; font: inherit; cursor: pointer; transition: border-color var(--speed), background-color var(--speed); }
  :global(button:hover:not(:disabled)) { border-color: var(--gold); }
  :global(button:disabled) { opacity: 0.5; cursor: default; }
  :global(button.primary) { background: var(--primary-bg); background-image: var(--primary-image); border-color: var(--primary-text); color: var(--primary-text); font-weight: 600; transition: filter var(--speed), border-color var(--speed); }
  :global(button.primary:hover:not(:disabled)) { filter: brightness(1.12); }
  :global(button.link) { border: none; background: none; color: var(--gold); }
  :global(button.link:hover:not(:disabled)) { text-decoration: underline; text-underline-offset: 3px; }
  :global(:root) { accent-color: var(--control-accent, var(--gold)); }
  :global(:focus-visible) { outline: 2px solid var(--focus, var(--gold)); outline-offset: 2px; }
  :global(:focus:not(:focus-visible)) { outline: none; }
  :global(::selection) { background: var(--selection, color-mix(in srgb, var(--gold) 35%, transparent)); color: var(--text); }
  :global(::-webkit-scrollbar) { width: var(--sb-size, 8px); height: var(--sb-size, 8px); }
  :global(::-webkit-scrollbar-track), :global(::-webkit-scrollbar-corner) { background: var(--sb-track, transparent); }
  :global(::-webkit-scrollbar-thumb) { min-height: 24px; background: var(--sb-thumb, color-mix(in srgb, var(--muted) 35%, transparent)); background-clip: padding-box; border: 1px solid transparent; border-radius: var(--sb-radius, 8px); }
  :global(::-webkit-scrollbar-button) { display: none; }
  :global(.lc-card) { background: var(--panel); background-image: var(--panel-image); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); box-shadow: var(--shadow); backdrop-filter: var(--backdrop); }
  :global(.lc-label) { font-size: var(--t-2xs); font-weight: 600; letter-spacing: 0.06em; text-transform: uppercase; color: var(--muted); }
  :global(.lc-seg) { display: inline-flex; flex-wrap: wrap; gap: 2px; padding: 2px; background: var(--panel-2); border: var(--bw) solid var(--card-border); border-radius: var(--r-sm); }
  :global(.lc-seg > button) { flex: 1 1 auto; font-size: var(--t-xs); font-weight: 600; line-height: 1.4; padding: 3px 10px; border: none; border-radius: max(0px, calc(var(--r-sm) - 2px)); background: none; color: var(--muted); white-space: nowrap; }
  :global(.lc-seg > button:hover:not(:disabled)) { color: var(--text); }
  :global(.lc-seg > button.on), :global(.lc-seg > button[aria-pressed="true"]) { background: var(--active); color: var(--gold); box-shadow: 0 1px 2px rgb(0 0 0 / 0.25); }
  :global(.lc-stats) { display: grid; grid-auto-flow: column; grid-auto-columns: minmax(0, 1fr); align-items: center; }
  :global(.lc-stats > *) { display: grid; justify-items: center; gap: 1px; min-width: 0; padding: 0 8px; text-align: center; }
  :global(.lc-stats > * + *) { border-inline-start: 1px solid var(--line); }
  :global(.lc-stats b) { font-size: var(--t-lg); font-weight: 700; line-height: 1.15; color: var(--text); white-space: nowrap; }
  :global(.lc-stats b.up) { color: var(--good); }
  :global(.lc-stats b.down) { color: var(--bad); }
  :global(.lc-stats > * > span) { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--t-2xs); color: var(--muted); letter-spacing: 0.04em; }
  :global([data-lc-safe]) {
    visibility: visible; opacity: 1; direction: ltr; writing-mode: horizontal-tb; cursor: default;
    -webkit-text-fill-color: currentColor; -webkit-text-stroke: 0; -webkit-text-security: none; text-shadow: none;
    letter-spacing: normal; word-spacing: normal; text-indent: 0; text-transform: none; font-feature-settings: normal; font-variation-settings: normal;
  }
  :global(:root[dir="rtl"] [data-lc-safe]) { direction: rtl; }
  /* Títulos (`type.head*` do tema). */
  :global(h1), :global(h2), :global(h3), :global(.lc-head) { font-family: var(--font-head, inherit); font-weight: var(--h-weight, 700); text-transform: var(--h-case, none); letter-spacing: var(--h-space, 0); color: var(--h-color, var(--gold)); }
  :global(.muted) { color: var(--muted); }
  :global(.up) { color: var(--good); }
  :global(.down) { color: var(--bad); }
</style>
