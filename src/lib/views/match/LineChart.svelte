<script lang="ts">
  // Gráfico de linhas simples (SVG, sem biblioteca): eixo x em minutos, eixo y em almas.
  // `area`: a primeira série vira uma área em volta do zero (verde acima, vermelho abaixo).
  import { num } from "$lib/api";
  import type { Point, Series } from "$lib/match/calc";

  let { series, area = false, height = 180, label }: { series: Series[]; area?: boolean; height?: number; label: string } = $props();

  /** Largura real (o texto do SVG fica no tamanho certo em qualquer largura). */
  let W = $state(640);
  const PAD = { l: 52, r: 10, t: 10, b: 22 };
  const uid = Math.random().toString(36).slice(2);

  const all = $derived(series.flatMap((s) => s.points));
  const tMax = $derived(Math.max(60, ...all.map(([t]) => t)));
  const vMax = $derived(Math.max(0, ...all.map(([, v]) => v)));
  const vMin = $derived(Math.min(0, ...all.map(([, v]) => v)));
  const span = $derived(vMax - vMin || 1);
  const x = (t: number) => PAD.l + ((W - PAD.l - PAD.r) * t) / tMax;
  const y = (v: number) => PAD.t + ((height - PAD.t - PAD.b) * (vMax - v)) / span;
  const path = (pts: Point[]) => pts.map(([t, v], i) => `${i ? "L" : "M"}${x(t).toFixed(1)},${y(v).toFixed(1)}`).join("");
  const areaPath = (pts: Point[]) => (pts.length ? `${path(pts)}L${x(pts[pts.length - 1][0]).toFixed(1)},${y(0)}L${x(pts[0][0]).toFixed(1)},${y(0)}Z` : "");

  /** Marcas do eixo x: a cada 5 min (10 em partidas longas). */
  const xTicks = $derived.by(() => {
    const step = tMax > 2700 ? 600 : 300;
    const out: number[] = [];
    for (let t = 0; t <= tMax; t += step) out.push(t);
    return out;
  });
  const short = (v: number) => (Math.abs(v) >= 1000 ? `${num(Math.round(v / 100) / 10)}k` : num(Math.round(v)));
  const yTicks = $derived([...new Set([vMax, vMin < 0 ? 0 : (vMax + vMin) / 2, vMin])]);
</script>

<figure bind:clientWidth={W}>
  <svg viewBox="0 0 {W} {height}" height={height} role="img" aria-label={label}>
    {#if area && series[0]}
      <defs>
        <clipPath id="above-{uid}"><rect x="0" y="0" width={W} height={y(0)} /></clipPath>
        <clipPath id="below-{uid}"><rect x="0" y={y(0)} width={W} height={height} /></clipPath>
      </defs>
      <path d={areaPath(series[0].points)} fill="var(--good)" opacity="0.25" clip-path="url(#above-{uid})" />
      <path d={areaPath(series[0].points)} fill="var(--bad)" opacity="0.25" clip-path="url(#below-{uid})" />
    {/if}
    {#each yTicks as v (v)}
      <line x1={PAD.l} x2={W - PAD.r} y1={y(v)} y2={y(v)} class="grid" class:zero={v === 0} />
      <text x={PAD.l - 6} y={y(v) + 4} text-anchor="end">{short(v)}</text>
    {/each}
    {#each xTicks as t (t)}
      <text x={x(t)} y={height - 6} text-anchor="middle">{t / 60}</text>
    {/each}
    {#each series as s (s.label)}
      <path d={path(s.points)} fill="none" stroke={s.color} stroke-width={s.bold ? 2.6 : 1.6} stroke-dasharray={s.dashed ? "5 4" : undefined} stroke-linejoin="round" />
      {#each s.points as [t, v] (t)}
        <circle cx={x(t)} cy={y(v)} r={s.bold ? 2.6 : 1.8} fill={s.color}><title>{s.label} · {Math.floor(t / 60)} min · {num(Math.round(v))}</title></circle>
      {/each}
    {/each}
  </svg>
  {#if series.length > 1 || !area}
    <figcaption>
      {#each series as s (s.label)}
        <span><i style:background={s.color} class:dashed={s.dashed}></i>{s.label}</span>
      {/each}
    </figcaption>
  {/if}
</figure>

<style>
  figure { margin: 0; }
  svg { width: 100%; display: block; overflow: visible; }
  text { font-size: 10px; fill: var(--muted); }
  .grid { stroke: var(--line); stroke-width: 1; }
  .grid.zero { stroke: var(--muted); stroke-dasharray: 3 3; }
  figcaption { display: flex; flex-wrap: wrap; gap: 4px 14px; font-size: var(--t-xs); color: var(--muted); margin-top: 4px; }
  figcaption span { display: inline-flex; align-items: center; gap: 6px; }
  figcaption i { width: 14px; height: 3px; border-radius: 2px; }
  figcaption i.dashed { opacity: 0.6; }
</style>
