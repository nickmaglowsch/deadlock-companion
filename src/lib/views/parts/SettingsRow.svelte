<script lang="ts">
  // Uma configuração (no formato do lobby-companion): nome e explicação à esquerda, o controle à
  // direita. Com `checked` ela é um interruptor (a linha inteira clica); senão o controle vem em `children`.
  import type { Snippet } from "svelte";

  let { title, desc = "", note = "", tone = "", checked = $bindable(), disabled = false, children }: {
    title: string;
    desc?: string;
    /** Segunda linha da explicação, só quando importa agora. */
    note?: string;
    /** Cor da `note`: "up" (tudo certo), "down" (falta algo) ou neutra. */
    tone?: "" | "up" | "down";
    checked?: boolean;
    disabled?: boolean;
    children?: Snippet;
  } = $props();
</script>

{#snippet text()}
  <span class="text">
    <b><bdi>{title}</bdi></b>
    {#if desc}<span>{desc}</span>{/if}
    {#if note}<span class="note {tone}">{#if tone}<i></i>{/if}{note}</span>{/if}
  </span>
{/snippet}

{#if checked !== undefined}
  <label class="row" class:on={checked && !disabled} class:off={disabled} data-ui="settings-row">
    {@render text()}
    <input type="checkbox" role="switch" {disabled} bind:checked />
  </label>
{:else}
  <div class="row" data-ui="settings-row">{@render text()}{#if children}<span class="control">{@render children()}</span>{/if}</div>
{/if}

<style>
  .row { display: flex; align-items: center; gap: 16px; padding: 10px 14px; border-top: 1px solid var(--line); min-height: 24px; }
  .row:first-child { border-top: none; }
  .row.on { background: color-mix(in srgb, var(--good) 6%, transparent); }
  .row.off { opacity: 0.6; }
  label.row { cursor: pointer; }
  label.row.off { cursor: default; }
  .text { flex: 1; min-width: 0; display: grid; gap: 1px; }
  b { font-size: var(--t-md); font-weight: 600; line-height: 1.3; }
  .text span { color: var(--muted); font-size: var(--t-sm); line-height: 1.35; }
  .text .note { display: flex; align-items: baseline; gap: 6px; margin-top: 2px; }
  .note i { flex: none; width: 7px; height: 7px; border-radius: 50%; background: currentColor; transform: translateY(-1px); }
  .text .note.up { color: var(--good); }
  .text .note.down { color: var(--bad); }
  .control { flex: none; display: flex; align-items: center; gap: 8px; max-width: 55%; }
  .control :global(select) { max-width: 100%; font-size: var(--t-sm); padding: 6px 8px; }
  .control :global(button:not(.lc-seg > button)) { font-size: var(--t-sm); padding: 5px 12px; white-space: nowrap; }
  input[type="checkbox"] { appearance: none; flex: none; position: relative; width: 34px; height: 18px; margin: 0; padding: 0; border: none; border-radius: 9px; background: color-mix(in srgb, var(--muted) 35%, transparent); cursor: pointer; transition: background-color var(--speed); }
  input[type="checkbox"]::after { content: ""; position: absolute; top: 3px; inset-inline-start: 3px; width: 12px; height: 12px; border-radius: 50%; background: var(--muted); transition: inset-inline-start var(--speed), background-color var(--speed); }
  input[type="checkbox"]:checked { background: color-mix(in srgb, var(--good) 40%, transparent); }
  input[type="checkbox"]:checked::after { inset-inline-start: 19px; background: var(--good); }
  input[type="checkbox"]:disabled { cursor: default; }
</style>
