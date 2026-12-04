// Builds (F2): tipos e comandos do `builds.rs`.
import { call } from "$lib/api";

export type Slot = "weapon" | "vitality" | "spirit";
export type Metric = "wr" | "wpa";
export type PhaseKey = "early" | "mid" | "late";

/** Item da loja (`/v1/assets/items`), no idioma em uso. */
export interface ShopItem { id: number; name: string; image: string | null; cost: number; slot: Slot; tier: number; active: boolean }

export interface Ability { id: number; name: string; image: string | null }

/** WPA em pontos percentuais, com o intervalo do deadlock-api. */
export interface Wpa { value: number; low: number; high: number; purchases: number }

export interface ItemRow {
  id: number;
  wins: number;
  matches: number;
  /** 0–100. */
  wr: number;
  /** % das partidas do herói com a compra nesta fase. */
  pick: number;
  avgBuyS: number;
  wpa: Wpa | null;
}

export interface Phase { key: PhaseKey; fromMin: number; toMin: number | null; items: ItemRow[] }

/** Um id de habilidade por ponto gasto (o primeiro de cada uma é o destravar). */
export interface AbilityPath { abilities: number[]; wins: number; matches: number }

export interface SuggestedCategory { key: PhaseKey | "situational"; name: string; optional: boolean; items: { id: number; annotation: string }[] }

export interface Suggested { metric: Metric; name: string; categories: SuggestedCategory[]; abilities: number[]; code: string | null }

/** Build publicada (nome escrito pelo autor: só texto). */
export interface CommunityBuild { id: number; version: number; name: string; weeklyFavorites: number; favorites: number; updated: number | null; items: number[]; code: string | null }

export interface HeroBuilds {
  heroId: number;
  matches: number;
  tier: number;
  days: number;
  phases: Phase[];
  /** O WPA (experimental) respondeu. */
  wpa: boolean;
  abilities: Ability[];
  abilityOrders: { common: AbilityPath | null; best: AbilityPath | null };
  suggested: Suggested[];
  community: CommunityBuild[];
  communityOk: boolean;
  /** Modo das estatísticas: no Street Brawl, sem elo, sem WPA e fases de 0–5, 5–10 e 10+ min. */
  mode: "normal" | "street_brawl";
}

export const buildsApi = {
  shopItems: () => call<ShopItem[]>("get_shop_items"),
  heroBuilds: (heroId: number) => call<HeroBuilds>("get_hero_builds", { heroId }),
};
