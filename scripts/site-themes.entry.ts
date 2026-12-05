// O que o site (site/assets/site.js) usa dos temas: a MESMA conferência (`normalize`) e o MESMO CSS
// (`cssFor`) da janela do app, num bundle (site/assets/themes.js, gerado por scripts/site-themes.mjs).
// O CSS próprio do tema (`css`, `overlayCss`) não entra no site: lá só valem os campos do formato.
// O gerador acrescenta ao bundle `OFFICIAL_THEMES`, os JSONs dos temas embutidos (lista `OFFICIAL` do app).
import { cssFor } from "../src/lib/theme/apply";
import { normalize } from "../src/lib/theme/schema";

/** CSS de um tema (o JSON como veio da loja), ou null se ele não passa na conferência do app. */
export function themeCss(raw: unknown): string | null {
  const { theme } = normalize(raw);
  if (!theme) return null;
  return cssFor({ ...theme, css: "", overlayCss: "" }, false);
}
