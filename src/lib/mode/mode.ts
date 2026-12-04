// Modo das estatísticas (Heróis, Confrontos, Builds): normal ou Street Brawl, guardado nas configurações
// (`settings.rs`, `dapi::GameMode`). No Street Brawl o deadlock-api não tem elo (todas as partidas entram)
// nem WPA, e as partidas são 4 × 4.
import { app } from "$lib/app.svelte";
import type { Settings } from "$lib/api";
import { t } from "$lib/i18n/index.svelte";

export type GameMode = Settings["gameMode"];
export const MODES: GameMode[] = ["normal", "street_brawl"];

/** Modo em uso (antes das configurações chegarem, o normal). */
export const gameMode = (): GameMode => app.settings?.gameMode ?? "normal";
export const isBrawl = () => gameMode() === "street_brawl";

/** Jogadores por partida: 6 × 6 no normal, 4 × 4 no Street Brawl (base da escolha na tier list). */
export const playersPerMatch = () => (isBrawl() ? 8 : 12);

/** Filtro das telas: "Emissário+ · últimos 14 dias" ou, no Street Brawl, sem elo. */
export function scopeText(tierName: string): string {
  const days = app.settings?.days ?? 0;
  return isBrawl() ? t("mode.scope", { days }) : t("heroes.scope", { tier: tierName, days });
}

/** Dica do ⓘ ao lado do filtro: o elo é a média do lobby, ou não há elo no Street Brawl. */
export const scopeHint = () => (isBrawl() ? t("mode.noBadgeHint") : t("heroes.badgeHint"));

/** Troca o modo e salva nas configurações (as telas recarregam pelo `app.settings.gameMode`). */
export function setMode(mode: GameMode) {
  if (app.settings && mode !== gameMode()) void app.save({ ...app.settings, gameMode: mode });
}
