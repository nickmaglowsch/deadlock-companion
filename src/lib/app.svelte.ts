// Estado da janela principal: status da Steam, configurações e os dados das telas.
import { api, type Hero, type HeroStat, type Player, type Rank, type Settings, type Status } from "./api";
import { setLocale } from "./i18n/index.svelte";
import { query } from "./env";

export type Screen = "home" | "heroes" | "builds" | "matchups" | "profile";

/** `?tela=` no navegador e nas prévias do estúdio de temas (no app o endereço não tem parâmetros). */
const FIRST: Record<string, Screen> = { inicio: "home", herois: "heroes", builds: "builds", confrontos: "matchups", perfil: "profile" };

class App {
  status = $state<Status | null>(null);
  settings = $state<Settings | null>(null);
  screen = $state<Screen>(FIRST[query.get("tela") ?? ""] ?? "home");
  /** `?dialogo=config` abre as configurações (prévia do estúdio). */
  settingsOpen = $state(query.get("dialogo") === "config");

  heroes = $state.raw<Hero[]>([]);
  ranks = $state.raw<Rank[]>([]);
  stats = $state.raw<HeroStat[] | null>(null);
  statsError = $state<string | null>(null);
  player = $state.raw<Player | null>(null);
  playerLoading = $state(false);
  playerError = $state<string | null>(null);

  heroById = $derived(new Map(this.heroes.map((h) => [h.id, h])));

  /** Primeira carga; devolve a função que para de ouvir o backend. */
  async init(): Promise<() => void> {
    const [status, settings] = await Promise.all([api.status(), api.settings()]);
    await setLocale(status.locale);
    this.status = status;
    this.settings = settings;
    const un = await api.onStatus((s) => void this.onStatus(s));
    void this.loadAssets();
    void this.loadPlayer();
    return un;
  }

  private async onStatus(s: Status) {
    const before = this.status;
    if (s.locale !== before?.locale) {
      await setLocale(s.locale);
      void this.loadAssets();
    }
    this.status = s;
    if (s.accountId !== before?.accountId) void this.loadPlayer();
  }

  /** Heróis e elos no idioma em uso (nomes vêm do jogo, pelo deadlock-api). */
  async loadAssets() {
    const [heroes, ranks] = await Promise.all([api.heroes().catch(() => []), api.ranks().catch(() => [])]);
    if (heroes.length) this.heroes = heroes;
    if (ranks.length) this.ranks = ranks;
  }

  async loadStats() {
    this.statsError = null;
    try {
      this.stats = await api.heroStats();
    } catch (e) {
      this.statsError = String(e);
    }
  }

  /** `refresh`: pedido do botão "Atualizar" (não espera a validade do cache). */
  async loadPlayer(refresh = false) {
    this.playerLoading = true;
    this.playerError = null;
    try {
      this.player = await api.player(refresh);
    } catch (e) {
      this.playerError = String(e);
    } finally {
      this.playerLoading = false;
    }
  }

  async save(next: Settings) {
    const statsChanged = next.rankTier !== this.settings?.rankTier || next.days !== this.settings?.days || next.gameMode !== this.settings?.gameMode;
    this.settings = await api.saveSettings(next);
    if (statsChanged) {
      this.stats = null;
      if (this.screen === "heroes") void this.loadStats();
    }
  }
}

export const app = new App();

/** `badge` do Deadlock (dezena = tier, unidade = divisão) → tier e divisão. */
export const splitBadge = (badge: number) => ({ tier: Math.floor(badge / 10), division: badge % 10 });
