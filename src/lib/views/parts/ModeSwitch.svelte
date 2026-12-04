<script lang="ts">
  // Seletor Normal / Street Brawl das telas de estatística (Heróis, Confrontos, Builds), lembrado nas configurações.
  import { app } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { MODES, gameMode, setMode, type GameMode } from "$lib/mode/mode";

  const label = (m: GameMode) => (m === "normal" ? t("mode.normal") : t("mode.streetBrawl"));
</script>

<div class="lc-seg" role="group" aria-label={t("mode.label")} title={t("mode.hint")}>
  {#each MODES as m (m)}
    <button class:on={gameMode() === m} aria-pressed={gameMode() === m} disabled={!app.settings} onclick={() => setMode(m)}>{label(m)}</button>
  {/each}
</div>
