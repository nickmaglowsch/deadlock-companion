// Temas do próprio app: moram neste repositório, em `./builtin/` (embutidos no build). O primeiro de
// `OFFICIAL` é o principal (o padrão). Sem o arquivo, fica a base do schema.
import { api } from "$lib/api";
import { DEFAULT, normalize, type Theme } from "./schema";

/** O primeiro é o principal. */
export const OFFICIAL: readonly string[] = ["noir", "coringa"];
export const MAIN = OFFICIAL[0];

const files = import.meta.glob<unknown>("./builtin/*.json", { import: "default", eager: true });

/** Só temas válidos com um dos ids oficiais, na ordem da lista. */
function pick(raw: unknown[]): Theme[] {
  const list = raw.map((t) => normalize(t).theme).filter((t): t is Theme => !!t && OFFICIAL.includes(t.id));
  return OFFICIAL.map((id) => list.find((t) => t.id === id)).filter((t): t is Theme => !!t);
}

class Official {
  private got = $state.raw<Theme[]>(pick(Object.values(files)));
  /** O principal: o da loja, senão a base do schema (build sem a cópia). */
  main = $derived(this.got.find((t) => t.id === MAIN) ?? DEFAULT);
  /** Todos, o principal primeiro. */
  list = $derived([this.main, ...this.got.filter((t) => t.id !== MAIN)]);

  /** A cópia que o backend baixou da loja (vence a embutida). */
  async load() {
    const fresh = pick(await api.officialThemes().catch(() => []));
    if (fresh.length) this.got = pick([...fresh, ...this.got.filter((t) => !fresh.some((f) => f.id === t.id))]);
  }
}
export const official = new Official();

/** O tema oficial com este id (null = não é oficial ou ainda não chegou). */
export const officialTheme = (id: string) => official.list.find((t) => t.id === id) ?? null;
/** Id que pertence ao app: um arquivo seu com este nome não vale, mesmo antes de o tema chegar. */
export const isOfficialId = (id: string) => OFFICIAL.includes(id);
