<script lang="ts">
  // Mortes: quando, quem matou (o herói) e quanto tempo ficou fora, agrupadas pela fase da partida.
  import { app } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import type { MatchPlayer } from "$lib/match/api";
  import { clock, phaseOf, PHASES, topKiller } from "$lib/match/calc";

  let { me }: { me: MatchPlayer } = $props();

  const deaths = $derived([...me.deathList].sort((a, b) => a.t - b.t));
  const dead = $derived(deaths.reduce((s, d) => s + d.respawnS, 0));
  const top = $derived(topKiller(deaths));
  const groups = $derived(PHASES.map((phase) => ({ phase, deaths: deaths.filter((d) => phaseOf(d.t) === phase) })));
  const heroName = (id: number) => app.heroById.get(id)?.name ?? `#${id}`;
</script>

<section class="lc-card">
  {#if !deaths.length}
    <p class="muted">{t("match.deaths.none")}</p>
  {:else}
    <div class="lc-stats">
      <div><b>{deaths.length}</b><span>{t("match.metric.deaths")}</span></div>
      <div><b>{clock(dead)}</b><span>{t("match.deaths.timeDead")}</span></div>
      {#each groups as g (g.phase)}
        <div><b>{g.deaths.length}</b><span>{t(`match.phase.${g.phase}`)}</span></div>
      {/each}
    </div>
    {#if top && top.count > 1}
      <p class="top">{t("match.deaths.topKiller", { hero: heroName(top.hero), count: top.count })}</p>
    {/if}
  {/if}
</section>

{#each groups as g (g.phase)}
  {#if g.deaths.length}
    <section class="lc-card">
      <div class="lc-label">{t(`match.phase.${g.phase}`)}</div>
      {#each g.deaths as d, i (i)}
        {@const hero = d.killerHero != null ? app.heroById.get(d.killerHero) : undefined}
        <div class="row">
          <span class="time">{clock(d.t)}</span>
          {#if d.killerHero != null}
            {#if hero?.icon}<img src={hero.icon} alt="" />{:else}<span class="ph"></span>{/if}
            <span>{t("match.deaths.killer", { hero: heroName(d.killerHero) })}</span>
          {:else}
            <span class="ph"></span>
            <span class="muted">{t("match.deaths.noKiller")}</span>
          {/if}
          <span class="muted respawn">{t("match.deaths.respawn", { time: clock(d.respawnS) })}</span>
        </div>
      {/each}
    </section>
  {/if}
{/each}

<style>
  section { padding: 12px 14px; margin-bottom: 12px; }
  .top { margin: 10px 0 0; text-align: center; }
  .row { display: grid; grid-template-columns: 48px 24px 1fr auto; align-items: center; gap: 10px; padding: 4px 0; border-top: 1px solid var(--line); }
  .lc-label + .row { border-top: none; margin-top: 4px; }
  .time { font-weight: 600; }
  .row img, .ph { width: 24px; height: 24px; border-radius: 50%; object-fit: cover; background: var(--panel-2); }
  .respawn { font-size: var(--t-xs); }
</style>
