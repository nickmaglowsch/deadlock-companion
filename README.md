# Deadlock Companion

Companion **leve** de [Deadlock](https://store.steampowered.com/app/1422450/Deadlock/) para Windows, com dados do
[deadlock-api.com](https://deadlock-api.com). Nativo (Tauri), sem Overwolf, e **nunca toca no processo do jogo**.

**Site:** [nickmaglowsch.github.io/deadlock-companion](https://nickmaglowsch.github.io/deadlock-companion/) ·
**Baixar para Windows:** [DeadlockCompanion-setup.exe](https://github.com/nickmaglowsch/deadlock-companion/releases/latest/download/DeadlockCompanion-setup.exe)
(última versão publicada em [Releases](https://github.com/nickmaglowsch/deadlock-companion/releases))

> Em desenvolvimento. O plano por fases está em [PLAN.md](PLAN.md).

## O que já faz (F1)
- Reconhece a Steam, a conta logada e se o Deadlock está aberto (só lendo o registro do Windows).
- **Início:** o seu elo e as suas últimas partidas (herói, resultado, K/D/A, almas, duração).
- **Heróis:** win rate, escolha, partidas, KDA e almas por partida de cada herói, no elo e no período que você escolher.
- Idioma automático pelo da Steam (22 idiomas na janela; nomes de heróis do próprio jogo), temas e atualização pelo GitHub.

## Próximas fases
Builds com win rate por item e **código para "Colar build"** no jogo (com o WR no nome das categorias), tier list e
counters, pós-partida contra o próximo elo, overlay. Detalhes e riscos em [PLAN.md](PLAN.md).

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
