//! Pós-partida (PLAN F4): a análise de uma partida e a abertura automática quando ela termina.
//!
//! - `/v1/matches/{id}/metadata` tem ~1 MB. A partida não muda depois de acabar, então guardamos só
//!   o que a janela usa (`MatchData`, poucos KB) em `<cache>/match/<id>-<conta>.json`, sem validade;
//!   os arquivos mais antigos saem quando passam de `KEEP`.
//! - **Privacidade:** dos outros jogadores ficam só o herói e os números. O account id de cada um é
//!   usado na leitura só para achar o próprio jogador (`me`) e não é guardado nem mandado à janela.
//! - Comparação ("Resumo"): você contra a média do seu herói no próximo elo (média do lobby), em
//!   partidas de duração parecida (`/v1/analytics/hero-stats` com faixa de duração). Só marca o que
//!   passa da variação normal (`Metric::margin`): sem nota, sem IA.
//! - Abertura automática (`watcher`): com o Deadlock aberto, olha o histórico do jogador a cada
//!   `CHECK_EVERY` (e mais algumas vezes depois de fechar o jogo); partida nova = janela aberta nela.

use crate::app::Shared;
use crate::dapi::{self, Dapi, Error, Ttl};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use tauri::{AppHandle, Emitter, Manager, State};

/// Versão do formato guardado: mudou, o cache antigo é ignorado e a partida é buscada de novo.
const VERSION: u32 = 1;
/// Partidas guardadas no máximo (as mais antigas saem).
const KEEP: usize = 200;
/// Intervalo entre duas olhadas no histórico com o jogo aberto.
const CHECK_EVERY: Duration = Duration::from_secs(3 * 60);
/// Olhadas depois de fechar o jogo (o deadlock-api demora a ter a partida).
const AFTER_CLOSE: u32 = 5;
/// Intervalo da leitura do estado (o `app::worker` já lê a Steam; aqui só lemos o `Status`).
const TICK: Duration = Duration::from_secs(10);
/// Fim da fase de rotas e começo do fim de jogo (s), para agrupar as mortes e o resumo.
pub const LANE_END_S: u32 = 10 * 60;
/// Abaixo disto (partidas do herói na faixa), a comparação não marca nada.
const MIN_SAMPLE: u64 = 50;

/// Evento para a janela abrir uma partida (payload: match id).
pub const EVENT_OPEN: &str = "match-open";

/// Partida esperando a janela (a janela pode estar nascendo e perder o evento).
static PENDING: std::sync::Mutex<Option<u64>> = std::sync::Mutex::new(None);

// ---------------------------------------------------------------------------------------------
// Dados da partida (só o que a janela usa)
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MatchData {
    /// Versão do formato (`VERSION`).
    pub v: u32,
    pub match_id: u64,
    pub start_time: u64,
    pub duration_s: u32,
    /// Time vencedor (0 ou 1).
    pub winning_team: u8,
    /// Elo médio de cada time (0 = sem dado).
    pub average_badge: [u32; 2],
    /// Índice do jogador em `players` (`None`: a conta não está nesta partida).
    pub me: Option<usize>,
    /// Os 12, por time e depois por posição.
    pub players: Vec<MatchPlayer>,
}

