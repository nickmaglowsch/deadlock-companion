<script lang="ts">
  // Builds da comunidade mais favoritadas na semana. O nome é texto do autor: só texto (o Svelte escapa),
  // cortado, sem link para o perfil de ninguém.
  import { num } from "$lib/api";
  import { i18n, t } from "$lib/i18n/index.svelte";
  import { builds } from "$lib/builds/state.svelte";
  import ItemIcon from "./ItemIcon.svelte";
  import CopyButton from "./CopyButton.svelte";
  import SaveMine from "./SaveMine.svelte";

  const list = $derived(builds.data?.community ?? []);
  const date = (unix: number) => new Date(unix * 1000).toLocaleDateString(i18n.tag, { dateStyle: "medium" });
</script>

<section class="lc-card community">
  <div class="lc-label">{t("builds.community")}</div>
  <small class="muted">{t("builds.communityHint")}</small>
  {#if !builds.data?.communityOk}
    <p class="muted">{t("builds.communityError")}</p>
  {:else if !list.length}
    <p class="muted">{t("builds.noCommunity")}</p>
  {/if}
  <ul>
    {#each list as b (b.id)}
      <li>
        <div class="info">
          <div class="name" dir="auto" title={b.name}>{b.name}</div>
          <div class="meta muted">
            <span title={t("builds.weekly")}>★ {num(b.weeklyFavorites)}</span>
            {#if b.updated}<span>· {t("builds.updated", { date: date(b.updated) })}</span>{/if}
          </div>
          <div class="items">
            {#each b.items.slice(0, 8) as id (id)}<ItemIcon item={builds.itemById.get(id)} {id} size={22} />{/each}
          </div>
        </div>
        <div class="btns">
          {#if b.items.length}<SaveMine source={{ kind: "community", id: b.id }} name={b.name} compact />{/if}
          {#if b.code}<CopyButton code={b.code} id={`community:${b.id}`} />{/if}
        </div>
      </li>
    {/each}
  </ul>
</section>

<style>
  .community { padding: 10px 12px; }
  small { display: block; font-size: var(--t-2xs); margin-top: 2px; }
  ul { list-style: none; margin: 8px 0 0; padding: 0; }
  li { display: flex; align-items: center; gap: 8px; padding: 6px 0; border-top: 1px solid color-mix(in srgb, var(--line) 60%, transparent); }
  .info { flex: 1; min-width: 0; display: grid; gap: 3px; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; unicode-bidi: plaintext; }
  .meta { display: flex; gap: 4px; font-size: var(--t-2xs); }
  .items { display: flex; gap: 2px; }
  .btns { display: grid; gap: 4px; flex: none; }
  p { margin: 6px 0 0; }
</style>
