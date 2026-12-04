# Deadlock Companion: plano

Fork de ideias do [lobby-companion](https://github.com/nickmaglowsch/lobby-companion) para o Deadlock (Valve, appid 1422450).
É a mesma base (Tauri 2 + Rust + SvelteKit 5, temas, i18n, bandeja, overlay e atualizador), com a mesma filosofia: um app leve, nativo e sem Overwolf, que **nunca age pelo jogador**.
Os dados vêm do [deadlock-api.com](https://api.deadlock-api.com/docs) e a referência de concorrente é o [statlocker.gg](https://statlocker.gg).

> Pesquisa feita em 2026-12-03. Os itens marcados com **[spike]** ainda precisam ser conferidos no jogo antes de virar recurso.

---

## 1. O que muda em relação ao LoL

| | lobby-companion (LoL) | deadlock-companion |
|---|---|---|
| Cliente local | LCU (REST + WebSocket, escreve runas e itens) | **Não existe.** Não há API local nem GSI |
| Fonte de estatística | lolalytics (endpoint não oficial) | **deadlock-api.com**: aberta, MIT, CORS `*`, sem chave, com OpenAPI e cliente Rust |
| Importar build | `POST` no LCU | **Código de colar** (Base64 de zstd de `CMsgHeroBuild`): o jogador usa "Colar build" no editor de builds |
| Fase do jogo | evento do LCU | registro do console (`-condebug` → `game/citadel/console.log`) + registro do Windows/processo |
| Quem é o jogador | sessão do LCU | `HKCU\Software\Valve\Steam\ActiveProcess\ActiveUser` (account id SteamID3) |
| Dados ao vivo da partida | Live Client Data API (porta 2999) | **Não há equivalente seguro.** Ler a memória do jogo arrisca o VAC e o GEP é exclusivo do Overwolf |

Ou seja: a parte de **build, estatística, perfil e pós-partida** passa inteira para o Deadlock (e fica até mais rica). A parte de **overlay ao vivo** fica bem mais limitada que no LoL.

---

## 2. Dados: deadlock-api.com

Base: `https://api.deadlock-api.com`. Os assets agora ficam em `/v1/assets/*`, porque o `assets.deadlock-api.com` morreu. As imagens vêm de `assets-bucket.deadlock-api.com`.

| Recurso do app | Endpoint |
|---|---|
| WR por herói / tier list por elo | `/v1/analytics/hero-stats` (`min/max_average_badge`, `bucket=avg_badge`) |
| WR por item, **por momento da compra** | `/v1/analytics/item-stats?hero_id=&min/max_bought_at_s=` (ou `bucket=game_time_min`) |
| **WPA por item** (equivale ao WPA do lobby-companion) | `/v1/analytics/item-wpa-stats` (`owned_item_id` = "o que comprar depois disso") |
| Núcleo / combos de itens | `item-permutation-stats`, `item-flow-stats`, `build-item-stats` |
| Ordem de habilidades | `ability-order-stats`, `ability-order-tree`, `ability-max-first-stats` |
| Builds da comunidade | `/v1/builds?hero_id=&sort_by=weekly_favorites`, `/v1/analytics/hero-build-stats` |
| Counters e sinergia | `hero-counter-stats`, `hero-synergy-stats`, `lane-matchup-stats` |
| Perfil | `/v1/players/{id}/match-history`, `/rank`, `/v1/players/hero-stats`, `mate-stats`, `enemy-stats` |
| Pós-partida | `/v1/matches/{id}/metadata`, `/v1/analytics/player-performance-curve` |
| Assets e idiomas | `/v1/assets/heroes`, `items`, `ranks`, com 29 idiomas (`language=`) |
| Patches | `/v2/patches` |

**Regras de uso** (mesma disciplina do lolalytics):
- Faixa de tempo arredondada para a hora ou o dia, para acertar o cache do Cloudflare (`max-age=3600`).
- Cache local de 1 a 6 h.
- Tratar `429`, `503` e `Retry-After`.
- Nunca usar `force_refetch`. Ele tem limite de 1 por hora.
- Builds por ID: nunca buscar ID inventado. Dez buscas por builds inexistentes numa hora dão 24 h de bloqueio.
- Jogador "protegido" (fez opt-out em deadlock-api.com/data-privacy) responde 403 ou fica fora da lista. A janela tem de lidar com isso sem quebrar.
- Chave de API é opcional e gratuita (pedida pelo Discord). Vale pedir uma para o app antes de lançar.
- Créditos ao deadlock-api.com no rodapé e no README. Não é exigido, mas é o certo.

O elo é a **média do lobby** (`average_badge` 0–116: a dezena é o tier e a unidade é a subdivisão), não o elo individual. Isso tem de estar escrito na interface.

---

## 3. Importar builds ("loadouts")

As builds ficam no Game Coordinator, com uma cópia local em
`<Steam>\userdata\<accountId>\1422450\remote\cfg\cached_hero_builds.kv3`. Esse arquivo é KV3 binário e sincroniza com o Steam Cloud.

### Nível 1, padrão (risco ~zero): código no clipboard
- O jogo tem **"Copiar build"** e **"Colar build"** no editor de builds.
- O código é `Base64(zstd(CMsgHeroBuild))` e começa com `KLUv`. Não tem assinatura.
- O app gera o código a partir dos dados do deadlock-api e copia. O jogador faz Build Browser → Criar/Editar → Opções → **Colar build** → Salvar.
- **O equivalente do "WR no título do bloco"** do conjunto de itens do LoL:
  - as categorias da build ganham nomes como `Início · WR 54%`, `Meio · WPA +2,1`;
  - cada item pode levar uma `annotation` curta ("contra cura", "WR 57%").
  - Esse texto aparece na loja dentro da partida.
- Ordem de habilidades e `imbue_target_ability_id` entram na mesma build.
- IDs de item, habilidade e tag são MurmurHash2 do nome interno com seed `0x31415926`. O `/v1/assets/items` já traz o id.
- Protobuf: `citadel_gcmessages_common.proto` (SteamDatabase/GameTracking-Deadlock), compilado com `prost`.
- **[spike]** Conferir no jogo: o código colado abre? Os nomes de categoria e as anotações aparecem na loja? Qual o limite de tamanho do texto?

### Nível 2, opcional e desligado por padrão: gravar direto em "Minhas builds"
- Edita `cached_hero_builds.kv3` **só com o Deadlock fechado**, com backup antes, mantendo favoritas, últimas usadas e IDs. É o mesmo que deadlock-build-sync e deadlock-plus fazem.
- Ganho: a build já aparece no jogo, sem colar.
- Riscos:
  - conflito com o Steam Cloud **[spike]**;
  - o formato pode mudar a cada patch;
  - é uma escrita em arquivo do jogo, então precisa de aviso claro e do mesmo tratamento da "lista de escrita permitida" do LCU.
- Fica para depois do nível 1 estar sólido.

### Fora de escopo
- Logar na conta Steam do usuário para mandar `UpdateHeroBuild`/`UpdateHeroBuildPreference` ao GC. Exige credenciais, conflita com o jogo aberto e fica em zona cinzenta do contrato da Steam.
- Mod de HUD (Panorama, VPK em `addons`). É outro produto e tem outro risco.

---

## 4. Overlay e estado do jogo

**O que dá para saber sem tocar no processo:**
- O jogo está aberto: processo `deadlock.exe` ou `HKCU\Software\Valve\Steam\Apps\1422450\Running`.
- Quem é o jogador: `ActiveUser` no registro, com `loginusers.vdf` de reserva.
- Fase e herói, com `-condebug` (o jogador adiciona nas opções de inicialização; o app ensina e confere se o `console.log` está sendo escrito):
  - `OnGameStateChanged: <Estado>` (HeroSelection, MatchIntro, InProgress, PostGame…)
  - `Loaded hero n/hero_xxx`
  - `Connected to` / `Disconnecting`
  - **[spike]** O console traz match id, horário da partida ou nomes de jogadores? Isso decide o scout e o pós-partida automático.
- Depois da partida, o match id aparece no histórico do deadlock-api (com atraso) ou no cache HTTP da Steam (`appcache/httpcache`, URLs `.meta.bz2`). **[spike]**

**O que NÃO dá** sem ler memória ou usar o Overwolf: almas, itens, placar, relógio da partida e posições, ao vivo.

**Overlay v1 (realista):**
- Exige "Janela sem bordas" (igual ao LoL). Janela clique-através, sem roubar o foco. **[spike]** Também funciona em "Tela cheia cooperativa"?
- Mostra a **checklist da build** do herói: próximo item por fase, com WR/WPA. O jogador marca o que comprou (clique ou tecla). Um palpite pelo tempo desde `InProgress` é possível, mas sem relógio exato.
- Mostra a ordem de habilidades.
- Tem um **scout** na tela de seleção, só se o spike achar os jogadores da partida. A pesquisa no `/v1/matches/active` só cobre as 200 partidas assistíveis.
- Timers manuais (urna, acampamentos): o jogador aperta, o app conta. Igual ao timer de feitiço do LoL, desligado por padrão.

**Não faz:** ler memória, injetar, desenhar dentro do jogo, mexer no `gameinfo.gi`.

---

## 5. Mapeamento de recursos do lobby-companion

| lobby-companion | Deadlock | Fase |
|---|---|---|
| Build ao travar o campeão | Build ao escolher o herói (console) ou pela busca: itens por fase com WR/WPA, núcleo, situacionais, habilidades | F2 |
| Importar runas e itens | **Copiar código da build** (com WR no nome das categorias) | F2 |
| Runas próprias (OTP) | **Minhas builds**: variações salvas por herói, editor na janela, diferença de WR de cada item para o padrão | F4 |
| Confronto | Counters e sinergia (`hero-counter-stats`, `lane-matchup-stats`) e itens contra um herói (`enemy_hero_ids`) | F3 |
| Sugestão de ban/pick | Só se houver como ler o draft **[spike]**; senão, "contra quem você costuma perder" pelo perfil | depois |
| Métrica WPA/WR | `item-wpa-stats` direto | F2 |
| Tier list | `hero-stats` por faixa de elo | F3 |
| Tela inicial (elo e evolução) | Rank via `/rank`, histórico próprio de mudanças e de partidas, heróis mais jogados | F3 |
| Pós-partida (você × próximo elo) | `metadata` + `player-performance-curve`: almas/min, dano, mortes contra a média do elo, com um texto explicável e sem nota opaca | F4 |
| Scout | Elo e heróis dos 11 outros jogadores, se o spike confirmar | F5 |
| Overlay | Checklist da build, habilidades e timers manuais | F5 |
| ARAM / Desordem | Street Brawl (`game_mode=street_brawl`): seletor de modo em Heróis, Confrontos e Builds | feito |
| Temas, estúdio e loja | Reaproveitar inteiro, com um tema novo de cara Deadlock (sem copiar a arte da Valve) | F1 |
| 28 idiomas | 29 do Deadlock. Os nomes de itens e heróis vêm de `/v1/assets?language=` | F1 |
| Atualizador, CI, release, assinatura | Reaproveitar inteiro | F1 |

---

## 6. Diferenciais contra o Statlocker e os outros

- O **Statlocker** tem análise profunda (PP, MVP, linha do tempo, Build Lab, buildlocker.gg) e um app nativo de upload, clipes e LFG, **sem overlay** e **sem aplicar build**: só copia para o clipboard. É da família Dotabuff e usa o deadlock-api.
- Os **apps de overlay** (Deadlock Labs, LensLock, Signal, MetaBot) rodam no Overwolf. Têm dados ao vivo pelo GEP, mas estatística rasa, e recebem reclamação de travamento.
- **Espaço livre para nós:**
  1. **Build com WR dentro do jogo.** O código colado já leva WR/WPA no nome das categorias e nas anotações dos itens. Ninguém faz isso.
  2. **Leve e nativo, sem Overwolf**, com overlay e análise no mesmo app.
  3. **Pós-partida explicável**: "o que foi bem e o que foi mal" contra o próximo elo, sem nota mágica. As reclamações sobre o PP e o MVP do Statlocker serem opacos apontam para isso.
  4. **Temas** (o estúdio e a loja já prontos).

---

## Estado (2026-12-03)
- **Feito e na `main`:** F1 (base), F2 (builds e código de build), F3 (tier list, confrontos e perfil), F4 (pós-partida e "Minhas builds"), F5 (estado do jogo pelo console e overlay beta), tema Noir e ícone, estúdio de temas (sem a loja).
- **Minhas builds** (`my_builds.rs`, `my-builds.json` ao lado do `settings.json`): variações por herói salvas a partir da sugerida ou de uma da comunidade, editadas na janela (nome; adicionar, tirar, reordenar e trocar itens de parte entre início, meio, fim e situacional), com o WR de cada item na fase e a diferença para o bloco da mesma fase da build sugerida por WR, e "Copiar build" com o mesmo código e passo a passo. Não grava o `cached_hero_builds.kv3` (nível 2).
- **Falta conferir no jogo:**
  - colar o código de build (da sugerida, da comunidade e das "Minhas builds");
  - jogar uma partida com `-condebug` para o estado do jogo, o overlay e a abertura automática.
  - os timers manuais do overlay (`timers.rs`): a tecla com o jogo em foco e os tempos de volta.
- **Falta fazer:** gravar em "Minhas builds" do jogo (nível 2), escolher a ordem de habilidades no editor das "Minhas builds", scout, loja de temas da comunidade (precisa de um repositório `deadlock-companion-themes`).
- **Street Brawl:** feito (seletor Normal / Street Brawl em Heróis, Confrontos e Builds, lembrado nas configurações). Fica de fora: overlay (sempre no modo normal), perfil e pós-partida, e detectar o modo da partida pelo console.

## 7. Fases

**F0. Spikes** (antes de codar recurso, em `--diag` pelo terminal como no LoL):
1. Gerar um código `KLUv` a partir de um JSON e colar no jogo. Ver categorias, anotações e limite.
2. Ler `console.log` com `-condebug` numa partida inteira e listar as linhas úteis (fase, herói, match id, jogadores).
3. Ver se a janela transparente do Tauri fica por cima nos modos sem bordas e tela cheia cooperativa.
4. Ler o account id pelo registro e bater no `/v1/players/{id}/match-history` e no `/rank`.
5. Ver se o `cached_hero_builds.kv3` pode ser lido e regravado de forma idêntica (só para avaliar o nível 2).

**F1. Base**: feita em 2026-12-03 (ainda sem commit).
- Saíram: LCU, lolalytics, OP.GG, Desordem, runas e todos os recursos do LoL, além do overlay, do estúdio de temas, da skill de temas e do site.
- Entraram: `steam.rs` (conta, jogo aberto, idioma e pasta pelo registro), `dapi.rs` (cache, ritmo, `Retry-After`) e as telas Início e Heróis.
- Pendências:
  - ~~Os temas oficiais ainda são os do LoL.~~ Resolvido: o tema padrão **Noir** está embutido no repo e o ícone é novo.
  - A loja de temas (temas da comunidade) ainda aponta para o `lobby-companion-themes` (`store.rs`). Continua escondida: o
    estúdio voltou sem ela. Falta um repositório `deadlock-companion-themes` (catálogo `index.json`, temas e fotos no GitHub
    Pages, com o Noir como tema oficial), trocar o `BASE`/`FORMAT`/`OFFICIAL` do `store.rs` e portar a `StoreGrid.svelte` e o
    `store.svelte.ts` do lobby (chaves `store.*`).
  - ~~O estúdio e o overlay voltam na F5.~~ O overlay voltou na F5 e o estúdio de temas em seguida (`src/lib/studio/`), sem a
    aba de IA (a skill de temas não voltou) e sem as janelinhas do overlay do LoL.
  - ~~O atualizador reaproveita a chave pública do lobby-companion.~~ Resolvido: chave própria do deadlock-companion (`plugins.updater.pubkey`), com a privada nos secrets `TAURI_SIGNING_PRIVATE_KEY` e `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
  - O SignPath precisa de um projeto novo.

Plano original da F1:
- Repositório novo a partir do lobby-companion.
- Remover LCU, lolalytics, OP.GG, Desordem e runas.
- Renomear o app.
- Criar o módulo `dapi/` (cliente com cache e limite de taxa), o `assets.rs` do Deadlock e a detecção de jogo e jogador.
- Manter temas, i18n, bandeja, atualizador e CI.

**F2. Builds** (o coração do app)
- Tela do herói: itens por fase (início, meio, fim por `bought_at_s`) com WR/WPA e amostra, núcleo, situacionais, ordem de habilidades e builds populares da comunidade.
- Botão **Copiar build** com o código e o passo a passo.
- Busca (Ctrl+K) como no LoL.

**F3. Meta e perfil**
- Tier list por elo, counters e sinergia.
- Tela inicial com rank, histórico e heróis.

**F4. Pós-partida e Minhas builds**
- Análise da partida contra o próximo elo.
- Builds próprias por herói.

**F5. Overlay**
- Checklist da build, habilidades e timers manuais.
- Scout, se o F0 permitir.

**Depois**
- Gravar em "Minhas builds" (nível 2).
- ~~Street Brawl.~~ Feito (ver "Estado").
- Draft (ban e pick), se houver leitura do draft.

---

## 8. Regras permanentes (para o CLAUDE.md do novo repo)

- **Nunca agir pelo jogador.** Não lê nem escreve na memória do jogo. Não loga na Steam do usuário. Não envia mensagem ao GC.
- **Escritas permitidas:**
  - o clipboard, só no clique;
  - os arquivos do próprio app;
  - no futuro, e só se ligado, `cached_hero_builds.kv3` com o jogo fechado e backup antes.
  - Ampliar essa lista exige pedido explícito.
- **Privacidade:**
  - O app manda ao deadlock-api só o herói, filtros e o account id do próprio usuário (e os ids da partida, no scout).
  - Nenhum nome de outros jogadores é salvo.
  - Respeitar o opt-out.
- O app não é afiliado à Valve nem ao deadlock-api, e isso fica escrito no README e no rodapé.
