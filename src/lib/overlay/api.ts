// Estado da partida (`gamelog.rs`), checklist da build do overlay (`overlay.rs`) e timers manuais
// (`timers.rs`).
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

/** O que volta: urna, acampamentos (pequeno, médio, grande) e Mid Boss (`timers::Kind`). */
export type TimerKind = "urn" | "smallCamp" | "mediumCamp" | "largeCamp" | "midBoss";
export const TIMER_KINDS: TimerKind[] = ["urn", "smallCamp", "mediumCamp", "largeCamp", "midBoss"];
/** Tecla de cada timer: código virtual do Windows (0x77 = F8), 0 = sem tecla. */
export type TimerKeys = Record<TimerKind, number>;
export interface TimerSettings { enabled: boolean; keys: TimerKeys }
export const DEFAULT_TIMERS: TimerSettings = {
  enabled: false,
  keys: { urn: 0x77, smallCamp: 0, mediumCamp: 0x78, largeCamp: 0x79, midBoss: 0x7a },
};

/** Uma contagem: início e volta em ms Unix; `kill` = qual morte do Mid Boss (0 nos outros). */
export interface Timer { id: number; kind: TimerKind; started: number; ends: number; kill: number }

/** Segundos até a volta (os mesmos de `timers::Kind::seconds`, da deadlock.wiki). */
export const timerSeconds = (kind: TimerKind, kill = 1) =>
  kind === "urn" ? 300 : kind === "smallCamp" ? 85 : kind === "mediumCamp" ? 280 : kind === "largeCamp" ? 320
  : kill <= 1 ? 420 : kill === 2 ? 360 : 300;
/** Depois de zerar, a contagem fica como "pronto" por este tempo (`timers::READY_MS`). */
export const TIMER_READY_MS = 15_000;

export const timers = {
  list: () => call<Timer[]>("overlay_timers"),
  onChange: (cb: (t: Timer[]) => void) => on("overlay-timers", cb),
};

const VK_NAMES: Record<number, string> = {
  0x05: "Mouse 4", 0x06: "Mouse 5", 0x08: "Backspace", 0x13: "Pause", 0x14: "Caps Lock", 0x20: "Space",
  0x21: "Page Up", 0x22: "Page Down", 0x23: "End", 0x24: "Home", 0x25: "←", 0x26: "↑", 0x27: "→", 0x28: "↓",
  0x2d: "Insert", 0x2e: "Delete", 0x6a: "Num *", 0x6b: "Num +", 0x6d: "Num -", 0x6e: "Num .", 0x6f: "Num /", 0x90: "Num Lock",
  0x91: "Scroll Lock", 0xba: ";", 0xbb: "=", 0xbc: ",", 0xbd: "-", 0xbe: ".", 0xbf: "/", 0xc0: "`", 0xdb: "[", 0xdc: "\\", 0xdd: "]", 0xde: "'",
};

/** Nome curto de um código virtual do Windows ("F8", "Num 5", "Mouse 4"). */
export function keyName(vk: number): string {
  if (vk >= 0x70 && vk <= 0x87) return `F${vk - 0x6f}`;
  if ((vk >= 0x30 && vk <= 0x39) || (vk >= 0x41 && vk <= 0x5a)) return String.fromCharCode(vk);
  if (vk >= 0x60 && vk <= 0x69) return `Num ${vk - 0x60}`;
  return VK_NAMES[vk] ?? `#${vk}`;
}

/** Teclas que não servem para timer: modificadoras, Tab (placar), Enter (chat), Esc e Windows. */
const BLOCKED = new Set([0x09, 0x0d, 0x10, 0x11, 0x12, 0x1b, 0x5b, 0x5c, 0x5d, 0xa0, 0xa1, 0xa2, 0xa3, 0xa4, 0xa5]);

/** Código virtual do Windows de uma tecla apertada na janela (o `keyCode` do WebView2 é o VK). */
export function keyFromEvent(e: KeyboardEvent): number | null {
  const vk = e.keyCode;
  return vk > 0 && vk < 255 && !BLOCKED.has(vk) ? vk : null;
}
