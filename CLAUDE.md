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
| Início (elo e últimas partidas com V–D e WR da fila escolhida; clicar abre a partida; "Atualizar" ignora o cache com folga de 1 min; "Partida nova demorando?" explica o amigo-bot do deadlock-api e linka `/patron` e `/ingest-cache`) | `lib.rs` (`get_player`), `dapi.rs` (`get_refreshed`) | `views/Home.svelte` |
| Fila das suas partidas (todas / ranqueadas / casuais / Street Brawl) no Início, em "Seus heróis" e em "Você contra o próximo elo" do Perfil (lembrada em `Settings::queue`; a fila de uma partida do histórico é `Queue::of`, igual a `queueOf` em `lib/queue/`). Lista vazia com uma fila escolhida diz "nenhuma partida sua em {fila}" (`emptyText`/`noneInQueue`), não que a conta não tem partidas | `dapi.rs` (`Queue`) | `views/parts/QueueSwitch.svelte`, `lib/queue/` |
| Heróis: tier list (nota S+…D por WR ajustado pela amostra, tendência) | `meta.rs` | `views/Heroes.svelte`, `lib/meta/` |
| Builds: itens por fase (WR/WPA), habilidades, builds da comunidade, "Copiar build" | `builds.rs`, `build_code.rs` | `views/Builds.svelte`, `views/builds/`, `lib/builds/` |
| Builds do alto elo (à moda do mod "Better Builds"), duas fontes num seletor (lembradas em `Settings::top_source`/`top_region`): **Elo alto** (padrão), as builds publicadas mais usadas nas partidas de Ascendente+ (senão Fantasma+), com WR; **Jogadores do topo** (issue #17), as usadas pelos 30 primeiros do leaderboard do herói na região escolhida e as que os 5 primeiros publicaram, com o lugar do autor (nunca o nome); só modo normal | `top_builds.rs` | `views/builds/TopBuilds.svelte` |
| Minhas builds: variações por herói (`my-builds.json`), editor, diferença de WR de cada item para a sugerida | `my_builds.rs` | `views/builds/MyBuilds.svelte`, `ItemPicker.svelte`, `lib/builds/mine.svelte.ts` |
| Confrontos: counters e sinergias | `meta.rs` | `views/Matchups.svelte` |
| Modo Normal / Street Brawl em Heróis, Confrontos e Builds (lembrado em `Settings::game_mode`) | `dapi.rs` (`GameMode`, `Scope`) | `views/parts/ModeSwitch.svelte`, `lib/mode/` |
| Partida: relatório curto no topo (2–3 frases, `lib/match/report.ts`); resumo contra a sua última vitória com o herói ou a média das últimas 5 (só pelo histórico, sem dano; lembrado em `Settings::match_reference`), com as contagens levadas à duração da partida como a média do elo, e contra o próximo elo; placar (só heróis), gráficos, itens, mortes; abre sozinha no fim | `postgame.rs` | `views/Match.svelte`, `views/match/`, `lib/match/` |
| Perfil: seus heróis, evolução do elo (`profile.json`), você contra o próximo elo (suas partidas e a referência da fila escolhida; no Street Brawl, sem elo, a seção só explica), percentil | `profile.rs` | `views/Profile.svelte`, `views/profile/` |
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
  sem quebrar a tela. Só vai o que a consulta precisa: herói, filtros e o account id do próprio jogador (e, nos "Jogadores do
  topo", os account ids que o leaderboard do próprio deadlock-api deu). Resposta com nome de outro jogador (leaderboard)
  não vai inteira para o cache: `Dapi::get_reduced` guarda só o que a tela usa.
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
- **Temas embutidos:** Noir (padrão) e Coringa (pedido de 2026-12-04: roxo, verde-ácido e laranja; só cores, mesmas
  fontes do Noir), em `src/lib/theme/builtin/` e na lista `OFFICIAL`.
- **Visual:** o tema padrão **Noir** mora no repo (`src/lib/theme/builtin/noir.json`, embutido no build; a lista
  `OFFICIAL` de `official.svelte.ts`, o `themes::DEFAULT` e o `DEFAULT` do schema usam o id `noir`). Cores tiradas do CSS
  do próprio jogo (Panorama, `citadel_base_styles.css`: `#10130D`, creme `#FFEFD7`, almas `#70F8C1`, verde `#5FE69E`) e
  fontes OFL embutidas (Gloock nos títulos, Jost no texto). O estúdio de temas veste sempre o Noir (não o tema em edição)
  e só mostra os campos do formato (herdado do lobby) que mudam algo aqui (`studio/fields.ts`). O ícone (`app-icon.svg` → `npx tauri icon app-icon.svg`, depois
  copiar `128x128.png` para `src/lib/assets/logo.png` e `64x64.png` para `static/favicon.png`) é original: fechadura
  num distintivo art déco. **Nunca** usar logo, arte ou fontes da Valve; inspiração, não cópia.
- **Site** (`site/`, GitHub Pages pelo `pages.yml`; pedido do usuário em 2026-12-04): **segue o design system do app**,
  o mesmo da janela. Três folhas, nesta ordem: `assets/fonts/fonts.css` (Gloock e Jost servidas daqui, nenhuma fonte ou
  script de terceiros), `assets/noir.css` (os tokens: o `:root` que a janela aplica com o Noir, **gerado** do `noir.json`)
  e `assets/dc.css` (as peças: cópia das comuns de `+page.svelte` — `button`, `.primary`, `.lc-card`, `.lc-seg`,
  `.lc-stats`, `.lc-label`, títulos — e da barra do topo de `Main.svelte`). Os nomes são as variáveis do app (`--gold`,
  `--panel`, `--r-md`, `--font-head`, `--h-case`…): **nada de cor, fonte ou raio solto** no `dc.css` nem no HTML (as
  amostras de cor dos temas são a exceção). Exceções só do site: h1 da capa até `--t-display` e títulos de seção até
  `--t-3xl` × 1,5. Sem outro sistema de CSS, efeito ou animação de rolagem. Mudou uma peça comum no app: mudar o `dc.css`.
  - **Temas no site:** a seção `#temas` lista os temas embutidos do app (a lista `OFFICIAL` de `official.svelte.ts`,
    na mesma ordem: hoje Noir e Coringa) e os da loja (a mesma do app: `store.rs`, `BASE`; hoje o
    `lobby-companion-themes`; um id do app vindo da loja é ignorado) e veste o **site inteiro** com o escolhido. O tema
    passa pelo **mesmo código do app**: `assets/themes.js` é um bundle de `normalize` (`schema.ts`) + `cssFor`
    (`apply.ts`) com os JSONs de `builtin/` (sem as fontes embutidas) em `OFFICIAL_THEMES`, feito por
    `scripts/site-themes.mjs` (entrada `scripts/site-themes.entry.ts`); um tema embutido novo aparece sozinho.
    O CSS próprio do tema (`css`) não entra no site.
    A escolha fica no `localStorage` (`dc-site-theme`, já como CSS) e o `<head>` de cada página a aplica antes de
    desenhar; a loja só é pedida quando a seção chega perto da tela. Mudou `schema.ts`, `apply.ts`, a lista `OFFICIAL`
    ou um JSON de `builtin/`: `node scripts/site-themes.mjs` e commitar os dois arquivos (o CI roda `--check` e falha se
    estiverem velhos).
  - O `pages.yml` troca só os `data-release="version|date|sha256"` do `index.html` (manter esses atributos).
    Mudança só em `site/`, `scripts/site-themes*` e `scripts/serve-site.mjs` **não gera versão** do app (`paths-ignore`
    do `auto-release.yml`). Conferir antes do PR: `node scripts/serve-site.mjs` (http://localhost:4321).
- CI exige `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `npm run check`, `npm run build`
  e `node scripts/site-themes.mjs --check`.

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
  Só conta **amiga de um bot** do deadlock-api tem o histórico lido ao vivo da Steam; as outras, só o que já foi
  coletado (a partida nova pode demorar mesmo com "Atualizar"). Vira amiga pela prioridade paga
  (`deadlock-api.com/patron`, Patreon: a página mostra o convite do bot); de graça, a ferramenta de ingestão
  (`deadlock-api.com/ingest-cache`) manda cada partida quando o jogo a carrega. Saber se já é amiga só pelo
  `/v1/patron/steam-accounts/{id}/bot-friend`, que exige chave de API de patrono: o app não usa, só explica e linka.
- `GET /v1/assets/ranks` → tiers 0–11 (Obscurus … Eternus) com `name`, `color`, `images`. As imagens por divisão
  (`subrank1_webp`… `small_subrank1_webp`) vêm de `api.deadlock-api.com/v1/assets/ranks/{tier}/{div}/image` (por isso
  esse host está no `img-src` da CSP); `small`/`small_webp` só existem no tier 0.

## Fatos verificados (2026-12-04)
- Histórico (`match-history`): `game_mode` 1 = normal, 4 = Street Brawl; `match_mode` 1 = sem ranque (casual),
  4 = ranqueada, 2 = lobby privado. Só quem é amigo de um bot do deadlock-api tem o histórico ao vivo da Steam (limite
  10/h por IP); os outros veem o que eles já coletaram.
- `/v1/players/hero-stats` aceita `match_mode` (`ranked`, `unranked`…) e `game_mode`; o padrão é `ranked,unranked` normal.
- `/v1/analytics/hero-build-stats?hero_ids=&min_average_badge=&min_matches=` → `hero_build_id, wins, losses, matches,
  players` (a build escolhida no início da partida, só builds que estão no banco deles; sem `game_mode`). A build vem de
  `/v1/builds?hero_id=&build_id=&only_latest=true` (busca no banco, nunca o Game Coordinator).

## Fatos verificados (2026-12-05)
- `/v1/analytics/hero-build-stats` não aceita `game_mode`: o openapi só lista `match_mode` (`unranked`, `private_lobby`,
  `coop_bot`, `ranked`, `server_test`, `tutorial`, `hero_labs`) e `&game_mode=street_brawl` é ignorado (mesmo resultado).
  Por isso "Builds do alto elo" fica no modo normal (com o aviso no Street Brawl) e a #20 foi fechada.
- **Vigia do deadlock-api** (`scripts/upstream-watch.mjs` + `.github/workflows/upstream-watch.yml`, toda segunda e à
  mão): lê o openapi e diz se `hero-build-stats`, `item-wpa-stats` e `/v1/builds` passaram a aceitar o modo
  (`game_mode`, ou Street Brawl no `match_mode`). Quando o `hero-build-stats` aceitar, **reabre a #20** com um comentário
  (uma vez só: marca `<!-- upstream-watch:… -->`); as outras só aparecem no resumo do job. Rota que sumiu do openapi
  faz o job falhar. Lacuna nova sem o modo: uma entrada em `GAPS` do script (com a issue, se houver). Não gera versão.
- Issue #17: o mod **Better Builds** (gamebanana.com/mods/725437, de paul lock) não traz lista fixa de builds: a aba "High Elo"
  pede a lista a um relay (`builds.braydendwyer.com`, que usa o deadlock-api) e mostra as builds **escritas por um
  "jogador confiável" ou usadas por pelo menos dois deles** (últimos 14 dias), com ordem "Best" pelo elo do autor e uso.
  "Confiável" = jogadores do leaderboard (NA e EU), da Night Shift (DLNS) e **contas escolhidas à mão**. Fonte: o código
  da integração no QOL Lock (github.com/civo7/QOLLOCK, `docs/features/ql_better_builds.md` e
  `panorama/scripts/manifests/ql_better_builds/{relay,rows,browser}.js`), lido como texto; o `build_gem.zip` não foi baixado.
- `/v1/leaderboard/{Europe|NAmerica|SAmerica|Asia|Oceania}/{hero_id}` → `entries[]` com `account_name`, `rank` (lugar) e
  `possible_account_ids` (o nome não é único: só a entrada com **um** id serve; ~metade no top 30 da Europa).
  Atualiza de hora em hora. O do herói difere do geral (`/v1/leaderboard/{região}`, 1000 entradas).
- `hero-build-stats` aceita `account_ids=a,b,c`: `players` vira quantos desses jogadores usaram a build.
- `/v1/builds?author_id=&hero_id=&only_latest=true` (banco): os primeiros do leaderboard quase nunca publicam builds do
  herói (0 em 11 testados no Infernus/Europa); a fonte do topo vale mais pelo uso que pela autoria.

## Ambiente deste PC
- Rust via rustup, VS Build Tools 2022 (C++), Node 24.

## Comandos
```bash
npm run tauri dev            # app
npm run dev                  # só a UI no navegador, com dados de src/lib/mock.ts
                             # ?lang=ja_JP outro idioma · ?semconta=1 sem conta da Steam · ?jogo=1 Deadlock aberto
                             # ?janela=1 mostra os botões da janela · ?partida=1 a tela da partida
                             # ?overlay=1 o overlay (&fase=matchIntro, &timers=0) · ?protegido=1 / ?semelo=1 no perfil
                             # ?brawl=1 abre no modo Street Brawl · ?topo=1 "Builds do alto elo" nos jogadores do topo
                             # ?semranqueada=1 só 2 casuais no histórico (Ranqueadas e Street Brawl vazias no Início e no Perfil)
                             # ?estudio=1 o estúdio de temas (temas salvos no localStorage) · ?tema=<id> outro tema
                             # ?tela=herois|builds|confrontos|perfil · &aba=scoreboard · &semvitoria=1 sem vitória anterior (com ?partida=1)
                             # ?dialogo=config as configurações (&secao=app|dados|partida|overlay|sobre) · ?update=1 o aviso de versão nova
npm run check && npm run build
cd src-tauri && cargo test && cargo clippy --all-targets -- -D warnings
cargo run -- --diag          # Steam (conta, jogo aberto, idioma, pasta), heróis, estatística (e a do Street Brawl) e o seu elo/histórico
cargo run -- --build-code infernus [wr|wpa] [brawl]   # build sugerida e o código para "Colar build" no jogo
cargo run -- --gamelog [console.log]          # estados da partida lidos do console (-condebug)
cargo run -- --top-builds infernus [topo] [europe|north_america|south_america|asia|oceania]   # o cartão "Builds do alto elo"
node scripts/serve-site.mjs   # o site (site/) em http://localhost:4321
node scripts/site-themes.mjs  # refaz site/assets/themes.js e noir.css a partir do código de temas do app
node scripts/upstream-watch.mjs [--file openapi.json]  # o deadlock-api já aceita o modo onde hoje não aceita?
```
