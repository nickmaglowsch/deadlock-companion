// Escolhas da tela de confrontos que sobrevivem à troca de tela (e o atalho vindo da tier list).
export const metaState = $state({
  /** Herói escolhido nos confrontos. */
  hero: null as number | null,
  /** Só inimigos e aliados da mesma lane (`same_lane_filter`). */
  sameLane: false,
});
