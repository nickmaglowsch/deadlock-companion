// Estado da tela de builds: herói escolhido, dados dele (no elo e período das configurações) e itens da loja.
import { app } from "$lib/app.svelte";
import { buildsApi, type HeroBuilds, type Metric, type ShopItem } from "./api";

class Builds {
  heroId = $state<number | null>(null);
  data = $state.raw<HeroBuilds | null>(null);
  loading = $state(false);
  error = $state<string | null>(null);
  metric = $state<Metric>("wr");
  /** Seletor de heróis aberto (sem herói, sempre). */
  picking = $state(true);
  /** Qual código foi copiado por último (`suggested:<métrica>` ou `community:<id>`): mostra o passo a passo. */
  copied = $state<string | null>(null);

  items = $state.raw<ShopItem[]>([]);
  itemById = $derived(new Map(this.items.map((i) => [i.id, i])));

  /** O que os dados carregados representam (herói, elo, período, idioma). */
  private loadedKey: string | null = null;
  private itemsLocale: string | null = null;
  private ticket = 0;

  /** Herói, elo, período e idioma de agora (o que a tela deveria mostrar). */
  private wantedKey(): string | null {
    const s = app.settings;
    if (this.heroId == null || !s) return null;
    return `${this.heroId}:${s.rankTier}:${s.days}:${app.status?.locale ?? ""}:${s.gameMode}`;
  }

  select(heroId: number) {
    if (heroId !== this.heroId) this.copied = null;
    this.heroId = heroId;
    this.picking = false;
    void this.ensure();
  }

  /** Carrega o que falta: itens da loja no idioma e os dados do herói, se o filtro mudou. */
  async ensure(force = false) {
    const locale = app.status?.locale ?? "";
    if (this.itemsLocale !== locale) {
      this.itemsLocale = locale;
      buildsApi.shopItems().then((i) => (this.items = i), () => (this.itemsLocale = null));
    }
    const key = this.wantedKey();
    if (key == null || (!force && key === this.loadedKey)) return;
    const ticket = ++this.ticket;
    const heroId = this.heroId!;
    this.loadedKey = key;
    this.loading = true;
    this.error = null;
    if (this.data?.heroId !== heroId) this.data = null;
    try {
      const data = await buildsApi.heroBuilds(heroId);
      if (ticket !== this.ticket) return;
      this.data = data;
      if (!data.wpa && this.metric === "wpa") this.metric = "wr";
    } catch (e) {
      if (ticket !== this.ticket) return;
      this.loadedKey = null;
      this.error = String(e);
    } finally {
      if (ticket === this.ticket) this.loading = false;
    }
  }
}

export const builds = new Builds();

/** Abre a tela de builds no herói (para outras telas chamarem: Heróis, Início…). */
export function openHero(heroId: number) {
  builds.select(heroId);
  app.screen = "builds";
}
