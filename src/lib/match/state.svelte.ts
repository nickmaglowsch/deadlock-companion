// Qual partida a janela mostra (`views/Match.svelte`), aberta pelo histórico ou pelo fim da partida.
import { app } from "$lib/app.svelte";
import { matchApi, type ItemAsset } from "./api";

class MatchView {
  /** Partida aberta (null = nenhuma; a tela inicial volta). */
  id = $state<number | null>(null);
  /** Itens da loja por id (carregados uma vez por idioma). */
  items = $state.raw<Map<number, ItemAsset>>(new Map());
  private itemsLocale: string | null = null;

  open(id: number) {
    app.screen = "home";
    this.id = id;
  }

  close() {
    this.id = null;
  }

  async loadItems() {
    const locale = app.status?.locale ?? "";
    if (this.itemsLocale === locale && this.items.size) return;
    this.itemsLocale = locale;
    try {
      this.items = new Map((await matchApi.items()).map((i) => [i.id, i]));
    } catch {
      this.itemsLocale = null;
    }
  }
}

export const matchView = new MatchView();

/** Liga a abertura automática (evento do backend e a partida que esperava a janela nascer). */
export function startMatch(): () => void {
  let un: (() => void) | undefined;
  let gone = false;
  const opened = (id: number) => {
    matchView.open(id);
    // Já chegou pelo evento: não precisa esperar a próxima janela.
    void matchApi.takePending().catch(() => {});
  };
  void matchApi.onOpen(opened).then((u) => (gone ? u() : (un = u)));
  void matchApi.takePending().then((id) => {
    if (id != null) matchView.open(id);
  }, () => {});
  return () => {
    gone = true;
    un?.();
  };
}
