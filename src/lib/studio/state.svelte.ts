// Estado do estúdio de temas: a lista, o rascunho em edição e a pasta (que um editor de texto pode
// estar escrevendo ao mesmo tempo). Veio do lobby-companion, sem a loja e sem a skill de IA.
import { api } from "$lib/api";
import { setLocale, t } from "$lib/i18n/index.svelte";
import { isOfficialId, MAIN, official } from "$lib/theme/official.svelte";
import { compact, FORMAT, normalize, type Theme } from "$lib/theme/schema";
import { fromText, toBase64, toCode } from "$lib/theme/share";

export interface Row { id: string; theme: Theme | null; errors: string[]; builtin: boolean }
/** Tema que chegou de fora (código ou arquivo), antes de virar um tema seu. */
export interface Incoming { theme: Theme | null; errors: string[]; warnings: string[]; css: boolean }

const copyOf = (th: Theme): Theme => JSON.parse(JSON.stringify(th));
export const text = (th: Theme) => JSON.stringify(compact(th), null, 2);
/** A página do estúdio guarda o rascunho aqui: cada prévia (iframe) lê ao abrir (`theme.svelte.ts`). */
const host = () => window as unknown as { __lcTheme?: unknown };
type WindowSize = [number, number] | null;

class Studio {
  private own = $state.raw<Row[]>([]);
  /** Os oficiais (`official.svelte.ts`) e depois os seus. */
  rows = $derived([...official.list.map((theme): Row => ({ id: theme.id, theme, errors: [], builtin: true })), ...this.own]);
  active = $state(MAIN);
  draft = $state<Theme>(copyOf(official.main));
  /** Como o rascunho está no arquivo (para saber se mudou). */
  private saved = $state(text(official.main));
  dirty = $derived(text(this.draft) !== this.saved);
  isBuiltin = $derived(isOfficialId(this.draft.id));
  ready = $state(false);
  message = $state("");
  incoming = $state.raw<Incoming | null>(null);
  private timer = 0;

  async init() {
    const status = await api.status().catch(() => null);
    if (status) await setLocale(status.locale);
    await official.load();
    if (!this.dirty) this.load(official.main);
    await this.refresh();
    const { id } = await api.activeTheme().catch(() => ({ id: MAIN }));
    this.active = id;
    const row = this.rows.find((r) => r.id === id);
    if (row?.theme) this.load(row.theme);
    this.send();
    this.ready = true;
  }

  say(msg: string) {
    this.message = msg;
    clearTimeout(this.timer);
    this.timer = window.setTimeout(() => (this.message = ""), 6000);
  }
  /** Roda uma ação do backend e mostra o erro, se houver. */
  private async attempt<T>(f: () => Promise<T>): Promise<T | undefined> {
    try {
      return await f();
    } catch (e) {
      this.say(String(e));
    }
  }

  private seen = "";
  /** Lê a pasta. O tema aberto que mudou no disco recarrega, se você não mexeu nele. */
  async refresh() {
    const files = await api.themes().catch(() => null);
    if (!files) return;
    const now = JSON.stringify(files);
    if (now === this.seen) return;
    const first = !this.seen;
    this.seen = now;
    const own = files.map(({ file, theme }): Row => {
      const r = theme === null ? { theme: null, errors: [t("studio.unreadable")] } : normalize(theme);
      // O arquivo tem o nome do tema; um que repete o de um tema que vem com o app não vale.
      const errors = r.theme && r.theme.id !== file ? [t("studio.wrongName", { file: `${r.theme.id}.json` })] : isOfficialId(file) ? [t("studio.reserved")] : r.errors;
      return { id: file, theme: errors.length ? null : r.theme, errors, builtin: false };
    });
    const before = new Set(this.rows.map((r) => r.id));
    this.own = own;
    if (first) return;
    const mine = own.find((r) => r.id === this.draft.id)?.theme;
    const fresh = own.find((r) => !before.has(r.id) && r.theme);
    if (mine && text(mine) !== this.saved) {
      if (this.dirty) return this.say(t("studio.changedOnDisk"));
      this.load(mine);
      this.say(t("studio.reloaded"));
      if (this.active === mine.id) await this.attempt(() => api.chooseTheme(mine.id, mine.app.window as WindowSize));
    } else if (fresh?.theme && !this.dirty) {
      this.load(fresh.theme);
      this.say(t("studio.reloaded"));
    }
  }

