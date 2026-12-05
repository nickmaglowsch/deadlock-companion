// Fila das suas partidas no Início e no Perfil: todas, ranqueadas, casuais (sem ranque) ou Street Brawl.
// Guardada nas configurações (`Settings::queue`, `dapi::Queue`). No histórico do deadlock-api,
// `game_mode` 1 = normal e 4 = Street Brawl; `match_mode` 1 = sem ranque e 4 = ranqueada.
import { app } from "$lib/app.svelte";
import type { MatchRow, Settings } from "$lib/api";
import { t } from "$lib/i18n/index.svelte";

export type Queue = Settings["queue"];
export const QUEUES: Queue[] = ["all", "ranked", "casual", "street_brawl"];

/** Fila em uso (antes das configurações chegarem, todas). */
export const queue = (): Queue => app.settings?.queue ?? "all";

/** Troca a fila e salva nas configurações. */
export function setQueue(q: Queue) {
  if (app.settings && q !== queue()) void app.save({ ...app.settings, queue: q });
}

/** A fila de uma partida do histórico (null: lobby privado, bots…, que só entram em "todas"). O mesmo que `Queue::of` de `dapi.rs`. */
export function queueOf(m: MatchRow): Exclude<Queue, "all"> | null {
  if (m.game_mode === 4) return "street_brawl";
  if (m.game_mode !== 1 && m.game_mode != null) return null;
  if (m.match_mode === 4) return "ranked";
  if (m.match_mode === 1) return "casual";
  return null;
}

export const inQueue = (m: MatchRow, q: Queue) => q === "all" || queueOf(m) === q;

/** "Nenhuma partida sua em Ranqueadas…" com o nome da fila do seletor e a dica de escolher "Todas". */
export const noneInQueue = (q: Queue, key = "queue.none") => t(key, { queue: t(`queue.${q}`), all: t("queue.all") });

/** Texto da lista vazia das suas partidas (issue #18): com uma fila escolhida (≠ todas), o vazio é da fila,
 *  não da conta, a não ser que o histórico inteiro esteja vazio; aí (e com "todas") vale `accountKey`. */
export const emptyText = (q: Queue, accountKey: string) =>
  q === "all" || app.player?.matches.length === 0 ? t(accountKey) : noneInQueue(q);
