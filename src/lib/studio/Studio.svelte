<script lang="ts">
  // Estúdio de temas: a lista à esquerda, a prévia das telas no meio e os campos à direita.
  // Veste sempre o Noir (`theme.svelte.ts`), não o tema em edição: continua usável com um tema ilegível.
  // Veio do lobby-companion sem a loja (ainda aponta para o repositório do LoL), sem a aba de IA (a
  // skill de temas saiu na F1) e sem as janelinhas do overlay do LoL.
  import { onMount } from "svelte";
  import { api } from "$lib/api";
  import { t } from "$lib/i18n/index.svelte";
  import { assetUrl } from "$lib/theme/apply";
  import { cssProblem, isFont, normalize, OVERLAY_STYLE, SPEC, compact, type Field, type Section, type Theme, type Values } from "$lib/theme/schema";
  import FieldInput from "./FieldInput.svelte";
  import Frame from "./Frame.svelte";
  import { DOCS, OVERLAY_SHOWN, SHOWN } from "./fields";
  import { GROUPS, SCREENS, type Group } from "./screens";
  import { studio } from "./state.svelte";

  // `raw`: os botões comparam pela identidade com os objetos de `SCREENS`, e um proxy nunca é igual.
  let current = $state.raw(SCREENS[0]);
  let gallery = $state(false);
  let scene = $state(0);
  let filter = $state("");
  let panel = $state<"look" | "overlay" | "code">("look");
  let dropping = $state<string | null>(null);
  let importing = $state(false);
  let pasted = $state("");
  let json = $state("");
  let jsonError = $state("");

  const size = $derived<[number, number]>((studio.draft.app.window as [number, number] | null) ?? [960, 680]);
  const groups = Object.keys(GROUPS) as Group[];
  /** Seções da aba "Visual": as da `SPEC` que mudam algo aqui (`fields.ts`). */
  const SECTIONS: [string, () => string][] = [
    ["colors", () => t("studio.sec.colors")],
    ["shape", () => t("studio.sec.shape")],
    ["type", () => t("studio.sec.type")],
    ["effects", () => t("studio.sec.effects")],
    ["app", () => t("studio.group.window")],
  ];

  onMount(() => {
    void studio.init();
    // Um editor de texto pode estar salvando na pasta: olha de novo enquanto a janela está à vista.
    const poll = setInterval(() => document.visibilityState === "visible" && studio.ready && void studio.refresh(), 1500);
    const key = (e: KeyboardEvent) => {
      if (e.ctrlKey && e.key.toLowerCase() === "s") (e.preventDefault(), void studio.save());
    };
    window.addEventListener("keydown", key);
    const leave = (e: BeforeUnloadEvent) => studio.dirty && e.preventDefault();
    window.addEventListener("beforeunload", leave);
    return () => {
      clearInterval(poll);
      window.removeEventListener("keydown", key);
      window.removeEventListener("beforeunload", leave);
    };
  });

  // Cada mudança vai para as prévias (no máximo uma vez por quadro).
  let raf = 0;
  $effect(() => {
    JSON.stringify(studio.draft);
    cancelAnimationFrame(raf);
    raf = requestAnimationFrame(() => studio.send());
  });
  // O JSON acompanha o rascunho enquanto você não está escrevendo nele.
  let jsonFocus = $state(false);
  $effect(() => {
    const now = JSON.stringify(compact($state.snapshot(studio.draft) as Theme), null, 2);
    if (!jsonFocus) json = now;
  });
  function applyJson(text: string) {
    try {
      const r = normalize(JSON.parse(text));
      jsonError = [...r.errors, ...r.warnings].join("\n");
      // O nome do arquivo é o id: trocar o id é duplicar.
      if (r.theme) studio.draft = { ...r.theme, id: studio.draft.id };
    } catch (e) {
      jsonError = String(e);
    }
  }

  const shown = (spec: Section, allow: readonly string[], prefix: string) =>
    allow
      .filter((k) => Object.hasOwn(spec, k))
      .map((k) => [k, spec[k]] as [string, Field])
      .filter(([k, f]) => !filter.trim() || `${prefix} ${k} ${f.doc}`.toLowerCase().includes(filter.trim().toLowerCase()));
  const values = (k: string) => (studio.draft as unknown as Record<string, Values>)[k];
  /** O texto de ajuda do campo, com o sentido que ele tem neste app. */
  const help = (prefix: string, k: string, f: Field): Field => {
    const doc = DOCS[`${prefix}.${k}`];
    return doc ? { ...f, doc } : f;
  };
  /** Campos digitados errado não entram (o validador devolve o padrão; aqui fica o valor de antes). */
  function setField(target: Values, k: string, f: Field, v: unknown) {
    if (f.kind === "css" && (typeof v !== "string" || !v.trim() || cssProblem(v, true))) return studio.say(t("studio.invalid"));
    const probe = normalize({ format: studio.draft.format, id: "x", name: "x", overlay: { style: {}, widgets: {} }, ...wrap(k, f, v) });
    if (probe.warnings.length && !/clamped|added/.test(probe.warnings.join())) return studio.say(probe.warnings[0]);
    target[k] = (f.kind === "number" ? Math.min(f.max, Math.max(f.min, Number(v) || 0)) : v) as Values[string];
  }
  /** Põe o valor no lugar da `SPEC` que tem este mesmo campo, para o validador olhar. */
  function wrap(k: string, f: Field, v: unknown): object {
    for (const [s, spec] of Object.entries(SPEC)) if (spec[k] === f) return { [s]: { [k]: v } };
    return { overlay: { style: { [k]: v } } };
  }

  // ----- arquivos do tema e de fora -----
  async function addAsset(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    const svg = file.name.toLowerCase().endsWith(".svg");
    const data = svg ? (await file.text()).replace(/^\s*<\?xml[^>]*>\s*/, "").trim() : await new Promise<string>((ok) => {
      const r = new FileReader();
      r.onload = () => ok(String(r.result).replace(/^data:[^;]*;/, /\.woff2$/i.test(file.name) ? "data:font/woff2;" : `data:${file.type};`));
      r.readAsDataURL(file);
    });
    const id = file.name.toLowerCase().replace(/\.[^.]*$/, "").replace(/[^a-z0-9]+/g, "-").replace(/^[^a-z]+|-+$/g, "").slice(0, 24) || "asset";
    const r = normalize({ format: studio.draft.format, id: "x", name: "x", assets: { [id]: data } });
    if (r.theme?.assets[id]) studio.draft.assets[id] = r.theme.assets[id];
    else studio.say(r.warnings[0] ?? t("studio.invalid"));
  }
  async function openFile(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (file) await studio.receive(file.size > 4_000_000 ? "" : await file.text());
  }
  function setCss(k: "css" | "overlayCss", text: string) {
    const p = text.trim() ? cssProblem(text) : null;
    if (p) studio.say(`${k}: ${p}`);
    else studio.draft[k] = text.trim() ? text : "";
  }
  /** Trocar de tema com mudanças por salvar pede um segundo clique. */
  let leaving = $state("");
  function open(id: string, th: Theme | null) {
    if (!th) return;
    if (studio.dirty && leaving !== id && id !== studio.draft.id) {
      leaving = id;
      return studio.say(t("studio.unsaved"));
    }
    leaving = "";
    studio.load(th);
  }
