// Estado da partida (`gamelog.rs`) e checklist da build do overlay (`overlay.rs`).
import { call, on } from "$lib/api";

export type Phase = "idle" | "hideout" | "loading" | "heroSelection" | "matchIntro" | "inProgress" | "postGame";
/** O que se sabe do `-condebug` (o console do jogo). */
export type LogStatus = "noDir" | "off" | "found" | "waiting" | "active" | "missing";

export interface GameState {
  phase: Phase;
  /** Herói do jogador (id do deadlock-api), se reconhecido. */
  heroId: number | null;
  /** Nome interno como apareceu no console ("hero_inferno"). */
  heroKey: string | null;
  inMatch: boolean;
  /** Início da fase, em ms Unix (estimado). */
  since: number | null;
  map: string | null;
  log: LogStatus;
}

export interface BuildItem { id: number; name: string; image: string | null; cost: number; slot: string | null; wins: number; matches: number }
export interface BuildPhase { key: "early" | "mid" | "late"; fromS: number; toS: number | null; items: BuildItem[] }
export interface OverlayBuild { heroId: number; rankTier: number; days: number; phases: BuildPhase[] }

export const gamelog = {
  state: () => call<GameState>("get_game_state"),
  onState: (cb: (s: GameState) => void) => on("game-state", cb),
  /** Itens por fase do herói, no elo e período das configurações. */
  build: (heroId: number) => call<OverlayBuild>("overlay_build", { heroId }),
  /** O jogo está em foco: o overlay mostra o conteúdo. */
  visible: () => call<boolean>("overlay_visible"),
  onVisible: (cb: (v: boolean) => void) => on("overlay-visible", cb),
};

/** Segundos de partida → "mm:ss". */
export const clock = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;

/** Fase da build pelo tempo de partida (antes do início, a primeira). */
export const currentPhase = (phases: BuildPhase[], elapsedS: number | null) =>
  Math.max(0, phases.findIndex((p) => elapsedS != null && elapsedS >= p.fromS && (p.toS == null || elapsedS < p.toS)));
