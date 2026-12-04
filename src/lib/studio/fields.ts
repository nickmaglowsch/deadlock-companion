// Campos do tema que o estúdio mostra. O formato (`theme/schema.ts`) veio do lobby-companion e ainda
// tem os campos do LoL (layouts da seleção, tier list em cartões, janelinhas do overlay…): eles
// continuam valendo no JSON (um tema do lobby abre aqui), mas o estúdio só mostra os que mudam alguma
// coisa nas telas deste app. Ao usar uma variável nova do tema numa tela, ponha o campo aqui.

export const SHOWN: Record<string, readonly string[]> = {
  colors: ["bg", "panel", "panel2", "line", "active", "text", "muted", "accent", "accentDim", "onAccent", "good", "bad", "ally", "enemy", "physical", "mixed", "magic"],
  shape: ["radius", "control", "pill", "border"],
  type: ["family", "headFamily", "scale", "headTransform", "headSpacing", "headWeight", "headColor"],
  effects: [
    "background", "panel", "topbar", "topbarBg", "logoSize", "shadow", "dialogShadow", "primary", "primaryBg", "primaryText",
    "buttonBg", "buttonBorder", "cardBorder", "blur", "speed", "scrollbar", "scrollbarTrack", "scrollbarSize", "scrollbarRadius",
    "focus", "selection", "inputBg", "control",
  ],
  app: ["scheme", "window"],
};

/** Estilo do overlay (`overlay.style`): o painel da build usa estes. */
export const OVERLAY_SHOWN: readonly string[] = ["bg", "border", "text", "muted", "accent", "good", "bad", "radius", "borderWidth", "opacity", "shadow", "family", "weight", "scale"];

/** O que o campo quer dizer aqui, quando é diferente do texto do LoL que está no `schema.ts`. */
export const DOCS: Record<string, string> = {
  "colors.physical": "Weapon items (orange in the game's shop).",
  "colors.mixed": "Vitality items (green in the game's shop).",
  "colors.magic": "Spirit items (purple in the game's shop).",
  "colors.ally": "Your team in the post-game charts.",
  "colors.enemy": "Enemy team in the post-game charts.",
  "app.window": "[width, height] of the main window. null = 960 × 680.",
};
