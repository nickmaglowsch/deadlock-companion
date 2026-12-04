<script lang="ts">
  // Janela do overlay na partida: transparente, por cima do jogo e clique-através (`overlay.rs`).
  // Mostra o herói, a fase, um relógio estimado (desde `GameInProgress` no console) e a checklist
  // da build: os itens mais comprados da fase atual e da próxima, com o win rate. Nada é lido do
  // jogo além do console (`gamelog.rs`); almas e itens comprados não são conhecidos. Em cima, os
  // timers manuais (`timers.rs`): urna, acampamentos e Mid Boss, marcados por tecla pelo jogador.
  import { onMount } from "svelte";
  import { api, pct, winRate, type Hero, type Rank } from "$lib/api";
  import { setLocale, t } from "$lib/i18n/index.svelte";
  import { devBrowser, preview } from "$lib/env";
  import { clock, currentPhase, gamelog, timers, TIMER_READY_MS, type GameState, type OverlayBuild, type Timer } from "./api";

  let game = $state<GameState | null>(null);
  let visible = $state(true);
  let build = $state.raw<OverlayBuild | null>(null);
  let buildError = $state(false);
  let heroes = $state.raw<Hero[]>([]);
  let ranks = $state.raw<Rank[]>([]);
  let now = $state(Date.now());
  let running = $state.raw<Timer[]>([]);

  onMount(() => {
    // Na prévia do estúdio o cenário é do estúdio (`Frame.svelte`): o fundo de teste fica só no navegador.
    if (devBrowser && !preview) document.documentElement.classList.add("overlay-dev");
    let locale = "";
    const loadNames = () => {
      api.heroes().then((h) => (heroes = h), () => {});
      api.ranks().then((r) => (ranks = r), () => {});
    };
    api.status().then(async (s) => {
      locale = s.locale;
      await setLocale(s.locale);
      loadNames();
    }, () => {});
    gamelog.state().then((s) => void (game ??= s), () => {});
    gamelog.visible().then((v) => (visible = v), () => {});
    timers.list().then((l) => (running = l), () => {});
    const uns = [
      gamelog.onState((s) => (game = s)),
      gamelog.onVisible((v) => (visible = v)),
      timers.onChange((l) => (running = l)),
      api.onStatus((s) => {
        if (s.locale === locale) return;
        locale = s.locale;
        void setLocale(s.locale).then(loadNames);
      }),
    ];
    // Quatro vezes por segundo: as contagens dos timers viram o segundo na hora certa.
    const timer = setInterval(() => (now = Date.now()), 250);
    return () => {
      clearInterval(timer);
      uns.forEach((u) => u.then((f) => f()));
    };
  });

  // Herói novo: a checklist dele (o backend guarda em cache; ao trocar o elo, a próxima partida pega).
  $effect(() => {
    const id = game?.heroId;
    if (id == null || build?.heroId === id) return;
    buildError = false;
    gamelog.build(id).then((b) => (build = b), () => (buildError = true));
  });

  const hero = $derived(game?.heroId != null ? heroes.find((h) => h.id === game!.heroId) : undefined);
  const elapsed = $derived(game?.phase === "inProgress" && game.since != null ? Math.max(0, (now - game.since) / 1000) : null);
  const phases = $derived(build && build.heroId === game?.heroId ? build.phases : []);
  const cur = $derived(currentPhase(phases, elapsed));
  const shown = $derived(phases.slice(cur, cur + 2));
  const rank = $derived(ranks.find((r) => r.tier === build?.rankTier));
  const counting = $derived(running.filter((x) => now < x.ends + TIMER_READY_MS));
  const range = (p: { fromS: number; toS: number | null }) =>
    p.toS == null ? t("overlay.rangeLate", { from: p.fromS / 60 }) : t("overlay.range", { from: p.fromS / 60, to: p.toS / 60 });
</script>

