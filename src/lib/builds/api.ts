// Builds (F2): tipos e comandos do `builds.rs`.
import { call, type Settings } from "$lib/api";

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

/**
 * Build do alto elo (`top_builds.rs`): partidas, vitórias e jogadores diferentes que a usaram. Nos jogadores do
 * topo, `authorRank` é o lugar do autor no leaderboard do herói (só o lugar: nenhum nome) e uma build só
 * publicada por eles vem com 0 partidas.
 */
export interface TopBuild extends CommunityBuild { matches: number; wins: number; players: number; authorRank: number | null }

export type TopSource = Settings["topSource"];
export type TopRegion = Settings["topRegion"];
export const TOP_SOURCES: TopSource[] = ["stats", "leaders"];
export const TOP_REGIONS: TopRegion[] = ["europe", "north_america", "south_america", "asia", "oceania"];

/**
 * As builds do cartão, no modo normal. `stats`: as que os jogadores das partidas de elo alto (média do lobby ≥
 * `tier`) mais usaram. `leaders`: as usadas e as publicadas pelos `leaders` primeiros do leaderboard do herói em `region`.
 */
export interface TopBuilds { heroId: number; source: TopSource; tier: number; days: number; region: TopRegion | null; leaders: number; builds: TopBuild[] }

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

// ---------- Minhas builds (`my_builds.rs`): variações salvas por herói em `my-builds.json`.

export type SectionKey = PhaseKey | "situational";
export const SECTIONS: SectionKey[] = ["early", "mid", "late", "situational"];
/** Itens por parte (o mesmo `MAX_SECTION` do backend). */
export const MAX_SECTION = 16;

export interface MyBuild {
  /** Único no herói; 0 = nova (ao salvar). */
  id: number;
  name: string;
  sections: Record<SectionKey, number[]>;
  /** Um id de habilidade por ponto gasto. */
  abilities: number[];
  /** `suggested:wr`, `suggested:wpa`, `community:<id>` ou vazio. */
  origin: string;
  savedAt: number;
}

/** Item contra o padrão (a build sugerida por WR), na fase da estatística dele. */
export interface ItemCompare { id: number; phase: PhaseKey | null; wr: number | null; pick: number | null; matches: number; delta: number | null; inDefault: boolean }
export interface SectionCompare { key: SectionKey; items: ItemCompare[]; wr: number | null; base: number | null; delta: number | null }
export interface Compare { sections: SectionCompare[]; wr: number | null; base: number | null; delta: number | null }

export interface MyBuildView extends MyBuild { compare: Compare | null; code: string | null }

export interface MyBuildsView {
  heroId: number;
  builds: MyBuildView[];
  /** WR do padrão por fase (sem a estatística do herói, `null`). */
  bases: Record<PhaseKey, number | null> | null;
  /** Id da variação que acabou de ser gravada. */
  saved: number | null;
  max: number;
}

export type BuildSource = { kind: "suggested"; metric: Metric } | { kind: "community"; id: number };

/** Erro do backend no limite de variações por herói. */
export const MY_BUILDS_FULL = "my_builds_full";

export const buildsApi = {
  shopItems: () => call<ShopItem[]>("get_shop_items"),
  heroBuilds: (heroId: number) => call<HeroBuilds>("get_hero_builds", { heroId }),
  topBuilds: (heroId: number, source: TopSource, region: TopRegion) => call<TopBuilds>("get_top_builds", { heroId, source, region }),
  myBuilds: (heroId: number) => call<MyBuildsView>("my_builds_list", { heroId }),
  saveMyBuild: (heroId: number, build: MyBuild) => call<MyBuildsView>("my_builds_save", { heroId, build }),
  importMyBuild: (heroId: number, source: BuildSource, name: string) => call<MyBuildsView>("my_builds_import", { heroId, source, name }),
  deleteMyBuild: (heroId: number, id: number) => call<MyBuildsView>("my_builds_delete", { heroId, id }),
};
