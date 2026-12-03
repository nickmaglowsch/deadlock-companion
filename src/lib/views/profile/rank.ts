// Nome, cor e imagem de um elo (`badge` = tier × 10 + divisão), pelos elos do deadlock-api.
import { app, splitBadge } from "$lib/app.svelte";

export function rankOf(badge: number) {
  const { tier, division } = splitBadge(badge);
  const info = app.ranks.find((r) => r.tier === tier) ?? null;
  const name = info?.name ?? `#${tier}`;
  return {
    tier,
    division,
    label: division ? `${name} ${division}` : name,
    color: info?.color ?? "var(--gold)",
    image: info ? (info.images[`subrank${division}_webp`] ?? info.images.large_webp ?? info.images.small_webp ?? info.images.small ?? null) : null,
  };
}

/** Nome do tier (0–11). */
export const tierName = (tier: number) => app.ranks.find((r) => r.tier === tier)?.name ?? `#${tier}`;
export const tierColor = (tier: number) => app.ranks.find((r) => r.tier === tier)?.color ?? "var(--gold)";
