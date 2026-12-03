<script lang="ts">
  // Placar: os dois times, só heróis e números (privacidade: nada de nomes, perfis ou ids).
  import { app } from "$lib/app.svelte";
  import { num } from "$lib/api";
  import { t } from "$lib/i18n/index.svelte";
  import type { MatchData } from "$lib/match/api";

  let { data }: { data: MatchData } = $props();

  const me = $derived(data.me != null ? data.players[data.me] : null);
  const myTeam = $derived(me?.team ?? 0);
  const teams = $derived(
    [myTeam, 1 - myTeam].map((team) => {
      const players = data.players.filter((p) => p.team === team).sort((a, b) => b.netWorth - a.netWorth);
      return {
        team,
        won: team === data.winningTeam,
        players,
        souls: players.reduce((s, p) => s + p.netWorth, 0),
      };
    }),
  );
</script>

{#each teams as tm (tm.team)}
  <section class="lc-card">
    <div class="title">
      <span class="lc-label">{me ? (tm.team === myTeam ? t("match.team.yours") : t("match.team.enemy")) : t("match.team.n", { n: tm.team + 1 })}</span>
      <span class:up={tm.won} class:down={!tm.won}>{tm.won ? t("home.win") : t("home.loss")}</span>
      <span class="muted">{num(tm.souls)} {t("home.souls")}</span>
    </div>
    <table>
      <thead>
        <tr>
          <th>{t("heroes.hero")}</th><th>{t("heroes.kda")}</th><th>{t("match.col.souls")}</th><th>{t("match.col.lhDn")}</th>
          <th>{t("match.col.damage")}</th><th>{t("match.col.healing")}</th><th>{t("match.col.level")}</th>
        </tr>
      </thead>
      <tbody>
        {#each tm.players as p (p.slot)}
          {@const hero = app.heroById.get(p.heroId)}
          <tr class:me={p === me}>
            <td class="hero">
              {#if hero?.icon}<img src={hero.icon} alt="" />{:else}<span class="ph"></span>{/if}
              <span>{hero?.name ?? `#${p.heroId}`}</span>
              {#if p === me}<span class="tag">{t("match.you")}</span>{/if}
              {#if p.mvpRank}<span class="mvp" class:first={p.mvpRank === 1} title={t("match.mvpHint")}>{p.mvpRank === 1 ? t("match.mvp") : `#${p.mvpRank}`}</span>{/if}
            </td>
            <td>{p.kills}/{p.deaths}/{p.assists}</td>
            <td>{num(p.netWorth)}</td>
            <td>{num(p.lastHits)}/{num(p.denies)}</td>
            <td>{num(p.damage)}</td>
            <td>{num(p.healing)}</td>
            <td>{p.level}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </section>
{/each}
<p class="muted privacy">{t("match.privacy")}</p>

<style>
  section { padding: 10px 14px; margin-bottom: 12px; }
  .title { display: flex; align-items: baseline; gap: 10px; margin-bottom: 6px; }
  .title .muted { margin-inline-start: auto; font-size: var(--t-sm); }
  table { width: 100%; border-collapse: collapse; }
  th { font-size: var(--t-2xs); font-weight: 600; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); text-align: end; padding: 4px 6px; }
  td { padding: 3px 6px; text-align: end; border-top: 1px solid var(--line); white-space: nowrap; }
  th:first-child, td:first-child { text-align: start; }
  tr.me td { background: color-mix(in srgb, var(--gold) 10%, transparent); }
  .hero { display: flex; align-items: center; gap: 8px; font-weight: 600; }
  .hero img, .ph { width: 24px; height: 24px; border-radius: 50%; object-fit: cover; background: var(--panel-2); }
  .tag, .mvp { font-size: var(--t-2xs); font-weight: 700; padding: 0 6px; border-radius: var(--r-pill, 99px); border: 1px solid var(--line); color: var(--muted); }
  .tag { color: var(--gold); border-color: var(--gold); }
  .mvp.first { color: var(--on-accent, #000); background: var(--gold); border-color: var(--gold); }
  .privacy { font-size: var(--t-xs); text-align: center; }
</style>