  load(th: Theme) {
    this.draft = copyOf(th);
    this.saved = text(th);
  }

  /** Manda o rascunho para as prévias. */
  send() {
    const theme = compact($state.snapshot(this.draft) as Theme);
    host().__lcTheme = theme;
    for (const f of document.querySelectorAll("iframe")) f.contentWindow?.postMessage({ kind: "lc-theme", theme }, location.origin);
  }

  private freeId(base: string): string {
    // O NFD separa o acento da letra; sem tirar as marcas, cada acento viraria um "-" ("co-pia").
    const clean = base.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 34) || "tema";
    let id = clean;
    for (let n = 2; this.rows.some((r) => r.id === id); n++) id = `${clean}-${n}`;
    return id;
  }

  /** Cópia editável do que está na tela. */
  duplicate() {
    const th = copyOf($state.snapshot(this.draft) as Theme);
    th.name = t("studio.copyName", { name: th.name }).slice(0, 40);
    th.id = this.freeId(th.name);
    if (this.isBuiltin) th.author = "";
    return this.store(th);
  }

  /** Tema novo: parte do Noir (a base do schema ainda tem as cores do LoL). */
  blank() {
    const name = t("studio.newName");
    const base = compact(official.main);
    return this.store(normalize({ ...base, id: this.freeId(name), name, author: "", description: "", format: FORMAT }).theme!);
  }

  private async store(th: Theme) {
    if (await this.attempt(() => api.saveTheme(th.id, compact(th)).then(() => true))) {
      this.load(th);
      await this.refresh();
      this.say(t("studio.savedAs", { name: th.name }));
    }
  }

  async choose(th: Theme) {
    if (!(await this.attempt(() => api.chooseTheme(th.id, th.app.window as WindowSize).then(() => true)))) return;
    this.active = th.id;
    this.say(t("studio.inUse", { name: th.name }));
  }

  async save() {
    if (this.isBuiltin) return this.duplicate();
    const { theme } = normalize(compact($state.snapshot(this.draft) as Theme));
    if (!theme) return this.say(t("studio.invalid"));
    if (!(await this.attempt(() => api.saveTheme(theme.id, compact(theme)).then(() => true)))) return;
    this.load(theme);
    if (this.active === theme.id) await this.attempt(() => api.chooseTheme(theme.id, theme.app.window as WindowSize));
    await this.refresh();
    this.say(t("studio.savedAs", { name: theme.name }));
  }

  revert() {
    const th = this.rows.find((r) => r.id === this.draft.id)?.theme;
    if (th) this.load(th);
  }

  async use() {
    if (this.dirty) {
      await this.save();
      if (this.dirty) return;
    }
    await this.choose($state.snapshot(this.draft) as Theme);
  }

  async remove(id: string) {
    if (!(await this.attempt(() => api.deleteTheme(id).then(() => true)))) return;
    if (this.active === id) this.active = MAIN;
    if (this.draft.id === id) this.load(official.main);
    await this.refresh();
  }

  async exportFile() {
    const th = $state.snapshot(this.draft) as Theme;
    const path = await this.attempt(() => api.saveDownload(`${th.id}.lctheme.json`, toBase64(new TextEncoder().encode(text(th)))));
    if (path) this.say(t("studio.exported", { path }));
  }

  async copy(value: string) {
    try {
      await navigator.clipboard.writeText(value);
    } catch {
      const el = document.createElement("textarea");
      el.value = value;
      document.body.appendChild(el);
      el.select();
      document.execCommand("copy");
      el.remove();
    }
    this.say(t("studio.copied"));
  }
  async copyCode() {
    await this.copy(await toCode($state.snapshot(this.draft) as Theme));
  }

  async receive(raw: string) {
    const r = await fromText(raw);
    this.incoming = { ...r, css: !!r.theme && !!(r.theme.css || r.theme.overlayCss) };
  }
  /** Guarda o tema que chegou (nunca por cima de um que você já tem). */
  async accept(withCss: boolean) {
    const th = this.incoming?.theme;
    if (!th) return;
    const own = copyOf(th);
    if (!withCss) own.css = own.overlayCss = "";
    own.id = this.freeId(own.id);
    this.incoming = null;
    await this.store(own);
  }
}

export const studio = new Studio();
