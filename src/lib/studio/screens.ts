// Telas que o estúdio sabe mostrar, com os parâmetros que o modo de exemplo (`mock.ts`) entende.
import { t } from "$lib/i18n/index.svelte";

export type Group = "window" | "match" | "overlay";

export interface PreviewScreen {
  id: string;
  group: Group;
  query: string;
  label: () => string;
}

export const GROUPS: Record<Group, () => string> = {
  window: () => t("studio.group.window"),
  match: () => t("gamelog.phase.postGame"),
  overlay: () => t("studio.group.overlay"),
};

const match = (tab: string) => ({ id: `match-${tab}`, group: "match" as const, query: `partida=1&aba=${tab}`, label: () => t(`match.tab.${tab}`) });

export const SCREENS: PreviewScreen[] = [
  { id: "home", group: "window", query: "tela=inicio", label: () => t("nav.home") },
  { id: "heroes", group: "window", query: "tela=herois", label: () => t("nav.heroes") },
  { id: "builds", group: "window", query: "tela=builds", label: () => t("builds.nav") },
  { id: "matchups", group: "window", query: "tela=confrontos", label: () => t("meta.nav") },
  { id: "profile", group: "window", query: "tela=perfil", label: () => t("profile.nav") },
  { id: "settings", group: "window", query: "tela=inicio&dialogo=config", label: () => t("settings.title") },
  { id: "update", group: "window", query: "tela=inicio&update=1", label: () => t("studio.screenUpdate") },
  match("summary"),
  match("scoreboard"),
  match("charts"),
  match("items"),
  match("deaths"),
  { id: "ov-game", group: "overlay", query: "overlay=1", label: () => t("gamelog.phase.inProgress") },
  { id: "ov-intro", group: "overlay", query: "overlay=1&fase=matchIntro", label: () => t("gamelog.phase.matchIntro") },
];
