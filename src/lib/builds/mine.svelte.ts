// Minhas builds: as variações do herói da tela de builds (`my_builds.rs`), a escolhida e o editor.
// Cada mudança no editor grava na hora (uma de cada vez, na ordem) e a resposta traz a comparação com a
// build sugerida e o código para "Colar build".
import { app } from "$lib/app.svelte";
import { t } from "$lib/i18n/index.svelte";
import { buildsApi, type BuildSource, type Metric, type MyBuild, type MyBuildView, type MyBuildsView, type SectionKey } from "./api";

class Mine {
  view = $state.raw<MyBuildsView | null>(null);
  error = $state<string | null>(null);
  /** Variação aberta (sem escolha, a primeira). */
  selected = $state<number | null>(null);
  editing = $state(false);
  /** Item marcado no editor (parte e posição). */
  marked = $state<{ section: SectionKey; index: number } | null>(null);
  /** Parte que está recebendo item novo (seletor aberto). */
  adding = $state<SectionKey | null>(null);

  current = $derived<MyBuildView | null>(this.view?.builds.find((b) => b.id === this.selected) ?? this.view?.builds[0] ?? null);

  private key: string | null = null;
  private ticket = 0;
  private queue: Promise<unknown> = Promise.resolve();

  /** Herói, elo, período e idioma (a comparação vale para um filtro só). */
  private wantedKey(heroId: number): string {
    const s = app.settings;
    return `${heroId}:${s?.rankTier}:${s?.days}:${app.status?.locale ?? ""}`;
  }

  /** Carrega as variações do herói (chamado depois dos dados da tela, para a estatística já estar pronta). */
  async load(heroId: number, force = false) {
    const key = this.wantedKey(heroId);
    if (!force && key === this.key) return;
    if (this.view?.heroId !== heroId) {
      this.view = null;
      this.selected = null;
      this.stopEditing();
    }
    this.key = key;
    const ticket = ++this.ticket;
    this.error = null;
    try {
      const view = await buildsApi.myBuilds(heroId);
      if (ticket === this.ticket) this.view = view;
    } catch (e) {
      if (ticket !== this.ticket) return;
      this.key = null;
      this.error = String(e);
    }
  }

  stopEditing() {
    this.editing = false;
    this.marked = null;
    this.adding = null;
  }

  /** Roda uma gravação depois das anteriores; a resposta mais nova vale. */
  private run(heroId: number, job: () => Promise<MyBuildsView>): Promise<MyBuildsView | null> {
    const next = this.queue.then(async () => {
      const ticket = ++this.ticket;
      this.error = null;
      try {
        const view = await job();
        if (ticket === this.ticket && heroId === this.view?.heroId) {
          this.view = view;
          if (view.saved != null) this.selected = view.saved;
        }
        return view;
      } catch (e) {
        if (ticket === this.ticket) this.error = String(e);
        return null;
      }
    });
    this.queue = next;
    return next;
  }

  /** Grava a variação; já mostra a mudança enquanto o backend responde. */
  save(build: MyBuild) {
    const view = this.view;
    if (!view) return;
    if (build.id) this.view = { ...view, builds: view.builds.map((b) => (b.id === build.id ? { ...b, ...build } : b)) };
    return this.run(view.heroId, () => buildsApi.saveMyBuild(view.heroId, build));
  }

  /** Nova variação a partir da build sugerida ou de uma da comunidade. */
  async importFrom(heroId: number, source: BuildSource, name: string) {
    if (this.view?.heroId !== heroId) await this.load(heroId);
    const view = await this.run(heroId, () => buildsApi.importMyBuild(heroId, source, name));
    if (view) this.stopEditing();
    return view;
  }

  /** Cópia da variação, como nova. */
  duplicate(b: MyBuild, name: string) {
    return this.save({ ...b, id: 0, name });
  }

  remove(id: number) {
    const view = this.view;
    if (!view) return;
    this.stopEditing();
    if (this.selected === id) this.selected = null;
    return this.run(view.heroId, () => buildsApi.deleteMyBuild(view.heroId, id));
  }

  /** Muda os itens da variação aberta (cópia das partes) e grava. */
  edit(change: (sections: Record<SectionKey, number[]>) => void) {
    const b = this.current;
    if (!b) return;
    const sections = {
      early: [...b.sections.early],
      mid: [...b.sections.mid],
      late: [...b.sections.late],
      situational: [...b.sections.situational],
    };
    change(sections);
    void this.save({ id: b.id, name: b.name, sections, abilities: b.abilities, origin: b.origin, savedAt: b.savedAt });
  }

  rename(name: string) {
    const b = this.current;
    const clean = name.trim();
    if (!b || !clean || clean === b.name) return;
    void this.save({ id: b.id, name: clean, sections: b.sections, abilities: b.abilities, origin: b.origin, savedAt: b.savedAt });
  }
}

export const mine = new Mine();

/** Salva a build sugerida da métrica como variação nova. */
export function saveSuggested(heroId: number, metric: Metric) {
  return mine.importFrom(heroId, { kind: "suggested", metric }, t("builds.mine.defaultName", { metric: metric.toUpperCase() }));
}
