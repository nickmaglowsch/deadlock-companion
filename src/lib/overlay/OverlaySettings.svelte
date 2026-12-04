<script lang="ts">
  // Seção "Overlay na partida" das configurações: liga e desliga, o que o jogo precisa ("Janela sem
  // bordas" e `-condebug`, com o que o app detectou agora no console do jogo) e os timers manuais
  // (`timers.rs`) em cartões: cada um liga com uma tecla e desliga sem tecla (0).
  import { onMount, tick } from "svelte";
  import { t } from "$lib/i18n/index.svelte";
  import SettingsRow from "$lib/views/parts/SettingsRow.svelte";
  import TimerArt from "./TimerArt.svelte";
  import { DEFAULT_TIMERS, gamelog, keyFromEvent, keyName, timerSeconds, TIMER_KINDS, type LogStatus, type TimerKind, type TimerSettings } from "./api";

  let { enabled = $bindable(), timers = $bindable() }: { enabled: boolean; timers: TimerSettings } = $props();
  let log = $state<LogStatus | null>(null);
  /** Timer esperando a tecla nova. */
  let capturing = $state<TimerKind | null>(null);
  const keyButtons: Partial<Record<TimerKind, HTMLButtonElement>> = $state({});

  onMount(() => {
    gamelog.state().then((s) => (log = s.log), () => {});
    const un = gamelog.onState((s) => (log = s.log));
    return () => void un.then((f) => f());
  });

  const tone = $derived(log === "active" || log === "found" ? "up" : log === "missing" ? "down" : "");
  /** Os timers só funcionam com o overlay e os timers ligados. */
  const live = $derived(enabled && timers.enabled);
  const mmss = (s: number) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
  const duration = (kind: TimerKind) =>
    kind === "midBoss" ? [1, 2, 3].map((k) => mmss(timerSeconds(kind, k))).join(" → ") : mmss(timerSeconds(kind));

  function setKey(kind: TimerKind, vk: number) {
    // A mesma tecla em dois timers: sai do outro.
    if (vk) for (const k of TIMER_KINDS) if (k !== kind && timers.keys[k] === vk) timers.keys[k] = 0;
    timers.keys[kind] = vk;
    capturing = null;
  }

  /** Ligar volta à tecla padrão (se nenhum outro timer usa); sem ela, espera uma tecla. */
  async function toggle(kind: TimerKind) {
    if (timers.keys[kind] || capturing === kind) return setKey(kind, 0);
    const def = DEFAULT_TIMERS.keys[kind];
    if (def && !TIMER_KINDS.some((k) => timers.keys[k] === def)) return setKey(kind, def);
    capturing = kind;
    await tick();
    keyButtons[kind]?.focus();
  }

  function onKey(e: KeyboardEvent, kind: TimerKind) {
    if (capturing !== kind) return;
    // Esc não fecha as configurações enquanto espera a tecla.
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Escape") capturing = null;
    else if (e.key === "Delete" || e.key === "Backspace") setKey(kind, 0);
    else {
      const vk = keyFromEvent(e);
      if (vk != null) setKey(kind, vk);
    }
  }

  function onMouse(e: MouseEvent, kind: TimerKind) {
    // Botões laterais do mouse (VK_XBUTTON1 e 2).
    if (capturing !== kind || (e.button !== 3 && e.button !== 4)) return;
    e.preventDefault();
    setKey(kind, e.button === 3 ? 0x05 : 0x06);
  }
</script>

<div class="group" data-ui="settings-group">
  <SettingsRow title={t("overlay.enabled")} desc={t("settings.d.overlay")} bind:checked={enabled} />
  <SettingsRow title={t("settings.borderless")} desc={t("overlay.hintBorderless")} />
  <SettingsRow title="-condebug" desc={t("overlay.hintCondebug")} note={log ? t(`gamelog.log.${log}`) : ""} {tone} />
</div>

<div class="group" data-ui="settings-group">
  <SettingsRow title={t("overlay.timers.enabled")} desc={t(enabled ? "overlay.timers.hint" : "overlay.timers.needsOverlay")} bind:checked={timers.enabled} disabled={!enabled} />
</div>

<div class="gallery">
  {#each TIMER_KINDS as kind (kind)}
    {@const on = !!timers.keys[kind] || capturing === kind}
    <section class="card" class:on={on && live} class:off={!live} data-ui="settings-card">
      <div class="art"><TimerArt {kind} time={mmss(timerSeconds(kind))} /></div>
      <div class="text"><b>{t(`overlay.timers.kind.${kind}`)}</b><span>{t("settings.timerBack", { time: duration(kind) })}</span></div>
      {#if on}
        <div class="key">
          <span>{t("settings.timerKey")}</span>
          <button type="button" bind:this={keyButtons[kind]} class:waiting={capturing === kind} disabled={!live} title={t("overlay.timers.keyHint")}
            onclick={() => (capturing = capturing === kind ? null : kind)}
            onkeydown={(e) => onKey(e, kind)}
            onmousedown={(e) => onMouse(e, kind)}
            onblur={() => capturing === kind && (capturing = null)}>
            {capturing === kind ? t("overlay.timers.press") : keyName(timers.keys[kind])}
          </button>
        </div>
      {/if}
      <button type="button" class="switch" aria-pressed={on} disabled={!live} onclick={() => toggle(kind)}>{t(on ? "settings.on" : "settings.off")}</button>
    </section>
  {/each}
</div>

<div class="notes muted">
  <p>{t("overlay.timers.keyHint")}</p>
  <p>{t("overlay.timers.undo")}</p>
  <p>{t("overlay.timers.source")}</p>
</div>

<style>
  .gallery { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 10px; }
  @media (max-width: 640px) { .gallery { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
  .card { display: flex; flex-direction: column; min-width: 0; background: var(--panel); background-image: var(--panel-image); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); overflow: hidden; transition: opacity var(--speed); }
  .card.on { background-color: color-mix(in srgb, var(--good) 5%, var(--panel)); }
  .card.off { opacity: 0.55; }
  .art { aspect-ratio: 200 / 88; opacity: 0.55; filter: saturate(0.4); transition: opacity var(--speed), filter var(--speed); }
  .on .art { opacity: 1; filter: none; }
  .text { flex: 1; display: grid; align-content: start; gap: 2px; padding: 8px 12px 4px; }
  b { font-size: var(--t-md); line-height: 1.3; }
  .text span { color: var(--muted); font-size: var(--t-xs); line-height: 1.35; font-variant-numeric: tabular-nums; }
  .key { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 4px 12px 0; font-size: var(--t-sm); color: var(--muted); }
  .key button { min-width: 0; max-width: 70%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--t-sm); padding: 3px 10px; font-weight: 600; }
  .key button.waiting { border-color: var(--gold); color: var(--gold); }
  .switch { margin: 8px 12px 12px; padding: 6px 8px; border: none; border-radius: var(--r-sm); background: var(--panel-2); color: var(--muted); font-size: var(--t-sm); font-weight: 600; box-shadow: inset 0 0 0 1px var(--line); }
  .on .switch { background: color-mix(in srgb, var(--good) 20%, transparent); color: var(--good); box-shadow: none; }
  .switch:hover:not(:disabled) { box-shadow: inset 0 0 0 1px currentColor; }
  .notes { display: grid; gap: 4px; font-size: var(--t-xs); line-height: 1.4; }
  .notes p { margin: 0; }
</style>
