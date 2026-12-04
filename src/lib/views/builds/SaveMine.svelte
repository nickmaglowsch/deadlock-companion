<script lang="ts">
  // "Salvar como minha": cria uma variação em Minhas builds a partir desta build (sugerida ou da comunidade).
  import { t } from "$lib/i18n/index.svelte";
  import { builds } from "$lib/builds/state.svelte";
  import { mine } from "$lib/builds/mine.svelte";
  import type { BuildSource } from "$lib/builds/api";

  let { source, name, compact = false }: { source: BuildSource; name: string; compact?: boolean } = $props();
  let state = $state<"idle" | "busy" | "done">("idle");

  async function save() {
    const heroId = builds.heroId;
    if (heroId == null) return;
    state = "busy";
    const ok = await mine.importFrom(heroId, source, name);
    state = ok ? "done" : "idle";
    if (ok) setTimeout(() => (state = "idle"), 2500);
  }
</script>

<button class="save" onclick={save} disabled={state === "busy"} title={t("builds.mine.saveHint")}>
  {state === "done" ? `✓ ${t("builds.mine.savedOk")}` : compact ? t("common.save") : t("builds.mine.saveAsMine")}
</button>

<style>
  .save { white-space: nowrap; }
</style>
