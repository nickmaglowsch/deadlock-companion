<script lang="ts">
  // Parte do overlay nas configurações: liga e desliga, e explica o que o jogo precisa
  // ("Janela sem bordas" e `-condebug`), com o que o app detectou agora no console do jogo.
  // Embaixo, os timers manuais (`timers.rs`): liga e desliga e a tecla de cada um.
  import { onMount } from "svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { gamelog, keyFromEvent, keyName, timerSeconds, TIMER_KINDS, type LogStatus, type TimerKind, type TimerSettings } from "./api";

  let { enabled = $bindable(), timers = $bindable() }: { enabled: boolean; timers: TimerSettings } = $props();
  let log = $state<LogStatus | null>(null);
  /** Timer esperando a tecla nova. */
  let capturing = $state<TimerKind | null>(null);

  onMount(() => {
    gamelog.state().then((s) => (log = s.log), () => {});
    const un = gamelog.onState((s) => (log = s.log));
    return () => void un.then((f) => f());
  });

  const tone = $derived(log === "active" ? "up" : log === "missing" ? "down" : "muted");
  const mmss = (s: number) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
  const duration = (kind: TimerKind) =>
    kind === "midBoss" ? [1, 2, 3].map((k) => mmss(timerSeconds(kind, k))).join(" → ") : mmss(timerSeconds(kind));

  function setKey(kind: TimerKind, vk: number) {
    // A mesma tecla em dois timers: sai do outro.
    for (const k of TIMER_KINDS) if (k !== kind && timers.keys[k] === vk) timers.keys[k] = 0;
    timers.keys[kind] = vk;
    capturing = null;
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

<div class="overlay-settings" data-ui="settings-card">
  <label class="check"><input type="checkbox" bind:checked={enabled} /> {t("overlay.enabled")}</label>
  <ul class="muted">
    <li>{t("overlay.hintBorderless")}</li>
    <li>{t("overlay.hintCondebug")}</li>
  </ul>
  {#if log}<p class="status {tone}"><i></i>{t(`gamelog.log.${log}`)}</p>{/if}
</div>

<div class="overlay-settings" data-ui="settings-card">
  <label class="check"><input type="checkbox" bind:checked={timers.enabled} disabled={!enabled} /> {t("overlay.timers.enabled")}</label>
  <p class="muted note">{t(enabled ? "overlay.timers.hint" : "overlay.timers.needsOverlay")}</p>
  {#if enabled && timers.enabled}
    <table class="timers">
      <tbody>
        {#each TIMER_KINDS as kind (kind)}
          <tr>
            <th scope="row">{t(`overlay.timers.kind.${kind}`)}</th>
            <td class="muted">{duration(kind)}</td>
            <td>
              <button type="button" class="key" class:waiting={capturing === kind} title={t("overlay.timers.keyHint")}
                onclick={() => (capturing = capturing === kind ? null : kind)}
                onkeydown={(e) => onKey(e, kind)}
                onmousedown={(e) => onMouse(e, kind)}
                onblur={() => capturing === kind && (capturing = null)}>
                {capturing === kind ? t("overlay.timers.press") : timers.keys[kind] ? keyName(timers.keys[kind]) : t("overlay.timers.none")}
              </button>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
    <p class="muted note">{t("overlay.timers.undo")}</p>
    <p class="muted note">{t("overlay.timers.source")}</p>
  {/if}
</div>

<style>
  .overlay-settings { margin-bottom: 10px; }
  label.check { display: flex; align-items: center; gap: 6px; margin-bottom: 4px; }
  ul { margin: 0 0 6px; padding-inline-start: 18px; font-size: var(--t-xs); }
  li + li { margin-top: 2px; }
  .status { display: flex; align-items: center; gap: 6px; margin: 0; font-size: var(--t-xs); }
  .status i { width: 7px; height: 7px; border-radius: 50%; background: currentColor; flex: none; }
  .note { margin: 0 0 6px; font-size: var(--t-xs); }
  .timers { width: 100%; border-collapse: collapse; margin-bottom: 6px; font-size: var(--t-sm, 13px); }
  .timers th { text-align: start; font-weight: 500; }
  .timers td { padding: 2px 0 2px 8px; white-space: nowrap; font-variant-numeric: tabular-nums; }
  .timers td:last-child { text-align: end; }
  .key { min-width: 92px; }
  .key.waiting { outline: 1px solid var(--gold, currentColor); }
</style>
