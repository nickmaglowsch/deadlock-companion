<script lang="ts">
  // Seletor de fila das suas partidas (Início e Perfil): todas, ranqueadas, casuais ou Street Brawl. Fica salvo.
  import { app } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { QUEUES, queue, setQueue } from "$lib/queue/queue";
</script>

<div class="lc-seg" role="group" aria-label={t("queue.label")} title={t("queue.hint")}>
  {#each QUEUES as q (q)}
    <button class:on={queue() === q} aria-pressed={queue() === q} disabled={!app.settings} onclick={() => setQueue(q)}>{t(`queue.${q}`)}</button>
  {/each}
</div>