/// Um jogador: herói e números. Nada que identifique a pessoa.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MatchPlayer {
    pub slot: u32,
    pub team: u8,
    pub hero_id: u32,
    /// Rota designada (`assigned_lane`; o mesmo número nos dois times é a mesma rota).
    pub lane: u32,
    pub kills: u32,
    pub deaths: u32,
    pub assists: u32,
    pub net_worth: u32,
    pub last_hits: u32,
    pub denies: u32,
    pub level: u32,
    pub damage: u64,
    pub healing: u64,
    pub damage_taken: u64,
    /// 1 = MVP, 2 e 3 = os seguintes.
    pub mvp_rank: Option<u32>,
    /// Almas ao longo da partida: `[segundo, almas]` (instantâneos a cada 3–5 min, com o 0 no começo).
    pub souls: Vec<[u32; 2]>,
    /// Compras (só do próprio jogador).
    #[serde(default)]
    pub items: Vec<ItemBuy>,
    /// Mortes (só do próprio jogador).
    #[serde(default)]
    pub death_list: Vec<Death>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ItemBuy {
    pub t: u32,
    pub id: u32,
    /// Segundo em que vendeu (`None` = ficou até o fim).
    pub sold: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Death {
    pub t: u32,
    /// Herói de quem matou (`None`: tropa, guardião, queda…).
    pub killer_hero: Option<u32>,
    /// Tempo até renascer (s).
    pub respawn_s: u32,
}

fn n(v: &Value) -> u64 {
    v.as_u64()
        .or_else(|| v.as_f64().filter(|f| *f > 0.0).map(|f| f as u64))
        .unwrap_or(0)
}

fn n32(v: &Value) -> u32 {
    u32::try_from(n(v)).unwrap_or(u32::MAX)
}

impl MatchData {
    /// Lê a resposta do `/v1/matches/{id}/metadata`. `account` é o próprio jogador.
    pub fn parse(raw: &Value, account: Option<u32>) -> Option<MatchData> {
        let mi = &raw["match_info"];
        let raw_players = mi["players"].as_array()?;
        let hero_of_slot = |slot: u32| {
            raw_players
                .iter()
                .find(|p| n32(&p["player_slot"]) == slot && slot != 0)
                .map(|p| n32(&p["hero_id"]))
        };
        let mut players: Vec<(bool, MatchPlayer)> = raw_players
            .iter()
            .map(|p| {
                let is_me = account.is_some_and(|a| n(&p["account_id"]) == u64::from(a));
                let stats = p["stats"].as_array().map(Vec::as_slice).unwrap_or_default();
                let last = stats.last().unwrap_or(&Value::Null);
                let mut souls = vec![[0, 0]];
                souls.extend(
                    stats
                        .iter()
                        .map(|s| [n32(&s["time_stamp_s"]), n32(&s["net_worth"])])
                        .filter(|[t, _]| *t > 0),
                );
                let items = if is_me {
                    p["items"]
                        .as_array()
                        .map(Vec::as_slice)
                        .unwrap_or_default()
                        .iter()
                        .map(|i| ItemBuy {
                            t: n32(&i["game_time_s"]),
                            id: n32(&i["item_id"]),
                            sold: Some(n32(&i["sold_time_s"])).filter(|s| *s > 0),
                        })
                        .filter(|i| i.id != 0)
                        .collect()
                } else {
                    Vec::new()
                };
                let death_list = if is_me {
                    p["death_details"]
                        .as_array()
                        .map(Vec::as_slice)
                        .unwrap_or_default()
                        .iter()
                        .map(|d| Death {
                            t: n32(&d["game_time_s"]),
                            killer_hero: hero_of_slot(n32(&d["killer_player_slot"])),
                            respawn_s: n32(&d["death_duration_s"]),
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                let mvp = n32(&p["mvp_rank"]);
                let player = MatchPlayer {
                    slot: n32(&p["player_slot"]),
                    team: u8::try_from(n(&p["team"])).unwrap_or(0),
                    hero_id: n32(&p["hero_id"]),
                    lane: n32(&p["assigned_lane"]),
                    kills: n32(&p["kills"]),
                    deaths: n32(&p["deaths"]),
                    assists: n32(&p["assists"]),
                    net_worth: n32(&p["net_worth"]),
                    last_hits: n32(&p["last_hits"]),
                    denies: n32(&p["denies"]),
                    level: n32(&p["level"]),
                    damage: n(&last["player_damage"]),
                    healing: n(&last["player_healing"]),
                    damage_taken: n(&last["player_damage_taken"]),
                    mvp_rank: (mvp > 0).then_some(mvp),
                    souls,
                    items,
                    death_list,
                };
                (is_me, player)
            })
            .collect();
        players.sort_by_key(|(_, p)| (p.team, p.slot));
        let me = players.iter().position(|(is_me, _)| *is_me);
        Some(MatchData {
            v: VERSION,
            match_id: n(&mi["match_id"]),
            start_time: n(&mi["start_time"]),
            duration_s: n32(&mi["duration_s"]),
            winning_team: u8::try_from(n(&mi["winning_team"])).unwrap_or(0),
            average_badge: [
                n32(&mi["average_badge_team0"]),
                n32(&mi["average_badge_team1"]),
            ],
            me,
            players: players.into_iter().map(|(_, p)| p).collect(),
        })
    }

    pub fn me(&self) -> Option<&MatchPlayer> {
        self.players.get(self.me?)
    }

    /// Elo médio da partida (média dos times que têm o dado; 0 = nenhum).
    pub fn lobby_badge(&self) -> u32 {
        let known: Vec<u32> = self
            .average_badge
            .iter()
            .copied()
            .filter(|b| *b > 0)
            .collect();
        if known.is_empty() {
            0
        } else {
            known.iter().sum::<u32>() / u32::try_from(known.len()).unwrap_or(1)
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Comparação com a média do herói
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Better,
    Worse,
    Even,
}

/// Um número seu contra a média.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Metric {
    /// `souls`, `lastHits`, `damage` (por minuto), `deaths`, `ka` (abates + assistências).
    pub id: &'static str,
    pub mine: f64,
    pub avg: f64,
    /// Variação normal: diferença menor que isto não conta.
    pub margin: f64,
    pub lower_better: bool,
    pub verdict: Verdict,
}

/// Resultado do "Resumo".
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Compare {
    /// Tier comparado (0–11; `None` = todos os elos).
    pub tier: Option<u8>,
    /// Tier sugerido: o próximo do seu elo (ou do elo médio da partida).
    pub suggested: Option<u8>,
    pub hero_id: u32,
    /// Faixa de duração das partidas comparadas (min).
    pub min_minutes: u32,
    pub max_minutes: u32,
    pub days: u32,
    /// Partidas do herói na amostra.
    pub matches: u64,
    pub small_sample: bool,
    pub metrics: Vec<Metric>,
}

/// O próximo tier do jogador; sem elo, o próximo do elo médio da partida; sem os dois, nenhum.
pub fn suggested_tier(rank_badge: u32, lobby_badge: u32) -> Option<u8> {
    let base = if rank_badge > 0 {
        rank_badge
    } else {
        lobby_badge
    };
    (base > 0).then(|| u8::try_from((base / 10 + 1).min(11)).unwrap_or(11))
}

/// Faixa de `average_badge` de um tier (todas as divisões).
pub fn tier_badges(tier: u8) -> (u8, u8) {
    let t = tier.min(11);
    (t * 10, if t == 11 { 116 } else { t * 10 + 9 })
}

/// Faixa de duração (s) das partidas comparadas: 10 min em volta da sua, arredondada a 5 min para a
/// mesma URL servir várias partidas (cache nosso e o deles).
pub fn duration_window(duration_s: u32) -> (u32, u32) {
    let step = 300;
    let center = ((duration_s + step / 2) / step * step).max(2 * step);
    (center - step, center + step)
}

/// Totais do herói na faixa (uma linha de `hero-stats`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HeroTotals {
    pub matches: u64,
    pub kills: u64,
    pub deaths: u64,
    pub assists: u64,
    pub net_worth: u64,
    pub last_hits: u64,
    pub damage: u64,
}

impl HeroTotals {
    fn from_row(v: &Value) -> HeroTotals {
        HeroTotals {
            matches: n(&v["matches"]),
            kills: n(&v["total_kills"]),
            deaths: n(&v["total_deaths"]),
            assists: n(&v["total_assists"]),
            net_worth: n(&v["total_net_worth"]),
            last_hits: n(&v["total_last_hits"]),
            damage: n(&v["total_player_damage"]),
        }
    }
}

fn judge(mine: f64, avg: f64, margin: f64, lower_better: bool) -> Verdict {
    let diff = mine - avg;
    if diff.abs() <= margin {
        Verdict::Even
    } else if (diff > 0.0) != lower_better {
        Verdict::Better
    } else {
        Verdict::Worse
    }
}

/// As métricas do "Resumo". `ref_minutes` é a duração média aproximada da amostra (o centro da
/// faixa). Variação normal: almas ±12%, last hits ±15%, dano ±20% (por minuto); mortes e abates
/// + assistências ±√média (contagens), com um mínimo de 1 e 1,5.
pub fn metrics(me: &MatchPlayer, duration_s: u32, ref_minutes: f64, t: &HeroTotals) -> Vec<Metric> {
    let minutes = f64::from(duration_s.max(60)) / 60.0;
    let per_match = |x: u64| x as f64 / t.matches.max(1) as f64;
    // Contagens da amostra levadas para a duração da sua partida.
    let scale = minutes / ref_minutes.max(1.0);
    let rate = |id: &'static str, mine: f64, total: u64, rel: f64| {
        let avg = per_match(total) / ref_minutes.max(1.0);
        (id, mine / minutes, avg, avg * rel, false)
    };
    let count = |id: &'static str, mine: u32, total: u64, min: f64, lower_better: bool| {
        let avg = per_match(total) * scale;
        (id, f64::from(mine), avg, avg.sqrt().max(min), lower_better)
    };
    let small = t.matches < MIN_SAMPLE;
    [
        rate("souls", f64::from(me.net_worth), t.net_worth, 0.12),
        rate("lastHits", f64::from(me.last_hits), t.last_hits, 0.15),
        rate("damage", me.damage as f64, t.damage, 0.20),
        count("deaths", me.deaths, t.deaths, 1.0, true),
        count("ka", me.kills + me.assists, t.kills + t.assists, 1.5, false),
    ]
    .into_iter()
    .map(|(id, mine, avg, margin, lower_better)| Metric {
        id,
        mine,
        avg,
        margin,
        lower_better,
        verdict: if small {
            Verdict::Even
        } else {
            judge(mine, avg, margin, lower_better)
        },
    })
    .collect()
}

// ---------------------------------------------------------------------------------------------
// Contra a sua última vitória com o herói
// ---------------------------------------------------------------------------------------------

/// Um número seu numa partida (os mesmos ids de [`Metric`]).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Value1 {
    pub id: &'static str,
    pub value: f64,
}

/// A sua última vitória com o herói da partida: quando, quanto durou e os seus números nela.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LastWin {
    pub match_id: u64,
    pub start_time: u64,
    pub duration_s: u32,
    pub kills: u32,
    pub deaths: u32,
    pub assists: u32,
    pub values: Vec<Value1>,
}

