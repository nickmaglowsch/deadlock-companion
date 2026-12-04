<script lang="ts">
  // Minhas builds (F4): as variações salvas do herói (arquivo do app, `my-builds.json`), com o WR de cada
  // item na fase e a diferença para a build sugerida por WR, o editor (nome, adicionar, tirar, reordenar e
  // trocar de parte) e "Copiar build" com o mesmo código e passo a passo da sugerida.
  import { i18n, pct, pts, t } from "$lib/i18n/index.svelte";
  import { builds } from "$lib/builds/state.svelte";
  import { mine, saveSuggested } from "$lib/builds/mine.svelte";
  import { MAX_SECTION, MY_BUILDS_FULL, SECTIONS, type ItemCompare, type SectionKey } from "$lib/builds/api";
  import ItemIcon from "./ItemIcon.svelte";
  import CopyButton from "./CopyButton.svelte";
  import ItemPicker from "./ItemPicker.svelte";

  let confirmDelete = $state(false);

  const view = $derived(mine.view?.heroId === builds.heroId ? mine.view : null);
  const b = $derived(view ? mine.current : null);
  const bySection = $derived(new Map((b?.compare?.sections ?? []).map((s) => [s.key, s])));
  const inBuild = $derived(new Set(b ? SECTIONS.flatMap((k) => b.sections[k]) : []));
  const full = $derived(!!view && view.builds.length >= view.max);
  const errorText = $derived(
    mine.error === MY_BUILDS_FULL ? t("builds.mine.full", { max: view?.max ?? 20 }) : mine.error ? t("common.error", { error: mine.error }) : null,
  );
  const date = (unix: number) => new Date(unix * 1000).toLocaleDateString(i18n.tag, { dateStyle: "medium" });

  const sectionName = (k: SectionKey) => (k === "situational" ? t("builds.mine.situational") : t(`builds.${k}`));
  const itemOf = (key: SectionKey, id: number) => bySection.get(key)?.items.find((i) => i.id === id) ?? null;
  /** Verde/vermelho a partir de 1 ponto de diferença. */
  const tone = (d: number | null | undefined) => (d == null ? "muted" : d >= 1 ? "up" : d <= -1 ? "down" : "muted");
  function note(c: ItemCompare | null): string {
    if (!b?.compare) return "";
    if (!c || c.wr == null || !c.phase) return t("builds.mine.noSample");
    const text = t("builds.mine.itemStats", { wr: pct(c.wr), phase: t(`builds.${c.phase}`), pick: pct(c.pick ?? 0), delta: c.delta == null ? "—" : pts(c.delta, 1) });
    return c.inDefault ? `${text}\n${t("builds.mine.inDefault")}` : text;
  }

  function select(id: number) {
    mine.selected = id;
    mine.stopEditing();
    confirmDelete = false;
  }

  function toggleEdit() {
    if (mine.editing) mine.stopEditing();
    else mine.editing = true;
  }

  // ---------- editor: cada ação grava na hora

  function mark(section: SectionKey, index: number) {
    const m = mine.marked;
    mine.marked = m && m.section === section && m.index === index ? null : { section, index };
    mine.adding = null;
  }

  function move(dir: -1 | 1) {
    const m = mine.marked;
    if (!m || !b) return;
    const j = m.index + dir;
    if (j < 0 || j >= b.sections[m.section].length) return;
    mine.edit((s) => {
      const a = s[m.section];
      [a[m.index], a[j]] = [a[j], a[m.index]];
    });
    mine.marked = { section: m.section, index: j };
  }

  function moveTo(target: SectionKey) {
    const m = mine.marked;
    if (!m || !b || target === m.section || b.sections[target].length >= MAX_SECTION) return;
    const index = b.sections[target].length;
    mine.edit((s) => {
      const [id] = s[m.section].splice(m.index, 1);
      if (id != null) s[target].push(id);
    });
    mine.marked = { section: target, index };
  }

  function removeMarked() {
    const m = mine.marked;
    if (!m) return;
    mine.edit((s) => void s[m.section].splice(m.index, 1));
    mine.marked = null;
  }

  function add(id: number) {
    const key = mine.adding;
    if (!key || inBuild.has(id)) return;
    mine.edit((s) => void s[key].push(id));
  }

  function openPicker(key: SectionKey) {
    mine.adding = mine.adding === key ? null : key;
    mine.marked = null;
  }

  const marked = $derived(mine.marked && b ? (b.sections[mine.marked.section][mine.marked.index] ?? null) : null);
</script>

