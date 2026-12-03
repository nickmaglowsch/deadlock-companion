<script lang="ts">
  // Parte do overlay nas configurações: liga e desliga, e explica o que o jogo precisa
  // ("Janela sem bordas" e `-condebug`), com o que o app detectou agora no console do jogo.
  import { onMount } from "svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { gamelog, type LogStatus } from "./api";

  let { enabled = $bindable() }: { enabled: boolean } = $props();
  let log = $state<LogStatus | null>(null);

  onMount(() => {
    gamelog.state().then((s) => (log = s.log), () => {});
    const un = gamelog.onState((s) => (log = s.log));
    return () => void un.then((f) => f());
  });

  const tone = $derived(log === "active" ? "up" : log === "missing" ? "down" : "muted");
</script>

<div class="overlay-settings" data-ui="settings-card">
  <label class="check"><input type="checkbox" bind:checked={enabled} /> {t("overlay.enabled")}</label>
  <ul class="muted">
    <li>{t("overlay.hintBorderless")}</li>
    <li>{t("overlay.hintCondebug")}</li>
  </ul>
  {#if log}<p class="status {tone}"><i></i>{t(`gamelog.log.${log}`)}</p>{/if}
</div>

<style>
  .overlay-settings { margin-bottom: 10px; }
  label.check { display: flex; align-items: center; gap: 6px; margin-bottom: 4px; }
  ul { margin: 0 0 6px; padding-inline-start: 18px; font-size: var(--t-xs); }
  li + li { margin-top: 2px; }
  .status { display: flex; align-items: center; gap: 6px; margin: 0; font-size: var(--t-xs); }
  .status i { width: 7px; height: 7px; border-radius: 50%; background: currentColor; flex: none; }
</style>
