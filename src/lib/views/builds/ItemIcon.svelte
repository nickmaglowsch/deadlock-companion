<script lang="ts">
  // Ícone de item da loja com a cor do tipo (arma laranja, vitalidade verde, espírito roxo).
  import type { ShopItem } from "$lib/builds/api";

  let { item, id, note = "", size = 30 }: { item: ShopItem | undefined; id: number; note?: string; size?: number } = $props();
</script>

<span class="icon {item?.slot ?? ''}" style:--s="{size}px" title={[item?.name ?? `#${id}`, note].filter(Boolean).join("\n")}>
  {#if item?.image}<img src={item.image} alt={item.name} loading="lazy" />{:else}<i>?</i>{/if}
</span>

<style>
  .icon { --c: var(--muted); display: inline-grid; place-items: center; flex: none; width: var(--s); height: var(--s); box-sizing: border-box; border: 1px solid var(--c); border-radius: var(--r-sm); background: color-mix(in srgb, var(--c) 22%, var(--panel-2, #000)); overflow: hidden; }
  .weapon { --c: var(--physical); }
  .vitality { --c: var(--mixed); }
  .spirit { --c: var(--magic); }
  img { width: 100%; height: 100%; object-fit: contain; }
  i { font-style: normal; font-size: var(--t-2xs); color: var(--muted); }
</style>
