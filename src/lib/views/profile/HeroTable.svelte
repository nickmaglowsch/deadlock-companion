<script lang="ts">
  // Os seus heróis (`/v1/players/hero-stats`) com a diferença para a média do herói no seu elo.
  import { app } from "$lib/app.svelte";
  import { fixed, num, pct } from "$lib/api";
  import { i18n, pts, t } from "$lib/i18n/index.svelte";
  import type { HeroesView, HeroRow } from "$lib/profile/api";
  import { tierName } from "./rank";
  import { emptyText } from "$lib/queue/queue";
  import QueueSwitch from "../parts/QueueSwitch.svelte";

  let { data }: { data: HeroesView } = $props();

  type Key = "name" | "matches" | "winRate" | "kda" | "soulsPerMin" | "lastHitsPerMin" | "lastPlayed";
  type Num = "winRate" | "kda" | "soulsPerMin" | "lastHitsPerMin";
  let sort = $state<Key>("matches");
  let desc = $state(true);

  /** Abaixo disto a diferença é mais sorte do que você (fica apagada). */
  const FEW = 5;

  const name = (r: HeroRow) => app.heroById.get(r.heroId)?.name ?? `#${r.heroId}`;
  const rows = $derived.by(() => {
    const dir = desc ? -1 : 1;
    return [...data.rows].sort((a, b) => (sort === "name" ? name(a).localeCompare(name(b), i18n.tag) : a[sort] - b[sort]) * dir);
  });

  function by(k: Key) {
    if (sort === k) desc = !desc;
    else {
      sort = k;
      desc = k !== "name";
    }
  }

  const tier = $derived(data.queue === "street_brawl" ? t("queue.brawlRef") : tierName(data.tier));
  const period = $derived(t("settings.daysN", { count: data.days }));
  const queueLabel = $derived(t(`queue.${data.queue}`));
  const when = (unix: number) => new Date(unix * 1000).toLocaleDateString(i18n.tag, { dateStyle: "short" });
  const cols: [Num, (x: number) => string, number][] = [
    ["winRate", pct, 1],
    ["kda", (x) => fixed(x, 2), 2],
    ["soulsPerMin", (x) => num(Math.round(x)), 0],
    ["lastHitsPerMin", (x) => fixed(x, 1), 1],
  ];
</script>

<section class="lc-card card">
  <div class="head">
    <div class="lc-label">{t("profile.heroesTitle")}</div>
    <QueueSwitch />
  </div>
  {#if !data.rows.length}
    <p class="muted">{emptyText(data.queue, "profile.noHeroes")}</p>
  {:else}
    <p class="muted note">{t("profile.queueScope", { queue: queueLabel })} · {t("profile.scope", { tier, period })} <span class="hint" title={data.queue === "street_brawl" ? t("mode.noBadgeHint") : t("heroes.badgeHint")}>ⓘ</span></p>
    <table>
      <thead>
        <tr>
          <th><button class="link" onclick={() => by("name")}>{t("profile.hero")}</button></th>
          <th><button class="link" onclick={() => by("matches")}>{t("profile.matches")}</button></th>
          <th><button class="link" onclick={() => by("winRate")}>{t("profile.wr")}</button></th>
          <th><button class="link" onclick={() => by("kda")}>{t("profile.kda")}</button></th>
          <th><button class="link" onclick={() => by("soulsPerMin")}>{t("profile.soulsMin")}</button></th>
          <th><button class="link" onclick={() => by("lastHitsPerMin")}>{t("profile.lhMin")}</button></th>
          <th><button class="link" onclick={() => by("lastPlayed")}>{t("profile.lastPlayed")}</button></th>
        </tr>
      </thead>
      <tbody>
        {#each rows as r (r.heroId)}
          {@const hero = app.heroById.get(r.heroId)}
          {@const few = r.matches < FEW}
          <tr class:few title={few ? t("profile.fewMatches") : undefined}>
            <td class="hero">{#if hero?.icon}<img src={hero.icon} alt="" />{:else}<span class="ph"></span>{/if}{name(r)}</td>
            <td>{num(r.matches)}</td>
            {#each cols as [key, fmt, digits] (key)}
              {@const ref = r.reference?.[key]}
              <td>
                {fmt(r[key])}
                {#if ref != null}
                  {@const d = r[key] - ref}
                  <small class="delta" class:up={!few && d > 0} class:down={!few && d < 0} title={t("profile.refValue", { tier, value: fmt(ref) })}>{pts(d, digits)}</small>
                {:else}
                  <small class="muted" title={t("profile.noRef", { tier })}>—</small>
                {/if}
              </td>
            {/each}
            <td class="muted">{r.lastPlayed ? when(r.lastPlayed) : "—"}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
</section>

<style>
  .card { padding: 12px 14px; }
  .head { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; }
  .note { margin: 4px 0 8px; font-size: var(--t-xs); }
  .hint { cursor: help; }
  table { width: 100%; border-collapse: collapse; }
  th { text-align: start; padding: 6px 8px; font-size: var(--t-xs); border-bottom: 1px solid var(--line); }
  th .link { padding: 0; font-weight: 600; }
  td { padding: 4px 8px; border-bottom: 1px solid color-mix(in srgb, var(--line) 50%, transparent); white-space: nowrap; }
  tr.few td { opacity: 0.7; }
  .hero { display: flex; align-items: center; gap: 8px; font-weight: 600; }
  .hero img, .ph { width: 24px; height: 24px; border-radius: 50%; object-fit: cover; background: var(--panel-2); }
  .delta { margin-inline-start: 4px; font-size: var(--t-2xs); color: var(--muted); }
  .delta.up { color: var(--good); }
  .delta.down { color: var(--bad); }
</style>