{#if game?.inMatch || devBrowser || preview}
  <div class="stack" class:hidden={!visible}>
  {#if counting.length}
    <aside class="panel timers" data-ui="o-timers">
      <ul>
        {#each counting as x (x.id)}
          {@const left = Math.ceil((x.ends - now) / 1000)}
          <li class:ready={left <= 0}>
            <span class="name">{t(`overlay.timers.kind.${x.kind}`)}</span>
            <b>{left > 0 ? clock(left) : t("overlay.timers.ready")}</b>
          </li>
        {/each}
      </ul>
    </aside>
  {/if}
  <aside class="panel" data-ui="o-build">
    <header>
      {#if hero?.icon}<img class="hero" src={hero.icon} alt="" />{/if}
      <div class="who">
        <b>{hero?.name ?? t("overlay.noHero")}</b>
        <span>{t(`gamelog.phase.${game?.phase ?? "idle"}`)}</span>
      </div>
      <time title={t("overlay.clockHint")}>{elapsed != null ? clock(elapsed) : "–:––"}</time>
    </header>
    {#if game?.heroId == null}
      <p class="note">{t("overlay.noHeroHint")}</p>
    {:else if buildError}
      <p class="note">{t("overlay.noData")}</p>
    {:else if !shown.length}
      <p class="note">{t("common.loading")}</p>
    {:else}
      {#each shown as p, i (p.key)}
        <section class:next={i > 0}>
          <h4>{t(i === 0 ? "overlay.now" : "overlay.next")} <span>{range(p)}</span></h4>
          {#if p.items.length}
            <ul>
              {#each p.items as it (it.id)}
                {@const wr = winRate(it.wins, it.matches)}
                <li class={it.slot ?? ""}>
                  {#if it.image}<img src={it.image} alt="" />{:else}<i></i>{/if}
                  <span class="name">{it.name}</span>
                  <b class:up={wr >= 50} class:down={wr < 50}>{pct(wr)}</b>
                </li>
              {/each}
            </ul>
          {:else}
            <p class="note">{t("overlay.noData")}</p>
          {/if}
        </section>
      {/each}
      <footer>{t("overlay.scope", { rank: rank?.name ?? String(build?.rankTier ?? "") })}</footer>
    {/if}
  </aside>
  </div>
{/if}

<style>
  :global(html.overlay.overlay-dev body) { background: radial-gradient(ellipse at 30% 40%, #3a3f2e 0%, #1b1e16 45%, #0b0c09 100%); min-height: 100vh; }
  :global(html.overlay body) { overflow: hidden; }
  .stack { --k: var(--o-scale, 1); position: fixed; inset-inline-end: 1.2vw; top: 24vh; display: grid; gap: calc(6px * var(--k)); width: calc(232px * var(--k)); pointer-events: none; }
  .stack.hidden { visibility: hidden; }
  .panel {
    --k: var(--o-scale, 1);
    padding: calc(8px * var(--k)) calc(10px * var(--k));
    font-family: var(--o-font); font-weight: var(--o-weight); font-size: calc(12px * var(--k)); line-height: 1.3; color: var(--o-text);
    background: color-mix(in srgb, var(--o-bg) calc(84% * var(--o-op, 1)), transparent);
    border: var(--o-bw) solid var(--o-border); border-radius: var(--o-r); box-shadow: var(--o-shadow);
    pointer-events: none; user-select: none;
  }
  header { display: flex; align-items: center; gap: calc(8px * var(--k)); padding-bottom: calc(6px * var(--k)); border-bottom: 1px solid color-mix(in srgb, var(--o-border) 60%, transparent); }
  .hero { width: calc(30px * var(--k)); height: calc(30px * var(--k)); border-radius: 50%; object-fit: cover; border: 1px solid var(--o-accent); }
  .who { display: grid; min-width: 0; flex: 1; }
  .who b { color: var(--o-accent); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .who span { font-size: 0.85em; color: var(--o-muted); }
  time { font-size: 1.25em; font-variant-numeric: tabular-nums; color: var(--o-text); }
  section { margin-top: calc(6px * var(--k)); }
  section.next { opacity: 0.8; }
  h4 { display: flex; justify-content: space-between; margin: 0 0 calc(3px * var(--k)); font-size: 0.8em; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; color: var(--o-accent); }
  h4 span { color: var(--o-muted); font-weight: 600; letter-spacing: 0; text-transform: none; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: calc(2px * var(--k)); }
  li { display: grid; grid-template-columns: calc(20px * var(--k)) 1fr auto; align-items: center; gap: calc(6px * var(--k)); }
  li img, li i { width: calc(20px * var(--k)); height: calc(20px * var(--k)); border-radius: 3px; background: color-mix(in srgb, var(--o-muted) 25%, transparent); }
  li.weapon img { background: #c97a2c55; }
  li.vitality img { background: #6fae3a55; }
  li.spirit img { background: #9a5fd055; }
  .name { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  li b { font-variant-numeric: tabular-nums; font-size: 0.92em; }
  .up { color: var(--o-good); }
  .down { color: var(--o-bad); }
  .note { margin: calc(6px * var(--k)) 0 0; color: var(--o-muted); }
  footer { margin-top: calc(6px * var(--k)); font-size: 0.78em; color: var(--o-muted); }
  .timers { padding-block: calc(5px * var(--k)); }
  .timers li { grid-template-columns: 1fr auto; }
  .timers b { font-size: 1.1em; font-variant-numeric: tabular-nums; }
  .timers li.ready b { color: var(--o-good); }
  .timers li.ready .name { color: var(--o-accent); }
</style>