/// Partida mais curta que isto (abandono, revanche) não serve de referência.
const MIN_WIN_S: u64 = 600;

/// A vitória mais recente com `hero` antes de `before` (início da partida), no mesmo modo de jogo e
/// em fila de verdade (sem ranque ou ranqueada; nada de lobby privado nem bots), pelo histórico.
pub fn last_win(history: &[Value], current: u64, hero: u32, before: u64) -> Option<u64> {
    let game_mode = history
        .iter()
        .find(|r| n(&r["match_id"]) == current)
        .map_or(1, |r| n(&r["game_mode"]));
    history
        .iter()
        .filter(|r| {
            let id = n(&r["match_id"]);
            id != current
                && n32(&r["hero_id"]) == hero
                && n(&r["start_time"]) < before
                && n(&r["game_mode"]) == game_mode
                && matches!(n(&r["match_mode"]), 1 | 4)
                && n(&r["match_duration_s"]) >= MIN_WIN_S
                && r["match_result"].is_u64()
                && r["match_result"] == r["player_team"]
        })
        .max_by_key(|r| n(&r["start_time"]))
        .map(|r| n(&r["match_id"]))
}

/// Os seus números de uma partida, como o "Resumo" os mede.
pub fn values(me: &MatchPlayer, duration_s: u32) -> Vec<Value1> {
    metrics(me, duration_s, 1.0, &HeroTotals::default())
        .into_iter()
        .map(|m| Value1 {
            id: m.id,
            value: m.mine,
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Itens (assets)
// ---------------------------------------------------------------------------------------------

/// Item da loja, só o que a janela usa.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemAsset {
    pub id: u32,
    pub name: String,
    pub icon: Option<String>,
    /// `weapon`, `vitality` ou `spirit`.
    pub slot: String,
    pub tier: u32,
    pub cost: u32,
}

impl ItemAsset {
    fn from_asset(v: &Value) -> Option<ItemAsset> {
        if v["type"].as_str() != Some("upgrade") {
            return None;
        }
        let img = |k: &str| v[k].as_str().map(String::from);
        Some(ItemAsset {
            id: u32::try_from(v["id"].as_u64()?).ok()?,
            name: v["name"].as_str()?.to_string(),
            icon: img("shop_image_webp")
                .or_else(|| img("shop_image"))
                .or_else(|| img("image_webp"))
                .or_else(|| img("image")),
            slot: v["item_slot_type"].as_str().unwrap_or_default().to_string(),
            tier: n32(&v["item_tier"]),
            cost: n32(&v["cost"]),
        })
    }
}

// ---------------------------------------------------------------------------------------------
// Chamadas ao deadlock-api
// ---------------------------------------------------------------------------------------------

impl Dapi {
    /// Metadados crus da partida, sem passar pelo cache por URL (guardamos a cópia reduzida).
    async fn match_metadata(&self, match_id: u64) -> Result<Option<Value>, Error> {
        match self
            .fetch(&format!("/v1/matches/{match_id}/metadata"))
            .await
        {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(|e| Error::Parse(e.to_string())),
            Err(Error::NotFound) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Totais de cada herói na faixa de elo e de duração, nos últimos `days` dias.
    async fn hero_stats_window(
        &self,
        badges: Option<(u8, u8)>,
        (min_s, max_s): (u32, u32),
        days: u32,
    ) -> Result<Vec<Value>, Error> {
        let since = day_floor_ago(days).to_string();
        let (min_s, max_s) = (min_s.to_string(), max_s.to_string());
        let mut params = vec![
            ("min_unix_timestamp", since.as_str()),
            ("min_duration_s", min_s.as_str()),
            ("max_duration_s", max_s.as_str()),
        ];
        let b = badges.map(|(a, b)| (a.to_string(), b.to_string()));
        if let Some((a, b)) = &b {
            params.push(("min_average_badge", a));
            params.push(("max_average_badge", b));
        }
        self.get(
            &dapi::query("/v1/analytics/hero-stats", &params),
            Ttl::Stats,
        )
        .await
    }

    /// O id da partida mais nova do histórico, agora (sem cache: é para achar a partida que acabou).
    /// A resposta fica no cache por URL: o Início já abre com a partida nova.
    async fn latest_match(&self, account_id: u32) -> Result<Option<u64>, Error> {
        let path = format!("/v1/players/{account_id}/match-history");
        let bytes = match self.fetch(&path).await {
            Ok(b) => b,
            Err(Error::NotFound) => return Ok(None),
            Err(e) => return Err(e),
        };
        let rows: Vec<Value> =
            serde_json::from_slice(&bytes).map_err(|e| Error::Parse(e.to_string()))?;
        self.store(&path, &bytes);
        Ok(rows
            .iter()
            .map(|r| n(&r["match_id"]))
            .filter(|id| *id > 0)
            .max())
    }
}

/// Início do dia (UTC) de `days` dias atrás (a mesma URL o dia todo).
fn day_floor_ago(days: u32) -> u64 {
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let day = 86_400;
    (now / day).saturating_sub(u64::from(days)) * day
}

// ---------------------------------------------------------------------------------------------
// Cache das partidas
// ---------------------------------------------------------------------------------------------

fn match_dir(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_cache_dir().ok().map(|d| d.join("match"))
}

fn read_cached(file: &Path) -> Option<MatchData> {
    let data: MatchData = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
    (data.v == VERSION).then_some(data)
}

/// Deixa só as `keep` partidas mais novas (pela data do arquivo).
fn prune(dir: &Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(SystemTime, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if files.len() <= keep {
        return;
    }
    files.sort_by_key(|a| std::cmp::Reverse(a.0));
    for (_, path) in files.into_iter().skip(keep) {
        let _ = std::fs::remove_file(path);
    }
}

async fn load(
    app: &AppHandle,
    shared: &Shared,
    match_id: u64,
) -> Result<Option<MatchData>, String> {
    let account = shared.status.lock().await.steam.account_id;
    let file = match_dir(app).map(|d| d.join(format!("{match_id}-{}.json", account.unwrap_or(0))));
    if let Some(data) = file.as_deref().and_then(read_cached) {
        return Ok(Some(data));
    }
    let Some(raw) = shared
        .dapi
        .match_metadata(match_id)
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(None);
    };
    let data = MatchData::parse(&raw, account).ok_or_else(|| "resposta inválida".to_string())?;
    if let Some(file) = file {
        if let Ok(bytes) = serde_json::to_vec(&data) {
            let _ = crate::util::write_atomic(&file, &bytes);
        }
        if let Some(dir) = file.parent() {
            prune(dir, KEEP);
        }
    }
    Ok(Some(data))
}

// ---------------------------------------------------------------------------------------------
// Comandos
// ---------------------------------------------------------------------------------------------

/// A partida (`None`: o deadlock-api ainda não tem).
#[tauri::command]
pub async fn get_match(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    match_id: u64,
) -> Result<Option<MatchData>, String> {
    load(&app, &shared, match_id).await
}

/// Você contra a média do herói. `tier`: `None` = o sugerido, `-1` = todos os elos, 0–11 = o tier.
#[tauri::command]
pub async fn get_match_compare(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    match_id: u64,
    tier: Option<i32>,
) -> Result<Option<Compare>, String> {
    let Some(data) = load(&app, &shared, match_id).await? else {
        return Ok(None);
    };
    let Some(me) = data.me() else {
        return Ok(None);
    };
    let account = shared.status.lock().await.steam.account_id;
    let rank_badge = match account {
        Some(a) => shared
            .dapi
            .player_rank(a)
            .await
            .ok()
            .flatten()
            .map_or(0, |r| n32(&r["badge"])),
        None => 0,
    };
    let suggested = suggested_tier(rank_badge, data.lobby_badge());
    let chosen = match tier {
        None => suggested,
        Some(t) => u8::try_from(t).ok().map(|t| t.min(11)),
    };
    let days = shared.settings.lock().await.days;
    let window = duration_window(data.duration_s);
    let rows = shared
        .dapi
        .hero_stats_window(chosen.map(tier_badges), window, days)
        .await
        .map_err(|e| e.to_string())?;
    let totals = rows
        .iter()
        .find(|r| n32(&r["hero_id"]) == me.hero_id)
        .map(HeroTotals::from_row)
        .unwrap_or_default();
    let ref_minutes = f64::from(window.0 + window.1) / 120.0;
    Ok(Some(Compare {
        tier: chosen,
        suggested,
        hero_id: me.hero_id,
        min_minutes: window.0 / 60,
        max_minutes: window.1 / 60,
        days,
        matches: totals.matches,
        small_sample: totals.matches < MIN_SAMPLE,
        metrics: metrics(me, data.duration_s, ref_minutes, &totals),
    }))
}

/// A sua última vitória com o herói desta partida (`None`: nenhuma no histórico do deadlock-api).
#[tauri::command]
pub async fn get_match_last_win(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    match_id: u64,
) -> Result<Option<LastWin>, String> {
    let Some(data) = load(&app, &shared, match_id).await? else {
        return Ok(None);
    };
    let Some(me) = data.me() else {
        return Ok(None);
    };
    let Some(account) = shared.status.lock().await.steam.account_id else {
        return Ok(None);
    };
    let history = shared
        .dapi
        .match_history(account)
        .await
        .map_err(|e| e.to_string())?;
    let Some(win_id) = last_win(&history, match_id, me.hero_id, data.start_time) else {
        return Ok(None);
    };
    let Some(win) = load(&app, &shared, win_id).await? else {
        return Ok(None);
    };
    let Some(w) = win.me() else {
        return Ok(None);
    };
    Ok(Some(LastWin {
        match_id: win.match_id,
        start_time: win.start_time,
        duration_s: win.duration_s,
        kills: w.kills,
        deaths: w.deaths,
        assists: w.assists,
        values: values(w, win.duration_s),
    }))
}

/// Itens da loja no idioma em uso (para a linha do tempo das compras).
#[tauri::command]
pub async fn get_match_items(shared: State<'_, Arc<Shared>>) -> Result<Vec<ItemAsset>, String> {
    let lang = shared.assets_language();
    let raw: Vec<Value> = shared
        .dapi
        .get(
            &dapi::query("/v1/assets/items", &[("language", lang)]),
            Ttl::Assets,
        )
        .await
        .map_err(|e| e.to_string())?;
    Ok(raw.iter().filter_map(ItemAsset::from_asset).collect())
}

/// A partida que a abertura automática deixou para a janela (e esquece).
#[tauri::command]
pub fn take_pending_match() -> Option<u64> {
    PENDING.lock().unwrap_or_else(|e| e.into_inner()).take()
}

// ---------------------------------------------------------------------------------------------
// Abertura automática
// ---------------------------------------------------------------------------------------------

/// Quando olhar o histórico e o que é partida nova (sem relógio nem rede: testável).
#[derive(Debug, Default)]
struct Watch {
    running: bool,
    account: Option<u32>,
    /// Partida mais nova já vista (a base).
    last: Option<u64>,
    next: Option<Instant>,
    /// Olhadas que faltam depois de fechar o jogo.
    left: u32,
}

impl Watch {
    /// O estado de agora; devolve se é hora de olhar o histórico.
    fn tick(&mut self, running: bool, account: Option<u32>, now: Instant) -> bool {
        if account != self.account {
            self.account = account;
            self.last = None;
        }
        if running && !self.running {
            // Abriu o jogo: olha já, para ter a base.
            self.next = Some(now);
        }
        if !running && self.running {
            // Fechou: olha já e mais algumas vezes.
            self.left = AFTER_CLOSE;
            self.next = Some(now);
        }
        self.running = running;
        if account.is_none() || !(running || self.left > 0) {
            return false;
        }
        match self.next {
            Some(t) if now >= t => {
                self.next = Some(now + CHECK_EVERY);
                if !running {
                    self.left -= 1;
                }
                true
            }
            _ => false,
        }
    }

    /// A partida mais nova do histórico agora; devolve o id se for nova (depois da base).
    fn seen(&mut self, latest: u64) -> Option<u64> {
        match self.last {
            None => {
                self.last = Some(latest);
                None
            }
            Some(prev) if latest > prev => {
                self.last = Some(latest);
                Some(latest)
            }
            _ => None,
        }
    }
}

/// Laço da abertura automática (configuração "postGame").
pub async fn watcher(app: AppHandle) {
    let shared = app.state::<Arc<Shared>>().inner().clone();
    let mut watch = Watch::default();
    // Partida nova achada enquanto não dava para abrir a janela (jogador numa partida, ou jogo aberto
    // sem o console para saber): abre quando puder.
    let mut deferred = false;
    loop {
        tokio::time::sleep(TICK).await;
        let (running, account) = {
            let st = shared.status.lock().await;
            (st.steam.game_running, st.steam.account_id)
        };
        if deferred && may_show(running, &crate::gamelog::current()) {
            deferred = false;
            crate::show_main(&app);
        }
        if !watch.tick(running, account, Instant::now()) {
            continue;
        }
        let Some(account) = account else { continue };
        let Ok(Some(latest)) = shared.dapi.latest_match(account).await else {
            continue;
        };
        let Some(id) = watch.seen(latest) else {
            continue;
        };
        if !shared.settings.lock().await.post_game {
            continue;
        }
        *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = Some(id);
        let _ = app.emit(EVENT_OPEN, id);
        if may_show(running, &crate::gamelog::current()) {
            crate::show_main(&app);
        } else {
            deferred = true;
        }
    }
}

/// A janela só aparece sozinha quando não atrapalha o jogo: com ele fechado, ou aberto fora de uma
/// partida e com o console (`-condebug`) dizendo isso. Sem o console não dá para saber se o jogador
/// já está na partida seguinte, então espera o jogo fechar (a partida fica guardada para a janela).
fn may_show(running: bool, game: &crate::gamelog::GameState) -> bool {
    !running || (game.log == crate::gamelog::LogStatus::Active && !game.in_match)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_pops_over_a_match() {
        use crate::gamelog::{GameState, LogStatus};
        let menu = GameState {
            log: LogStatus::Active,
            in_match: false,
            ..Default::default()
        };
        let playing = GameState {
            log: LogStatus::Active,
            in_match: true,
            ..Default::default()
        };
        let blind = GameState {
            log: LogStatus::Missing,
            ..Default::default()
        };
        assert!(may_show(false, &blind));
        assert!(may_show(true, &menu));
        assert!(!may_show(true, &playing));
        assert!(!may_show(true, &blind));
    }

    fn fixture() -> MatchData {
        let raw: Value =
            serde_json::from_str(include_str!("../fixtures/match_metadata.json")).expect("fixture");
        MatchData::parse(&raw, Some(4242)).expect("parse")
    }

    #[test]
    fn parses_the_metadata() {
        let m = fixture();
        assert_eq!(m.match_id, 125_453_456);
        assert_eq!(m.duration_s, 1717);
        assert_eq!(m.winning_team, 0);
        // `null` vira 0; o elo médio é o do time que tem o dado.
        assert_eq!(m.average_badge, [73, 0]);
        assert_eq!(m.lobby_badge(), 73);
        assert_eq!(m.players.len(), 12);
        assert!(
            m.players
                .windows(2)
                .all(|w| (w[0].team, w[0].slot) <= (w[1].team, w[1].slot))
        );
        let me = m.me().expect("me");
        assert_eq!((me.hero_id, me.team, me.slot), (14, 1, 9));
        assert_eq!((me.kills, me.deaths, me.assists), (0, 9, 3));
        assert_eq!(me.net_worth, 20871);
        assert_eq!(me.damage, 5136);
        assert_eq!(me.souls.first(), Some(&[0, 0]));
        assert_eq!(me.souls.last().map(|s| s[0]), Some(1717));
        // Compras e mortes só do próprio jogador, com o herói de quem matou.
        assert_eq!(me.death_list.len(), 9);
        assert_eq!(me.death_list[0].t, 306);
        assert_eq!(me.death_list[0].killer_hero, Some(80));
        assert!(
            me.items
                .iter()
                .any(|i| i.id == 2_010_028_405 && i.sold == Some(1436))
        );
        assert!(
            m.players
                .iter()
                .filter(|p| p.slot != 9)
                .all(|p| p.items.is_empty() && p.death_list.is_empty())
        );
        assert_eq!(m.players.iter().filter_map(|p| p.mvp_rank).count(), 3);
    }

    #[test]
    fn keeps_nothing_that_identifies_other_players() {
        let json = serde_json::to_string(&fixture()).unwrap();
        assert!(!json.contains("account"));
    }

    #[test]
    fn unknown_account_has_no_me() {
        let raw: Value =
            serde_json::from_str(include_str!("../fixtures/match_metadata.json")).unwrap();
        assert!(MatchData::parse(&raw, Some(1)).unwrap().me.is_none());
        assert!(MatchData::parse(&raw, None).unwrap().me.is_none());
        assert!(MatchData::parse(&Value::Null, None).is_none());
    }

    #[test]
    fn suggests_the_next_tier() {
        assert_eq!(suggested_tier(74, 0), Some(8));
        assert_eq!(suggested_tier(0, 52), Some(6));
        assert_eq!(suggested_tier(114, 30), Some(11));
        assert_eq!(suggested_tier(0, 0), None);
        assert_eq!(tier_badges(7), (70, 79));
        assert_eq!(tier_badges(11), (110, 116));
    }

    #[test]
    fn duration_window_is_rounded() {
        assert_eq!(duration_window(1717), (1500, 2100));
        assert_eq!(duration_window(1650), (1500, 2100));
        assert_eq!(duration_window(1649), (1200, 1800));
        assert_eq!(duration_window(200), (300, 900));
    }

    fn me_with(net_worth: u32, deaths: u32) -> MatchPlayer {
        let mut p = fixture().me().unwrap().clone();
        p.net_worth = net_worth;
        p.deaths = deaths;
        p.last_hits = 120;
        p.damage = 30_000;
        p.kills = 5;
        p.assists = 10;
        p
    }

    fn totals(matches: u64) -> HeroTotals {
        // Por partida de 30 min: 30 000 almas, 120 LH, 30 000 de dano, 6 mortes, 5 + 10.
        HeroTotals {
            matches,
            kills: 5 * matches,
            deaths: 6 * matches,
            assists: 10 * matches,
            net_worth: 30_000 * matches,
            last_hits: 120 * matches,
            damage: 30_000 * matches,
        }
    }

    #[test]
    fn compares_per_minute_and_marks_only_beyond_the_margin() {
        let by = |ms: &[Metric], id: &str| ms.iter().find(|m| m.id == id).cloned().unwrap();
        // Igual à média: nada marcado.
        let ms = metrics(&me_with(30_000, 6), 1800, 30.0, &totals(1000));
        assert!(ms.iter().all(|m| m.verdict == Verdict::Even), "{ms:?}");
        let souls = by(&ms, "souls");
        assert!((souls.mine - 1000.0).abs() < 1e-9 && (souls.avg - 1000.0).abs() < 1e-9);
        assert!((souls.margin - 120.0).abs() < 1e-9);
        // 20% mais almas: melhor; 10%: dentro da variação.
        let ms = metrics(&me_with(36_000, 6), 1800, 30.0, &totals(1000));
        assert_eq!(by(&ms, "souls").verdict, Verdict::Better);
        let ms = metrics(&me_with(33_000, 6), 1800, 30.0, &totals(1000));
        assert_eq!(by(&ms, "souls").verdict, Verdict::Even);
        // Mortes: menos é melhor; margem √6 ≈ 2,45.
        let ms = metrics(&me_with(30_000, 9), 1800, 30.0, &totals(1000));
        assert_eq!(by(&ms, "deaths").verdict, Verdict::Worse);
        let ms = metrics(&me_with(30_000, 3), 1800, 30.0, &totals(1000));
        assert_eq!(by(&ms, "deaths").verdict, Verdict::Better);
        let ms = metrics(&me_with(30_000, 8), 1800, 30.0, &totals(1000));
        assert_eq!(by(&ms, "deaths").verdict, Verdict::Even);
        // Partida mais curta: as contagens da média encolhem junto.
        let ms = metrics(&me_with(15_000, 3), 900, 30.0, &totals(1000));
        assert!((by(&ms, "deaths").avg - 3.0).abs() < 1e-9);
        assert!((by(&ms, "souls").mine - 1000.0).abs() < 1e-9);
        // Amostra pequena: nada marcado.
        let ms = metrics(&me_with(60_000, 20), 1800, 30.0, &totals(10));
        assert!(ms.iter().all(|m| m.verdict == Verdict::Even));
        // Sem amostra nenhuma: não divide por zero.
        let ms = metrics(&me_with(30_000, 6), 1800, 30.0, &HeroTotals::default());
        assert!(ms.iter().all(|m| m.avg.is_finite()));
    }

    #[test]
    fn last_win_is_the_latest_real_win_with_the_hero() {
        let row = |id: u64, hero: u32, start: u64, won: bool, mode: u64, dur: u64| {
            serde_json::json!({"match_id": id, "hero_id": hero, "start_time": start, "game_mode": 1,
                "match_mode": mode, "match_duration_s": dur, "player_team": 0,
                "match_result": if won { 0 } else { 1 }})
        };
        let h = vec![
            row(10, 7, 1000, false, 1, 1800), // a partida aberta
            row(9, 7, 900, false, 4, 1800),   // derrota
            row(8, 7, 800, true, 2, 1800),    // lobby privado
            row(7, 7, 700, true, 4, 300),     // curta demais
            row(6, 3, 650, true, 1, 1800),    // outro herói
            row(5, 7, 600, true, 1, 1800),
            row(4, 7, 500, true, 4, 1800),
            row(11, 7, 1100, true, 1, 1800), // depois da partida aberta
        ];
        assert_eq!(last_win(&h, 10, 7, 1000), Some(5));
        assert_eq!(last_win(&h, 10, 9, 1000), None);
    }

    #[test]
    fn watch_checks_while_playing_and_after_closing() {
        let t0 = Instant::now();
        let mut w = Watch::default();
        // Jogo fechado: não olha.
        assert!(!w.tick(false, Some(1), t0));
        // Abriu: olha já (a base) e não abre nada.
        assert!(w.tick(true, Some(1), t0));
        assert_eq!(w.seen(100), None);
        assert!(!w.tick(true, Some(1), t0 + Duration::from_secs(60)));
        assert!(w.tick(true, Some(1), t0 + CHECK_EVERY));
        assert_eq!(w.seen(100), None);
        // Partida nova no histórico: abre uma vez.
        assert!(w.tick(true, Some(1), t0 + 2 * CHECK_EVERY));
        assert_eq!(w.seen(105), Some(105));
        assert_eq!(w.seen(105), None);
        // Fechou: olha já e mais `AFTER_CLOSE - 1` vezes, depois para.
        let mut t = t0 + 3 * CHECK_EVERY;
        let mut checks = 0;
        for _ in 0..40 {
            if w.tick(false, Some(1), t) {
                checks += 1;
            }
            t += Duration::from_secs(30);
        }
        assert_eq!(checks, AFTER_CLOSE);
        // Trocou de conta: a base começa de novo.
        assert!(w.tick(true, Some(2), t));
        assert_eq!(w.seen(50), None);
        // Sem conta: nunca olha.
        let mut w = Watch::default();
        assert!(!w.tick(true, None, t0));
    }

    #[test]
    fn item_assets_keep_only_shop_items() {
        let up = serde_json::json!({"type": "upgrade", "id": 7, "name": "Cartucho", "item_slot_type": "weapon",
            "item_tier": 1, "cost": 800, "shop_image_webp": "a.webp", "image_webp": "b.webp"});
        let a = ItemAsset::from_asset(&up).unwrap();
        assert_eq!(
            (a.id, a.tier, a.cost, a.icon.as_deref()),
            (7, 1, 800, Some("a.webp"))
        );
        let ability = serde_json::json!({"type": "ability", "id": 8, "name": "Barril"});
        assert!(ItemAsset::from_asset(&ability).is_none());
    }
}
