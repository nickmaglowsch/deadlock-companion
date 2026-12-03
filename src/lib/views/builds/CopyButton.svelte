<script lang="ts">
  // Botão "Copiar build": põe o código `KLUv…` no clipboard (só no clique) e abre o passo a passo.
  import { t } from "$lib/i18n/index.svelte";
  import { builds } from "$lib/builds/state.svelte";
  import { copyText } from "$lib/builds/clipboard";

  let { code, id, primary = false }: { code: string; id: string; primary?: boolean } = $props();
  let failed = $state(false);

  async function copy() {
    const ok = await copyText(code);
    failed = !ok;
    builds.copied = ok ? id : null;
  }
</script>

<button class:primary class="copy" onclick={copy} title={failed ? t("builds.copyFailed") : t("builds.copyHint")}>
  {builds.copied === id ? `✓ ${t("builds.copied")}` : failed ? t("builds.copyFailed") : t("builds.copy")}
</button>

<style>
  .copy { white-space: nowrap; }
</style>
