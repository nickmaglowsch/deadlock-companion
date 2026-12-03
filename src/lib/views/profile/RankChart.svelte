<script lang="ts">
  // Evolução do elo em degraus: cada ponto vale até a próxima mudança (o elo fica parado entre elas).
  import { i18n, t } from "$lib/i18n/index.svelte";
  import type { RankPoint } from "$lib/profile/api";
  import { rankOf, tierColor, tierName } from "./rank";

  let { points }: { points: RankPoint[] } = $props();

  const W = 640, H = 170, L = 92, R = 12, T = 10, B = 22;

  /** Posição contínua do elo: 6 divisões por tier. */
  const level = (badge: number) => Math.floor(badge / 10) * 6 + Math.max(1, badge % 10) - 1;

  const chart = $derived.by(() => {
    if (!points.length) return null;
    const now = Math.floor(Date.now() / 1000);
    const t0 = points[0].time;
    const t1 = Math.max(now, points[points.length - 1].time + 1);
    const levels = points.map((p) => level(p.badge));
    const lo = Math.min(...levels) - 1, hi = Math.max(...levels) + 1;
    const x = (time: number) => L + ((time - t0) / Math.max(1, t1 - t0)) * (W - L - R);
    const y = (lv: number) => T + ((hi - lv) / Math.max(1, hi - lo)) * (H - T - B);
    let d = `M${x(t0).toFixed(1)},${y(levels[0]).toFixed(1)}`;
    for (let i = 1; i < points.length; i++) d += `H${x(points[i].time).toFixed(1)}V${y(levels[i]).toFixed(1)}`;
    d += `H${x(t1).toFixed(1)}`;
    // Linhas no começo de cada tier dentro da faixa, com o nome na cor do elo.
    const tiers: { tier: number; y: number }[] = [];
    for (let tier = Math.max(0, Math.floor(lo / 6)); tier * 6 <= hi; tier++) {
      const lv = tier * 6;
      if (lv >= lo && lv <= hi) tiers.push({ tier, y: y(lv) });
    }
    const dots = points.length <= 80 ? points.map((p, i) => ({ p, cx: x(p.time), cy: y(levels[i]) })) : [];
    const last = points[points.length - 1];
    return { d, tiers, dots, t0, t1, last: { p: last, cx: x(t1), cy: y(levels[levels.length - 1]) } };
  });

  const date = (unix: number) => new Date(unix * 1000).toLocaleDateString(i18n.tag, { day: "numeric", month: "short" });
</script>

<section class="lc-card card">
  <div class="lc-label">{t("profile.rankTitle")}</div>
  {#if chart}
    <svg viewBox="0 0 {W} {H}" role="img" aria-label={t("profile.rankTitle")}>
      {#each chart.tiers as g (g.tier)}
        <line x1={L} x2={W - R} y1={g.y} y2={g.y} class="grid" />
        <text x={L - 6} y={g.y + 4} text-anchor="end" fill={tierColor(g.tier)} class="tier">{tierName(g.tier)}</text>
      {/each}
      <path d={chart.d} class="line" />
      {#each chart.dots as dot (dot.p.time)}
        <circle cx={dot.cx} cy={dot.cy} r="3" fill={tierColor(Math.floor(dot.p.badge / 10))}>
          <title>{rankOf(dot.p.badge).label} · {date(dot.p.time)}</title>
        </circle>
      {/each}
      <circle cx={chart.last.cx} cy={chart.last.cy} r="4.5" fill={tierColor(Math.floor(chart.last.p.badge / 10))} class="now">
        <title>{rankOf(chart.last.p.badge).label}</title>
      </circle>
      <text x={L} y={H - 6} class="axis">{date(chart.t0)}</text>
      <text x={W - R} y={H - 6} text-anchor="end" class="axis">{date(chart.t1)}</text>
    </svg>
    <p class="muted note">{t("profile.rankNote")}</p>
  {:else}
    <p class="muted">{t("profile.rankEmpty")}</p>
  {/if}
</section>

<style>
  .card { padding: 12px 14px; }
  svg { display: block; width: 100%; height: auto; margin-top: 6px; }
  .grid { stroke: var(--line); stroke-dasharray: 3 4; }
  .tier { font-size: 11px; font-weight: 600; }
  .axis { font-size: 10px; fill: var(--muted); }
  .line { fill: none; stroke: var(--gold); stroke-width: 2; stroke-linejoin: round; }
  .now { stroke: var(--panel); stroke-width: 2; }
  .note { margin: 4px 0 0; font-size: var(--t-2xs); }
</style>
