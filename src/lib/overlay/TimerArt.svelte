<script lang="ts">
  // Desenho de cada timer no cartão das configurações: formas simples nas cores do tema (nada de arte
  // do jogo) e a contagem como o overlay mostra. Sem texto traduzível: só o tempo.
  import type { TimerKind } from "./api";

  let { kind, time }: { kind: TimerKind; time: string } = $props();
  /** Bichos do acampamento: quantos e de que tamanho. */
  const CAMP: Partial<Record<TimerKind, number[]>> = { smallCamp: [7], mediumCamp: [8, 6], largeCamp: [10, 8, 6] };
  const camp = $derived(CAMP[kind] ?? []);
</script>

<svg viewBox="0 0 200 88" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
  <rect class="ground" width="200" height="88" />
  <path class="lane" d="M-10 80C40 72 70 38 112 32S186 18 214 -6" />
  <circle class="bush" cx="22" cy="18" r="20" /><circle class="bush" cx="182" cy="76" r="24" />
  {#if kind === "urn"}
    <ellipse class="glow" cx="78" cy="48" rx="26" ry="22" />
    <path class="urn" d="M70 26h16l-3 6c8 4 12 11 12 18 0 10-7 17-17 17s-17-7-17-17c0-7 4-14 12-18Z" />
    <path class="band" d="M64 46h28" />
    <circle class="soul" cx="62" cy="24" r="3" /><circle class="soul" cx="96" cy="30" r="2.5" /><circle class="soul" cx="90" cy="16" r="2" />
  {:else if kind === "midBoss"}
    <ellipse class="glow bad" cx="78" cy="50" rx="32" ry="24" />
    <path class="boss" d="M56 66c0-16 9-28 22-28s22 12 22 28Z" />
    <path class="horn" d="M66 44l-8-14 13 9M90 44l8-14-13 9" />
    <circle class="eye" cx="72" cy="52" r="2.5" /><circle class="eye" cx="84" cy="52" r="2.5" />
  {:else}
    <path class="fire" d="M78 70c-7 0-10-5-8-10 1 3 3 4 4 3-1-5 2-9 6-12 0 4 2 6 4 8 2 3 1 11-6 11Z" />
    {#each camp as r, i (i)}
      {@const x = [56, 100, 78][i]}
      {@const y = [56, 56, 38][i]}
      <circle class="creep" cx={x} cy={y - r} r={r * 0.7} />
      <path class="creep" d="M{x - r} {y + r}c0-{r * 1.2} {r * 0.5}-{r * 1.6} {r}-{r * 1.6}s{r} {r * 0.4} {r} {r * 1.6}Z" />
    {/each}
  {/if}
  <rect class="pill" x="126" y="32" width="54" height="24" rx="5" />
  <path class="ring" d="M140 38a6 6 0 1 0 6 6" /><path class="hand" d="M140 41v3l2 1" />
  <text x="163" y="48.5">{time}</text>
</svg>

<style>
  svg { display: block; width: 100%; height: 100%; }
  .ground { fill: color-mix(in srgb, var(--good) 10%, var(--panel-2)); }
  .lane { fill: none; stroke: color-mix(in srgb, var(--muted) 22%, var(--panel-2)); stroke-width: 26; }
  .bush { fill: color-mix(in srgb, var(--good) 22%, var(--panel-2)); opacity: 0.7; }
  .glow { fill: color-mix(in srgb, var(--good) 22%, transparent); }
  .glow.bad { fill: color-mix(in srgb, var(--bad) 22%, transparent); }
  .urn { fill: var(--panel); stroke: var(--gold); stroke-width: 1.5; }
  .band { stroke: var(--gold-dim); stroke-width: 2; }
  .soul { fill: var(--good); }
  .boss { fill: color-mix(in srgb, var(--bad) 55%, var(--panel)); stroke: var(--bad); stroke-width: 1.5; }
  .horn { fill: none; stroke: var(--text); stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
  .eye { fill: var(--gold); }
  .fire { fill: var(--gold); opacity: 0.85; }
  .creep { fill: color-mix(in srgb, var(--text) 55%, var(--panel)); }
  .pill { fill: var(--bg); stroke: var(--gold-dim); }
  .ring, .hand { fill: none; stroke: var(--gold); stroke-width: 1.5; stroke-linecap: round; }
  text { fill: var(--text); font: 700 11px var(--font); text-anchor: middle; }
</style>
