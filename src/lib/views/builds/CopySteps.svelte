<script lang="ts">
  // Passo a passo para colar o código no editor de builds do Deadlock.
  import { t } from "$lib/i18n/index.svelte";
  import { builds } from "$lib/builds/state.svelte";
</script>

<aside class="lc-card steps" aria-live="polite">
  <div class="top">
    <b>{t("builds.stepsTitle")}</b>
    <button class="link" onclick={() => (builds.copied = null)} aria-label={t("builds.close")} title={t("builds.close")}>✕</button>
  </div>
  <ol>
    <li>{t("builds.step1")}</li>
    <li>{t("builds.step2")}</li>
    <li>{t("builds.step3")}</li>
    <li>{t("builds.step4")}</li>
  </ol>
  <p class="muted">{t("builds.pasteNote")}</p>
</aside>

<style>
  .steps { padding: 10px 14px; border-color: var(--gold); }
  .top { display: flex; align-items: center; justify-content: space-between; }
  .top .link { padding: 0 4px; }
  ol { margin: 6px 0; padding-inline-start: 20px; }
  li { margin: 2px 0; }
  p { margin: 0; font-size: var(--t-xs); }
</style>
