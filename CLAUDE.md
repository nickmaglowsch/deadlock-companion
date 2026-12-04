# deadlock-companion — instruções permanentes

Responda **sempre em português**.

## Propósito
App de desktop **leve** (Tauri 2 + Rust + SvelteKit 5/TS) para o **Deadlock** (Valve, appid 1422450): builds com
win rate por item, estatísticas de heróis, perfil e pós-partida, com dados do [deadlock-api.com](https://api.deadlock-api.com/docs).
É um fork de ideias do [lobby-companion](https://github.com/nickmaglowsch/lobby-companion) (LoL): bandeja, temas,
i18n, atualizador e CI vieram de lá. O plano por fases está em [PLAN.md](PLAN.md).

## Telas e módulos (2026-12-03)
| Tela | Backend | Janela |
|---|---|---|
| Início (elo e últimas partidas; clicar abre a partida) | `lib.rs` (`get_player`) | `views/Home.svelte` |
| Heróis: tier list (nota S+…D por WR ajustado pela amostra, tendência) | `meta.rs` | `views/Heroes.svelte`, `lib/meta/` |
| Builds: itens por fase (WR/WPA), habilidades, builds da comunidade, "Copiar build" | `builds.rs`, `build_code.rs` | `views/Builds.svelte`, `views/builds/`, `lib/builds/` |
| Minhas builds: variações por herói (`my-builds.json`), editor, diferença de WR de cada item para a sugerida | `my_builds.rs` | `views/builds/MyBuilds.svelte`, `ItemPicker.svelte`, `lib/builds/mine.svelte.ts` |
| Confrontos: counters e sinergias | `meta.rs` | `views/Matchups.svelte` |
| Modo Normal / Street Brawl em Heróis, Confrontos e Builds (lembrado em `Settings::game_mode`) | `dapi.rs` (`GameMode`, `Scope`) | `views/parts/ModeSwitch.svelte`, `lib/mode/` |
| Partida: resumo contra o próximo elo, placar (só heróis), gráficos, itens, mortes; abre sozinha no fim | `postgame.rs` | `views/Match.svelte`, `views/match/`, `lib/match/` |
| Perfil: seus heróis, evolução do elo (`profile.json`), você contra o próximo elo, percentil | `profile.rs` | `views/Profile.svelte`, `views/profile/` |
| Estado do jogo pelo `console.log` (`-condebug`) e overlay (beta, desligado por padrão) | `gamelog.rs`, `overlay.rs` | `lib/overlay/` |
| Timers manuais no overlay (urna, acampamentos, Mid Boss; tecla F8–F11, desligados por padrão) | `timers.rs` | `lib/overlay/` |
| Configurações no formato do lobby-companion: categorias num menu ao lado, linhas com interruptor, timers em cartões; grava a cada mudança (sem "Salvar") | `settings.rs` | `views/parts/Settings{Dialog,Form,Row}.svelte`, `lib/overlay/OverlaySettings.svelte` |
| Estúdio de temas (janela à parte: cores, fontes, fundos e CSS com prévia ao vivo das telas, salvar, código `LCT1.`, exportar/importar). Abre pelas configurações e pela bandeja. A loja da comunidade está escondida | `themes.rs` (`open_studio`) | `lib/studio/`, `lib/theme/` |

## Regras (obrigatórias)
- **Nunca agir pelo jogador.** Nada no processo do jogo: não lê nem escreve memória, não injeta, não desenha dentro
  do jogo, não mexe no `gameinfo.gi`. Não loga na Steam do usuário nem manda mensagem ao Game Coordinator.
- **Escritas permitidas:** os arquivos do próprio app (configuração e cache) e, a partir da F2, o **clipboard**, só no
  clique (código de build `KLUv…` para "Colar build" no jogo). Gravar `cached_hero_builds.kv3` (nível 2 do PLAN.md) só
  com pedido explícito, desligado por padrão, com o jogo fechado e backup antes. Ampliar esta lista exige pedido explícito.
- **Steam:** só leitura do registro (`HKCU\Software\Valve\Steam`: `SteamPath`, `ActiveProcess\ActiveUser`,
  `Apps\1422450\Running`, `Language`) e de `config/loginusers.vdf` / `steamapps/libraryfolders.vdf` (`steam.rs`).
- **deadlock-api** (`dapi.rs`): cache em disco por URL (assets 24 h, estatística 3 h, jogador 10 min), uma requisição por
  vez com folga, `429`/`503` respeitam `Retry-After`, faixas de tempo arredondadas ao dia. **Nunca** `force_refetch`;
  **nunca** buscar build por id inventado (10 erros/h = 24 h de bloqueio de GC). Jogador protegido (opt-out) = 403 = `None`,
  sem quebrar a tela. Só vai o que a consulta precisa: herói, filtros e o account id do próprio jogador.
- **Elo nas estatísticas** é a **média do lobby** (`average_badge` 0–116: dezena = tier 0–11, unidade = divisão). Dizer isso
  na interface sempre que houver filtro de elo.
- **Street Brawl** (`game_mode=street_brawl`, via `dapi::Scope`): **sem** filtro de elo (o deadlock-api responde 400 a
  `min/max_average_badge` nesse modo; a interface diz "todos os elos") e **sem WPA** (`item-wpa-stats` não tem
  `game_mode`: o botão fica desligado, nunca mostrar o WPA do normal como se fosse do Street Brawl). No modo normal a URL não
  leva `game_mode` (é o padrão), então o cache de antes continua valendo.
- **Abertura automática da partida** (`postgame.rs`): só com o jogo fechado ou, com o `-condebug` ativo, fora de uma
  partida; nunca por cima do jogo. **Overlay:** janela transparente que deixa o clique passar, só em partida e com o jogo
  em primeiro plano; exige "Janela sem bordas"; nunca toca no processo do jogo. **Timers manuais:** a tecla é lida com
  `GetAsyncKeyState` (só o estado do teclado, com o jogo em foco); nunca mandar tecla nem registrar atalho global. Os
  tempos vêm da deadlock.wiki, com a fonte no comentário de `timers::Kind::seconds`.
- **Privacidade:** nenhum nome de outro jogador é salvo. Créditos ao deadlock-api.com e "não afiliado à Valve" no rodapé.
- **Traduções:** toda chave da janela existe nos 22 arquivos de `src/lib/i18n/locales/` (o teste
  `window_translations_are_complete` confere chaves e `{params}`); as do backend em `src-tauri/locales/`.
  Nomes de heróis e itens vêm do jogo, pelo deadlock-api (`?language=`, `steam::assets_language`).
- **Visual:** o tema padrão **Noir** mora no repo (`src/lib/theme/builtin/noir.json`, embutido no build; a lista
  `OFFICIAL` de `official.svelte.ts`, o `themes::DEFAULT` e o `DEFAULT` do schema usam o id `noir`). Cores tiradas do CSS
  do próprio jogo (Panorama, `citadel_base_styles.css`: `#10130D`, creme `#FFEFD7`, almas `#70F8C1`, verde `#5FE69E`) e
  fontes OFL embutidas (Gloock nos títulos, Jost no texto). O estúdio de temas veste sempre o Noir (não o tema em edição)
  e só mostra os campos do formato (herdado do lobby) que mudam algo aqui (`studio/fields.ts`). O ícone (`app-icon.svg` → `npx tauri icon app-icon.svg`, depois
  copiar `128x128.png` para `src/lib/assets/logo.png` e `64x64.png` para `static/favicon.png`) é original: fechadura
  num distintivo art déco. **Nunca** usar logo, arte ou fontes da Valve; inspiração, não cópia.
- CI exige `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `npm run check` e `npm run build`.

## Como adicionar um recurso (vários PRs em paralelo)
- Backend: um módulo próprio (`src-tauri/src/<recurso>.rs`); chamadas novas ao deadlock-api num `impl Dapi` dentro
  desse módulo (ou em `dapi/<recurso>.rs`), usando `Dapi::get` + `dapi::query` (cache e ritmo já resolvidos). Em
  `lib.rs`, só o `pub mod` e os comandos no `generate_handler!`.
- Janela: tipos e chamadas em `src/lib/<recurso>/api.ts` (com `call`/`on` exportados de `$lib/api`), telas em
  `src/lib/views/<Tela>.svelte`; dados de exemplo para o navegador num `src/lib/<recurso>/mock.ts`, ligado no
  `mock()` de `src/lib/mock.ts` por um `if (cmd …)` no começo.
- Traduções com prefixo próprio (`builds.*`, `match.*`…), nos 22 arquivos.
- Configuração nova: uma `SettingsRow` (título, descrição e o controle) na categoria certa de `views/parts/SettingsForm.svelte`;
  recurso do overlay com liga/desliga próprio: um cartão na grade de `overlay/OverlaySettings.svelte`.
- Tela nova: um `?tela=`/parâmetro que o mock entenda e uma entrada em `src/lib/studio/screens.ts` (prévia no estúdio);
  variável nova do tema (`var(--…)`) numa tela: o campo em `src/lib/studio/fields.ts`.
- PR por recurso, a partir da `main`; o CI (`ci.yml`) tem que passar.

## Fatos verificados (2026-12-03)
- `GET /v1/assets/heroes?language=brazilian&only_active=true`: 44 heróis; imagens em `assets-bucket.deadlock-api.com`
  (`images.icon_image_small_webp`, `icon_hero_card_webp`).
- `GET /v1/analytics/hero-stats?min_unix_timestamp=&min_average_badge=&max_average_badge=`: uma linha por herói
  (`hero_id, wins, losses, matches, total_kills, total_deaths, total_assists, total_net_worth…`). Cada partida soma
  12 linhas (6 por time), então escolha = 12 × matches / Σmatches.
- Street Brawl (`game_mode=street_brawl`): 4 × 4 (Σ`matches` do `hero-stats` / `total_matches` do `game-stats` ≈ 8,
  então escolha = 8 × matches / Σmatches), partidas de ~15 min (por isso as fases da build são 0–5, 5–10 e 10+ min).
  ~800 mil partidas em 14 dias; `bucket=avg_badge` devolve tudo no balde 0. `hero-stats`, `item-stats`,
  `ability-order-stats`, `hero-counter-stats` e `hero-synergy-stats` aceitam o modo; `item-wpa-stats` e `/v1/builds` não.
- `GET /v1/players/{id}/rank` → `{badge, rank, subrank, last_match}` (badge 0 = sem ranqueada recente).
- `GET /v1/players/{id}/match-history` → `match_id, hero_id, start_time, match_duration_s, match_result` (time vencedor),
  `player_team, player_kills/deaths/assists, net_worth, last_hits…`. Vitória = `match_result == player_team`.
- `GET /v1/assets/ranks` → tiers 0–11 (Obscurus … Eternus) com `name`, `color`, `images`.

## Ambiente deste PC
- Rust via rustup, VS Build Tools 2022 (C++), Node 24.

## Comandos
```bash
npm run tauri dev            # app
npm run dev                  # só a UI no navegador, com dados de src/lib/mock.ts
                             # ?lang=ja_JP outro idioma · ?semconta=1 sem conta da Steam · ?jogo=1 Deadlock aberto
                             # ?janela=1 mostra os botões da janela · ?partida=1 a tela da partida
                             # ?overlay=1 o overlay (&fase=matchIntro, &timers=0) · ?protegido=1 / ?semelo=1 no perfil
                             # ?brawl=1 abre no modo Street Brawl
                             # ?estudio=1 o estúdio de temas (temas salvos no localStorage) · ?tema=<id> outro tema
                             # ?tela=herois|builds|confrontos|perfil · &aba=scoreboard (com ?partida=1)
                             # ?dialogo=config as configurações (&secao=app|dados|partida|overlay|sobre) · ?update=1 o aviso de versão nova
npm run check && npm run build
cd src-tauri && cargo test && cargo clippy --all-targets -- -D warnings
cargo run -- --diag          # Steam (conta, jogo aberto, idioma, pasta), heróis, estatística (e a do Street Brawl) e o seu elo/histórico
cargo run -- --build-code infernus [wr|wpa] [brawl]   # build sugerida e o código para "Colar build" no jogo
cargo run -- --gamelog [console.log]          # estados da partida lidos do console (-condebug)
```