<section class="lc-card mine">
  <div class="head">
    <div>
      <div class="lc-label">{t("builds.mine.title")}</div>
      <small class="muted">{t("builds.mine.hint")}</small>
    </div>
    {#if b?.code}<CopyButton code={b.code} id={`mine:${b.id}`} primary />{/if}
  </div>

  {#if errorText}<p class="down">{errorText}</p>{/if}

  {#if !view}
    {#if !mine.error}<p class="muted">{t("common.loading")}</p>{/if}
  {:else if !view.builds.length}
    <div class="empty">
      <p class="muted">{t("builds.mine.empty")}</p>
      {#if builds.heroId != null}
        <button onclick={() => saveSuggested(builds.heroId!, builds.metric)}>{t("builds.mine.fromSuggested", { metric: builds.metric.toUpperCase() })}</button>
      {/if}
    </div>
  {:else}
    <div class="tabs" role="tablist" aria-label={t("builds.mine.title")}>
      {#each view.builds as v (v.id)}
        <button role="tab" class:on={v.id === b?.id} aria-selected={v.id === b?.id} onclick={() => select(v.id)} dir="auto" title={v.name}>{v.name}</button>
      {/each}
    </div>

    {#if b}
      <div class="bar">
        {#if mine.editing}
          <label class="name">
            <span class="muted">{t("builds.mine.name")}</span>
            <input value={b.name} maxlength="40" dir="auto" onchange={(e) => mine.rename(e.currentTarget.value)}
              onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()} />
          </label>
        {:else if b.compare?.wr != null}
          <span class="summary">
            {t("builds.mine.summary", { wr: pct(b.compare.wr), base: b.compare.base == null ? "—" : pct(b.compare.base) })}
            {#if b.compare.delta != null}<b class={tone(b.compare.delta)}>{pts(b.compare.delta, 1)}</b>{/if}
          </span>
        {:else if !b.compare}
          <span class="muted summary">{t("builds.mine.noStats")}</span>
        {/if}
        <div class="actions">
          <button class="link" onclick={toggleEdit} aria-pressed={mine.editing}>{mine.editing ? t("builds.mine.done") : t("builds.mine.edit")}</button>
          <button class="link" onclick={() => mine.duplicate(b, t("builds.mine.copyName", { name: b.name }))} disabled={full}
            title={full ? t("builds.mine.full", { max: view.max }) : ""}>{t("builds.mine.duplicate")}</button>
          {#if confirmDelete}
            <button class="link down" onclick={() => { confirmDelete = false; void mine.remove(b.id); }}>{t("builds.mine.confirmDelete")}</button>
            <button class="link" onclick={() => (confirmDelete = false)}>{t("common.cancel")}</button>
          {:else}
            <button class="link" onclick={() => (confirmDelete = true)}>{t("builds.mine.delete")}</button>
          {/if}
        </div>
      </div>

      <div class="cats">
        {#each SECTIONS as key (key)}
          {@const ids = b.sections[key]}
          {@const sc = bySection.get(key)}
          {#if ids.length || mine.editing}
            <div class="cat" class:optional={key === "situational"}>
              <div class="cname">
                <span>{sectionName(key)}{sc?.wr != null ? ` · WR ${pct(sc.wr)}` : ""}</span>
                {#if sc?.delta != null}<span class="delta {tone(sc.delta)}" title={t("builds.mine.sectionBase", { base: pct(sc.base ?? 0) })}>{pts(sc.delta, 1)}</span>{/if}
              </div>
              <div class="items">
                {#each ids as id, i}
                  {@const c = itemOf(key, id)}
                  {#if mine.editing}
                    <button class="slot" class:marked={mine.marked?.section === key && mine.marked.index === i} onclick={() => mark(key, i)}
                      aria-pressed={mine.marked?.section === key && mine.marked.index === i}
                      aria-label={builds.itemById.get(id)?.name ?? `#${id}`}>
                      <ItemIcon item={builds.itemById.get(id)} {id} note={note(c)} size={36} />
                      <span class="delta {tone(c?.delta)}">{c?.delta != null ? pts(c.delta, 1) : "—"}</span>
                    </button>
                  {:else}
                    <span class="slot">
                      <ItemIcon item={builds.itemById.get(id)} {id} note={note(c)} size={36} />
                      {#if b.compare}<span class="delta {tone(c?.delta)}">{c?.delta != null ? pts(c.delta, 1) : "—"}</span>{/if}
                    </span>
                  {/if}
                {/each}
                {#if mine.editing}
                  <button class="add" class:on={mine.adding === key} onclick={() => openPicker(key)} disabled={ids.length >= MAX_SECTION}
                    title={ids.length >= MAX_SECTION ? t("builds.mine.sectionFull", { max: MAX_SECTION }) : t("builds.mine.addTo", { section: sectionName(key) })}
                    aria-label={t("builds.mine.addTo", { section: sectionName(key) })}>+</button>
                {/if}
              </div>
            </div>
          {/if}
        {/each}
      </div>

      {#if mine.editing && mine.marked && marked != null}
        {@const m = mine.marked}
        <div class="tools" role="toolbar" aria-label={builds.itemById.get(marked)?.name ?? `#${marked}`}>
          <b>{builds.itemById.get(marked)?.name ?? `#${marked}`}</b>
          <button onclick={() => move(-1)} disabled={m.index === 0} title={t("builds.mine.moveLeft")} aria-label={t("builds.mine.moveLeft")}>◀</button>
          <button onclick={() => move(1)} disabled={m.index >= b.sections[m.section].length - 1} title={t("builds.mine.moveRight")} aria-label={t("builds.mine.moveRight")}>▶</button>
          <label>
            <span class="muted">{t("builds.mine.moveTo")}</span>
            <select value={m.section} onchange={(e) => moveTo(e.currentTarget.value as SectionKey)}>
              {#each SECTIONS as k (k)}<option value={k}>{sectionName(k)}</option>{/each}
            </select>
          </label>
          <button class="down" onclick={removeMarked}>{t("builds.mine.remove")}</button>
        </div>
      {/if}

      {#if mine.editing && mine.adding}
        <ItemPicker section={mine.adding} exclude={inBuild} full={b.sections[mine.adding].length >= MAX_SECTION} onpick={add} onclose={() => (mine.adding = null)} />
      {/if}

      <p class="muted note">
        {#if b.compare}{t("builds.mine.deltaNote")}{/if}
        {#if b.abilities.length}{t("builds.mine.abilitiesKept")}{/if}
        {#if b.savedAt}{t("builds.mine.savedAt", { date: date(b.savedAt) })}{/if}
      </p>
    {/if}
  {/if}
</section>

<style>
  .mine { padding: 10px 12px; }
  .head { display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; margin-bottom: 8px; }
  .head small { font-size: var(--t-xs); }
  .empty { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  .tabs { display: flex; flex-wrap: wrap; gap: 4px; margin-bottom: 8px; }
  .tabs button { max-width: 220px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--t-xs); padding: 3px 10px; unicode-bidi: plaintext; }
  .tabs button.on { border-color: var(--gold); color: var(--gold); }
  .bar { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; margin-bottom: 8px; }
  .name { display: flex; align-items: center; gap: 6px; font-size: var(--t-xs); }
  .name input { width: 240px; }
  .summary { font-size: var(--t-sm, var(--t-xs)); }
  .summary b { margin-inline-start: 4px; }
  .actions { display: flex; gap: 10px; margin-inline-start: auto; }
  .actions .link { padding: 0; }
  .cats { display: flex; flex-wrap: wrap; gap: 10px; }
  .cat { display: grid; gap: 4px; padding: 6px 8px; border: 1px solid var(--line); border-radius: var(--r-sm); background: var(--panel-2); align-content: start; }
  .cat.optional { border-style: dashed; }
  .cname { font-size: var(--t-xs); font-weight: 600; white-space: nowrap; display: flex; gap: 6px; align-items: baseline; }
  .items { display: flex; flex-wrap: wrap; gap: 4px; align-items: flex-start; }
  .slot { display: grid; justify-items: center; gap: 1px; padding: 0; background: none; border: 1px solid transparent; border-radius: var(--r-sm); }
  button.slot { cursor: pointer; padding: 1px; }
  button.slot.marked { border-color: var(--gold); background: color-mix(in srgb, var(--gold) 15%, transparent); }
  .delta { font-size: var(--t-2xs); font-weight: 600; font-variant-numeric: tabular-nums; }
  .add { width: 36px; height: 36px; padding: 0; font-size: var(--t-lg, 18px); border-style: dashed; }
  .add.on { border-color: var(--gold); color: var(--gold); }
  .tools { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; margin-top: 10px; padding: 6px 8px; border: 1px solid var(--line); border-radius: var(--r-sm); }
  .tools label { display: flex; align-items: center; gap: 6px; font-size: var(--t-xs); }
  .note { margin: 8px 0 0; font-size: var(--t-2xs); }
  p { margin: 0; }
</style>
