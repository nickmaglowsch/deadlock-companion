# Deadlock Companion

Companion **leve** de [Deadlock](https://store.steampowered.com/app/1422450/Deadlock/) para Windows, com dados do
[deadlock-api.com](https://deadlock-api.com). Nativo (Tauri), sem Overwolf, e **nunca toca no processo do jogo**.

**Site:** [nickmaglowsch.github.io/deadlock-companion](https://nickmaglowsch.github.io/deadlock-companion/) ·
**Baixar para Windows:** [DeadlockCompanion-setup.exe](https://github.com/nickmaglowsch/deadlock-companion/releases/latest/download/DeadlockCompanion-setup.exe)
(última versão publicada em [Releases](https://github.com/nickmaglowsch/deadlock-companion/releases))

> Em desenvolvimento. O plano por fases está em [PLAN.md](PLAN.md).

## O que faz
- **Início:** o seu elo e as suas últimas partidas; clicar numa partida abre a análise.
- **Heróis:** tier list com nota (S+ a D) pelo win rate ajustado pela amostra, tendência no período, escolha, KDA e almas.
- **Builds:** itens por fase (início, meio, fim) com win rate ou WPA, ordem de habilidades, builds mais favoritadas da
  comunidade e **"Copiar build"**: um código para colar no editor de builds do jogo, com o WR no nome das categorias
  (*em teste no jogo*).
- **Confrontos:** contra quem cada herói vai bem ou mal, e os melhores e piores aliados.
- **Pós-partida:** você contra a média do seu herói no próximo elo, placar (só heróis), gráficos, itens e mortes; abre
  sozinho no fim da partida, nunca por cima do jogo.
- **Perfil:** os seus heróis contra a média, evolução do elo, você contra o próximo elo e o seu percentil.
- **Overlay na partida** (beta, desligado por padrão): herói, relógio e o checklist da build por fase. Precisa de "Janela
  sem bordas" e da opção de inicialização `-condebug` (o app lê o console do jogo; nunca toca no processo).
- Idioma automático pelo da Steam (22 idiomas; nomes de heróis e itens do próprio jogo), tema Noir e atualização pelo GitHub.

O filtro de elo das estatísticas é o **elo médio da partida** (como no deadlock-api.com), não o de cada jogador.

## Desenvolvimento
Pré-requisitos (Windows): [Rust](https://rustup.rs), Visual Studio Build Tools com "Desenvolvimento para desktop com C++", Node 20+.

```bash
npm install
npm run tauri dev        # app
npm run dev              # só a interface no navegador, com dados de exemplo
cd src-tauri && cargo run -- --diag   # Steam, API e o seu elo pelo terminal
```

> Não afiliado à Valve nem ao deadlock-api.com. Privacidade: o app fala com o deadlock-api.com (herói, filtros e o
> id da **sua** conta da Steam, para o seu elo e histórico) e com o GitHub, para saber se há versão nova.