</script>

{#snippet section(title: string, spec: Section, allow: readonly string[], target: Values, prefix: string, isOpen = false)}
  {@const list = shown(spec, allow, prefix)}
  {#if list.length}
    <details open={isOpen || !!filter.trim()}>
      <summary>{title}</summary>
      {#each list as [k, f] (k)}<FieldInput name={k} f={help(prefix, k, f)} value={target[k]} set={(v) => setField(target, k, f, v)} />{/each}
    </details>
  {/if}
{/snippet}

<div class="studio">
  <aside>
    <h1>{t("studio.title")}</h1>
    <div class="list">
      {#each studio.rows as r (r.id)}
        {@const c = r.theme?.colors}
        <div class="row" class:on={studio.draft.id === r.id}>
          <button class="pick" onclick={() => open(r.id, r.theme)} disabled={!r.theme} title={r.errors.join("\n") || r.theme?.description}>
            <span class="swatch">{#if c}{#each ["bg", "panel", "accent", "good", "bad"] as k (k)}<i style:background={c[k] as string}></i>{/each}{/if}</span>
            <span class="nm"><b>{r.theme?.name ?? r.id}</b>
              <small class:err={!r.theme}>{r.errors[0] ?? [studio.active === r.id ? t("studio.active") : "", r.builtin ? t("studio.builtin") : r.theme?.author].filter(Boolean).join(" · ")}</small></span>
          </button>
          {#if !r.builtin}
            <button class="x" aria-label={t("studio.delete")} title={t("studio.delete")} onclick={() => (dropping === r.id ? ((dropping = null), studio.remove(r.id)) : (dropping = r.id))}>{dropping === r.id ? t("studio.deleteConfirm") : "✕"}</button>
          {/if}
        </div>
      {/each}
    </div>
    <div class="acts">
      <button onclick={() => studio.blank()}>{t("studio.new")}</button>
      <button onclick={() => studio.duplicate()}>{t("studio.duplicate")}</button>
      <button onclick={() => (importing = !importing)} aria-expanded={importing}>{t("studio.import")}</button>
      <button onclick={() => api.openThemesFolder()}>{t("studio.folder")}</button>
    </div>
    {#if importing}
      <div class="import">
        <textarea rows="4" bind:value={pasted} placeholder={t("studio.pasteHint")} spellcheck="false"></textarea>
        <div class="acts">
          <button disabled={!pasted.trim()} onclick={() => studio.receive(pasted).then(() => (pasted = ""))}>{t("studio.read")}</button>
          <label class="file">{t("studio.fromFile")}<input type="file" accept=".json,.lctheme,.txt" onchange={openFile} /></label>
        </div>
      </div>
    {/if}
  </aside>

  <main>
    <div class="bar">
      {#each groups as g (g)}
        <div class="tabs" role="group" aria-label={GROUPS[g]()}>
          <span>{GROUPS[g]()}</span>
          {#each SCREENS.filter((s) => s.group === g) as s (s.id)}
            <button class:on={!gallery && current === s} aria-pressed={!gallery && current === s} onclick={() => ((current = s), (gallery = false))}>{s.label()}</button>
          {/each}
        </div>
      {/each}
      <div class="tabs">
        <button class:on={gallery} aria-pressed={gallery} onclick={() => (gallery = !gallery)}>{t("studio.gallery")}</button>
        {#if gallery || current.group === "overlay"}<button onclick={() => (scene = (scene + 1) % 3)}>{t("studio.scene")}</button>{/if}
      </div>
    </div>
    {#if studio.ready}
      {#if gallery}
        <div class="gallery">
          {#each SCREENS as s (s.id)}
            <button class="thumb" onclick={() => ((current = s), (gallery = false))}><Frame {s} {size} {scene} fit="width" clickable={false} lazy /><span>{GROUPS[s.group]()} · {s.label()}</span></button>
          {/each}
        </div>
      {:else}
        <div class="stage"><Frame s={current} {size} {scene} /></div>
      {/if}
    {/if}
    <footer>
      <span class="msg" role="status">{studio.message}</span>
      {#if studio.dirty}<span class="dot">● {t("studio.dirty")}</span>{/if}
      <button disabled={!studio.dirty} onclick={() => studio.revert()}>{t("studio.revert")}</button>
      <button onclick={() => studio.copyCode()}>{t("studio.share")}</button>
      <button onclick={() => studio.exportFile()}>{t("studio.export")}</button>
      <button disabled={!studio.dirty && !studio.isBuiltin} onclick={() => studio.save()}>{studio.isBuiltin ? t("studio.saveCopy") : t("studio.save")}</button>
      <button class="primary" disabled={studio.active === studio.draft.id && !studio.dirty} onclick={() => studio.use()}>{t("studio.use")}</button>
    </footer>
  </main>

  <section class="edit">
    <div class="modes" role="tablist">
      {#each ["look", "overlay", "code"] as const as p (p)}<button role="tab" aria-selected={panel === p} class:on={panel === p} onclick={() => (panel = p)}>{t(`studio.panel.${p}`)}</button>{/each}
    </div>
    <div class="body">
      {#if panel !== "code"}
        <input class="filter" placeholder={t("studio.filter")} aria-label={t("studio.filter")} bind:value={filter} />
      {/if}
      {#if panel === "look"}
        <div class="meta">
          <label>{t("studio.name")}<input maxlength="40" value={studio.draft.name} onchange={(e) => (studio.draft.name = e.currentTarget.value.trim() || studio.draft.name)} /></label>
          <label>{t("studio.author")}<input maxlength="40" bind:value={studio.draft.author} /></label>
          <label>{t("studio.description")}<input maxlength="200" bind:value={studio.draft.description} /></label>
        </div>
        {#each SECTIONS as [k, title] (k)}{@render section(title(), SPEC[k], SHOWN[k], values(k), k, k === "colors")}{/each}
      {:else if panel === "overlay"}
        {@render section(t("studio.sec.style"), OVERLAY_STYLE, OVERLAY_SHOWN, studio.draft.overlay.style, "style", true)}
      {:else}
        <details open>
          <summary>{t("studio.assets")}</summary>
          <p class="hint">{t("studio.assetsHint")}</p>
          {#each Object.entries(studio.draft.assets) as [k, a] (k)}
            <div class="asset">{#if !isFont(a)}<img src={assetUrl(a)} alt="" />{/if}<code>{isFont(a) ? `font-family: "${k}"` : `var(--asset-${k})`}</code><span>{Math.ceil(a.length / 1000)} KB</span>
              <button aria-label={t("studio.delete")} onclick={() => delete studio.draft.assets[k]}>✕</button></div>
          {/each}
          <label class="file">{t("studio.addAsset")}<input type="file" accept=".png,.jpg,.jpeg,.webp,.gif,.avif,.svg,.woff2" onchange={addAsset} /></label>
        </details>
        <details open><summary>{t("studio.cssWindow")}</summary><textarea rows="9" spellcheck="false" aria-label="css" value={studio.draft.css} onchange={(e) => setCss("css", e.currentTarget.value)}></textarea></details>
        <details><summary>{t("studio.cssOverlay")}</summary><textarea rows="9" spellcheck="false" aria-label="overlayCss" value={studio.draft.overlayCss} onchange={(e) => setCss("overlayCss", e.currentTarget.value)}></textarea></details>
        <details open>
          <summary>JSON</summary>
          <textarea rows="16" spellcheck="false" aria-label="JSON" bind:value={json} onfocus={() => (jsonFocus = true)} onblur={() => (jsonFocus = false)} oninput={(e) => applyJson(e.currentTarget.value)}></textarea>
          {#if jsonError}<pre class="err">{jsonError}</pre>{/if}
        </details>
      {/if}
    </div>
  </section>
</div>

{#if studio.incoming}
  {@const inc = studio.incoming}
  <div class="backdrop"></div>
  <div class="dialog lc-card" role="dialog" aria-label={t("studio.import")}>
    {#if inc.theme}
      <h2>{inc.theme.name}</h2>
      <p>{inc.theme.author} {#if inc.theme.description}<span class="hint">{inc.theme.description}</span>{/if}</p>
      {#if inc.css}
        <p class="warn">{t("studio.cssWarn")}</p>
        <details><summary>CSS</summary><pre>{[inc.theme.css, inc.theme.overlayCss].filter(Boolean).join("\n\n")}</pre></details>
      {/if}
    {:else}
      <h2>{t("studio.cannotRead")}</h2>
    {/if}
    {#if inc.errors.length || inc.warnings.length}
      <pre class="err">{[...inc.errors, ...inc.warnings].slice(0, 40).join("\n")}</pre>
      <button class="link" onclick={() => studio.copy(`The theme has problems. Fix them and send the complete JSON again:\n${[...inc.errors, ...inc.warnings].join("\n")}`)}>{t("studio.copyErrors")}</button>
    {/if}
    <div class="acts end">
      <button onclick={() => (studio.incoming = null)}>{t("common.cancel")}</button>
      {#if inc.theme && inc.css}<button onclick={() => studio.accept(false)}>{t("studio.addNoCss")}</button>{/if}
      {#if inc.theme}<button class="primary" onclick={() => studio.accept(true)}>{t("studio.add")}</button>{/if}
    </div>
  </div>
{/if}

<style>
  .studio { height: 100vh; display: grid; grid-template-columns: 214px minmax(0, 1fr) 340px; overflow: hidden; font-size: var(--t-md); }
  aside, .edit { display: flex; flex-direction: column; min-height: 0; background: var(--panel); background-image: var(--panel-image); }
  aside { border-inline-end: 1px solid var(--line); padding: 10px; gap: 10px; }
  h1 { font-size: var(--t-xl); margin: 2px 4px; }
  h2 { font-size: var(--t-lg); margin: 0 0 4px; }
  .list { flex: 1; min-height: 0; overflow-y: auto; display: grid; align-content: start; gap: 4px; }
  .row { display: flex; align-items: stretch; border-radius: var(--r-sm); border: 1px solid transparent; }
  .row.on { background: var(--active); border-color: var(--line); }
  .pick { flex: 1; min-width: 0; display: grid; gap: 3px; text-align: start; border: none; background: none; padding: 6px 8px; }
  .swatch { display: flex; height: 8px; border-radius: 2px; overflow: hidden; background: var(--panel-2); box-shadow: 0 0 0 1px var(--line); }
  .swatch i { flex: 1; }
  .nm { display: grid; min-width: 0; line-height: 1.25; }
  .nm b, .nm small { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .nm small { color: var(--muted); font-size: var(--t-xs); }
  .nm small.err { color: var(--bad); }
  .x { border: none; background: none; color: var(--muted); padding: 0 8px; font-size: var(--t-xs); }
  .acts { display: flex; flex-wrap: wrap; gap: 5px; }
  .acts.end { justify-content: flex-end; margin-top: 12px; }
  button, .file { font-size: var(--t-sm); padding: 4px 9px; }
  .file { display: inline-block; background: var(--btn-bg); border: 1px solid var(--btn-border); border-radius: var(--r-sm); cursor: pointer; }
  .file:hover, .file:focus-within { border-color: var(--gold); }
  .file input { position: absolute; width: 1px; height: 1px; opacity: 0; padding: 0; border: 0; }
  textarea { width: 100%; box-sizing: border-box; resize: vertical; font: 11px/1.45 Consolas, monospace; }
  .import { display: grid; gap: 6px; }
  main { display: grid; grid-template-rows: auto minmax(0, 1fr) auto; min-width: 0; min-height: 0; }
  .bar { padding: 8px 12px; display: grid; gap: 3px; border-bottom: 1px solid var(--line); }
  .tabs { display: flex; flex-wrap: wrap; gap: 2px; align-items: center; }
  .tabs > span { width: 104px; color: var(--muted); font-size: var(--t-xs); text-transform: uppercase; letter-spacing: 0.06em; }
  .tabs button { border: none; background: none; color: var(--muted); padding: 2px 8px; }
  .tabs button:hover { color: var(--text); }
  .tabs .on { background: var(--active); color: var(--gold); }
  .stage { padding: 16px; min-height: 0; overflow: hidden; background: repeating-conic-gradient(var(--panel-2) 0 25%, var(--bg) 0 50%) 0 0 / 24px 24px; }
  .gallery { overflow-y: auto; padding: 14px; display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 14px; align-content: start; }
  .thumb { display: grid; gap: 6px; padding: 8px; align-content: space-between; background: var(--panel); }
  .thumb > span { font-size: var(--t-xs); color: var(--muted); }
  footer { display: flex; gap: 6px; align-items: center; padding: 8px 12px; border-top: 1px solid var(--line); flex-wrap: wrap; }
  .msg { flex: 1; min-width: 0; color: var(--muted); font-size: var(--t-sm); overflow: hidden; text-overflow: ellipsis; }
  .dot { color: var(--gold); font-size: var(--t-xs); }
  .edit { border-inline-start: 1px solid var(--line); }
  .modes { display: flex; border-bottom: 1px solid var(--line); }
  .modes button { flex: 1; border: none; border-radius: 0; background: none; color: var(--muted); padding: 10px 2px; text-transform: uppercase; letter-spacing: 0.06em; font-size: var(--t-xs); }
  .modes .on { color: var(--gold); box-shadow: inset 0 -2px 0 var(--gold); }
  .body { flex: 1; min-height: 0; overflow-y: auto; padding: 10px 12px 24px; scrollbar-gutter: stable; }
  .filter { width: 100%; box-sizing: border-box; margin-bottom: 8px; }
  .meta { display: grid; gap: 4px; margin-bottom: 8px; }
  .meta label { display: grid; grid-template-columns: 92px 1fr; gap: 6px; align-items: center; font-size: var(--t-xs); color: var(--muted); }
  .meta input { font-size: var(--t-sm); min-width: 0; padding: 2px 5px; }
  details { border-top: 1px solid var(--line); padding: 4px 0; }
  details[open] { padding-bottom: 10px; }
  summary { cursor: pointer; padding: 5px 0; font-weight: 600; }
  .hint { color: var(--muted); font-size: var(--t-xs); margin: 2px 0 6px; }
  .asset { display: flex; gap: 6px; align-items: center; font-size: var(--t-xs); margin-bottom: 4px; }
  .asset img { width: 28px; height: 28px; object-fit: contain; background: var(--bg); }
  .asset code { flex: 1; overflow: hidden; text-overflow: ellipsis; }
  pre { white-space: pre-wrap; overflow-wrap: anywhere; font: 11px/1.45 Consolas, monospace; max-height: 180px; overflow-y: auto; margin: 6px 0; background: var(--bg); padding: 6px 8px; border-radius: var(--r-sm); }
  .err { color: var(--bad); }
  .warn { color: var(--gold); }
  .backdrop { position: fixed; inset: 0; background: rgb(0 0 0 / 0.6); z-index: 5; }
  .dialog { position: fixed; z-index: 6; top: 10vh; left: 50%; transform: translateX(-50%); width: min(520px, 92vw); max-height: 80vh; overflow-y: auto; padding: 16px 18px; box-shadow: var(--dialog-shadow); }
  .dialog p { margin: 4px 0; }
</style>
