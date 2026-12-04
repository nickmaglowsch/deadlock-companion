<script lang="ts">
  // Uma tela do app dentro do estúdio: um iframe da própria página com dados de exemplo, no tamanho
  // de verdade e reduzido para caber. O overlay fica por cima de um cenário desenhado em CSS.
  import { i18n } from "$lib/i18n/index.svelte";
  import type { PreviewScreen } from "./screens";

  let { s, size, scene, fit = "contain", clickable = true, lazy = false }: {
    s: PreviewScreen; size: [number, number]; scene: number;
    fit?: "contain" | "width"; clickable?: boolean; lazy?: boolean;
  } = $props();
  let cw = $state(0);
  let ch = $state(0);
  const [w, h] = $derived<[number, number]>(s.group === "overlay" ? [1920, 1080] : size);
  const k = $derived(Math.max(0.05, Math.min(1, cw / w, fit === "contain" ? ch / h : 1)));
  // O idioma vai junto: o modo de exemplo usa o `?lang=` no lugar do idioma da Steam.
  const src = $derived(`/?previa=1&lang=${i18n.locale}&${s.query}`);
</script>

<div class="fit {fit}" bind:clientWidth={cw} bind:clientHeight={ch}>
  <div class="box" class:scene={s.group === "overlay"} data-scene={scene} style:width="{w * k}px" style:height="{h * k}px">
    {#key src}
      <iframe {src} title={s.label()} width={w} height={h} style:transform="scale({k})" class:off={!clickable} loading={lazy ? "lazy" : "eager"} inert={!clickable}></iframe>
    {/key}
  </div>
</div>

<style>
  .fit { min-width: 0; min-height: 0; width: 100%; display: grid; place-items: center; }
  .fit.contain { height: 100%; }
  .box { direction: ltr; overflow: hidden; border-radius: var(--r-sm); box-shadow: 0 0 0 1px var(--line); background: var(--bg); }
  iframe { border: 0; display: block; transform-origin: 0 0; color-scheme: dark; background: transparent; }
  .off { pointer-events: none; }
  /* Cenários inventados (nada do jogo): médio, escuro e claro, para conferir o contraste do overlay. */
  .scene { background: radial-gradient(60% 70% at 30% 60%, #6a5a3c, transparent), radial-gradient(50% 60% at 75% 35%, #3f5a4a, transparent), linear-gradient(160deg, #3b3526, #4c4430 60%, #2a3329); }
  .scene[data-scene="1"] { background: radial-gradient(50% 60% at 60% 50%, #1c2418, transparent), linear-gradient(160deg, #07090a, #121610); }
  .scene[data-scene="2"] { background: radial-gradient(60% 70% at 40% 50%, #f1e9da, transparent), linear-gradient(160deg, #c9bda6, #e6ddcb 60%, #b8ab92); }
</style>
