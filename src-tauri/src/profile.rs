//! Perfil do jogador (PLAN F3): os seus heróis contra a média do herói no seu elo, a evolução do
//! elo (histórico local em `profile.json`, ao lado do `settings.json`), você contra o próximo elo e
//! onde você está na distribuição de elos.
//!
//! Privacidade: só o account id do próprio jogador vai ao deadlock-api; nada de outros jogadores
//! (nem colegas, nem inimigos). Conta protegida (opt-out, 403) vira `protected` e a janela explica.
//!
//! Estatística sem nota opaca: médias por minuto, a diferença para a referência e a margem de erro
//! (intervalo de 95% da sua média). Só diferença fora da margem é marcada como "clara".

use crate::app::Shared;
use crate::dapi::{Dapi, Error, Queue, Ttl, query};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;
use tauri::State;

/// Partidas recentes usadas em "você contra o próximo elo".
const RECENT: usize = 20;
/// Abaixo disto a comparação com o próximo elo não sai (a margem fica larga demais).
const MIN_MATCHES: usize = 5;
/// Partidas de um herói na referência para ela valer (senão a média do herói é ruído).
const MIN_REF_MATCHES: u64 = 30;
/// Partida mais curta que isto (abandono, revanche) fica de fora da comparação.
const MIN_DURATION_S: u64 = 600;
/// z de 95% (bicaudal).
const Z95: f64 = 1.96;
/// Pontos guardados por conta no `profile.json` (os mais recentes).
const MAX_POINTS: usize = 2000;
/// Período da distribuição de elos (o padrão do deadlock-api).
const DIST_DAYS: u32 = 30;

// ---------- Respostas do deadlock-api (só os campos usados) ----------

/// Linha de `/v1/players/hero-stats` (um herói do jogador).
#[derive(Debug, Clone, Deserialize)]
pub struct PlayerHeroStat {
    pub hero_id: u32,
    #[serde(default)]
    pub matches_played: u64,
    #[serde(default)]
    pub wins: u64,
    #[serde(default)]
    pub kills: u64,
    #[serde(default)]
    pub deaths: u64,
    #[serde(default)]
    pub assists: u64,
    #[serde(default)]
    pub networth_per_min: f64,
    #[serde(default)]
    pub last_hits_per_min: f64,
    #[serde(default)]
    pub last_played: u64,
}

/// Linha de `/v1/analytics/hero-stats` com os totais que a comparação usa.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct TierHeroStat {
    pub hero_id: u32,
    #[serde(default)]
    pub wins: u64,
    #[serde(default)]
    pub matches: u64,
    #[serde(default)]
    pub total_kills: u64,
    #[serde(default)]
    pub total_deaths: u64,
    #[serde(default)]
    pub total_assists: u64,
    #[serde(default)]
    pub total_net_worth: u64,
    #[serde(default)]
    pub total_last_hits: u64,
}

#[derive(Debug, Clone, Deserialize)]
struct GameStat {
    #[serde(default)]
    avg_duration_s: f64,
}

/// Linha de `/v1/players/rank/distribution`.
#[derive(Debug, Clone, Deserialize)]
pub struct RankCount {
    pub badge: u32,
    pub players: u64,
}

/// Linha do histórico de partidas, só o que o perfil usa.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct HistoryRow {
    pub match_id: u64,
    pub hero_id: u32,
    pub start_time: u64,
    #[serde(default)]
    pub match_duration_s: u64,
    #[serde(default)]
    pub game_mode: i64,
    #[serde(default)]
    pub match_mode: i64,
    #[serde(default)]
    pub player_kills: u64,
    #[serde(default)]
    pub player_deaths: u64,
    #[serde(default)]
    pub player_assists: u64,
    #[serde(default)]
    pub net_worth: u64,
    #[serde(default)]
    pub last_hits: u64,
    #[serde(default)]
    pub abandoned_time_s: Option<u64>,
    /// Elo mostrado depois da partida (só nas ranqueadas).
    #[serde(default)]
    pub ranked_display_badge: Option<u32>,
}

/// Faixa de `average_badge` de um tier (dezena = tier). O tier 0 (sem elo) fica de fora: a média 0
/// é "elo desconhecido" e mistura tudo.
fn tier_range(tier: u8) -> (u32, u32) {
    let t = u32::from(tier.clamp(1, 11));
    (t * 10, (t * 10 + 9).min(116))
}

/// Partidas de referência: um tier (média do lobby) do modo normal numa fila (`All`: ranqueadas e
/// casuais, o padrão do deadlock-api, a mesma URL de antes), ou o Street Brawl (sem elo: o
/// deadlock-api responde 400 a filtro de elo nesse modo).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefScope {
    Tier(u8, Queue),
    Brawl,
}

impl RefScope {
    /// A referência da fila `queue`: o `tier` dela, ou o Street Brawl (todos os elos).
    pub fn new(queue: Queue, tier: u8) -> RefScope {
        match queue {
            Queue::StreetBrawl => RefScope::Brawl,
            q => RefScope::Tier(tier, q),
        }
    }

    fn query(self, path: &str, days: u32) -> String {
        let since = day_floor_ago(days).to_string();
        match self {
            RefScope::Tier(tier, queue) => {
                let (min, max) = tier_range(tier);
                let (min, max) = (min.to_string(), max.to_string());
                let mut params = vec![
                    ("min_unix_timestamp", since.as_str()),
                    ("min_average_badge", min.as_str()),
                    ("max_average_badge", max.as_str()),
                ];
                // Street Brawl com filtro de elo é 400: lá a referência é `Brawl`.
                if queue != Queue::StreetBrawl {
                    params.extend_from_slice(queue.params());
                }
                query(path, &params)
            }
            RefScope::Brawl => query(
                path,
                &[
                    ("min_unix_timestamp", &since),
                    ("game_mode", "street_brawl"),
                ],
            ),
        }
    }
}

impl Dapi {
    /// Os heróis do jogador (histórico todo) na fila `queue`. `None` = conta protegida (opt-out) ou
    /// inexistente.
    pub async fn player_hero_stats(
        &self,
        account_id: u32,
        queue: Queue,
    ) -> Result<Option<Vec<PlayerHeroStat>>, Error> {
        let id = account_id.to_string();
        let mut params = vec![("account_ids", id.as_str())];
        params.extend_from_slice(queue.params());
        match self
            .get(&query("/v1/players/hero-stats", &params), Ttl::Player)
            .await
        {
            Ok(v) => Ok(Some(v)),
            Err(Error::NotFound) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Totais de cada herói na referência `scope`, nos últimos `days` dias.
    pub async fn ref_hero_stats(
        &self,
        scope: RefScope,
        days: u32,
    ) -> Result<Vec<TierHeroStat>, Error> {
        self.get(&scope.query("/v1/analytics/hero-stats", days), Ttl::Stats)
            .await
    }

    /// Duração média (min) das partidas da referência: a média por herói só tem totais por partida, e
    /// é com ela que eles viram "por minuto".
    pub async fn ref_minutes(&self, scope: RefScope, days: u32) -> Result<f64, Error> {
        let rows: Vec<GameStat> = self
            .get(&scope.query("/v1/analytics/game-stats", days), Ttl::Stats)
            .await?;
        rows.first()
            .map(|r| r.avg_duration_s / 60.0)
            .filter(|m| *m > 0.0)
            .ok_or_else(|| Error::Parse("game-stats vazio".into()))
    }

    /// Jogadores por elo (o da última ranqueada de cada um), últimos 30 dias.
    pub async fn rank_distribution(&self) -> Result<Vec<RankCount>, Error> {
        let since = day_floor_ago(DIST_DAYS).to_string();
        self.get(
            &query(
                "/v1/players/rank/distribution",
                &[("min_unix_timestamp", &since)],
            ),
            Ttl::Stats,
        )
        .await
    }
}

/// Início do dia (UTC) de `days` dias atrás: a mesma URL o dia todo, então o cache acerta.
fn day_floor_ago(days: u32) -> u64 {
    let day = 86_400;
    (now() / day).saturating_sub(u64::from(days)) * day
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

// ---------- Histórico local do elo (`profile.json`) ----------

/// Um ponto da evolução: o elo (`badge`, tier × 10 + divisão) a partir de `time`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Point {
    pub time: u64,
    pub badge: u32,
    /// Partida de onde o elo saiu (evita contar a mesma duas vezes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub match_id: Option<u64>,
}

/// `profile.json`: só mudanças de elo, por conta (o PC pode ter mais de uma conta da Steam).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProfileFile {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub accounts: BTreeMap<String, Vec<Point>>,
}

impl ProfileFile {
    pub const VERSION: u32 = 1;

    /// Arquivo ausente ou estragado = vazio (o histórico de partidas preenche de novo).
    pub fn load(path: &Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        crate::util::write_atomic(path, &serde_json::to_vec_pretty(self).unwrap_or_default())
    }

    /// Junta pontos novos aos da conta; devolve `true` se algo mudou.
    pub fn record(&mut self, account_id: u32, new: &[Point]) -> bool {
        self.version = Self::VERSION;
        let key = account_id.to_string();
        let before = self.accounts.get(&key).cloned().unwrap_or_default();
        let after = merge(&before, new);
        let changed = after != before;
        if changed {
            self.accounts.insert(key, after);
        }
        changed
    }
}

/// Junta, ordena pelo tempo e guarda só onde o elo muda (o primeiro ponto de cada trecho igual).
/// Uma partida (`match_id`) entra uma vez só; elo 0 (sem elo) não entra.
pub fn merge(old: &[Point], new: &[Point]) -> Vec<Point> {
    let mut seen: HashSet<u64> = old.iter().filter_map(|p| p.match_id).collect();
    let mut all: Vec<Point> = old.to_vec();
    for p in new {
        if p.badge == 0 || p.match_id.is_some_and(|m| !seen.insert(m)) {
            continue;
        }
        all.push(*p);
    }
    all.retain(|p| p.badge > 0);
    all.sort_by_key(|p| (p.time, p.match_id));
    let mut out: Vec<Point> = Vec::with_capacity(all.len());
    for p in all {
        if out.last().is_none_or(|l| l.badge != p.badge) {
            out.push(p);
        }
    }
    if out.len() > MAX_POINTS {
        out.drain(..out.len() - MAX_POINTS);
    }
    out
}

/// Pontos que o histórico de partidas e o elo atual dão (elo depois de cada ranqueada).
fn points_from(history: &[HistoryRow], rank: Option<&Value>) -> Vec<Point> {
    let mut pts: Vec<Point> = history
        .iter()
        .filter_map(|m| {
            let badge = m.ranked_display_badge.filter(|b| *b > 0)?;
            Some(Point {
                time: m.start_time + m.match_duration_s,
                badge,
                match_id: Some(m.match_id),
            })
        })
        .collect();
    if let Some(r) = rank {
        let badge = r["badge"].as_u64().and_then(|b| u32::try_from(b).ok());
        let last = &r["last_match"];
        if let (Some(badge @ 1..), Some(time)) = (badge, last["start_time"].as_u64()) {
            pts.push(Point {
                time,
                badge,
                match_id: last["match_id"].as_u64(),
            });
        }
    }
    pts
}

/// Uma gravação do `profile.json` por vez (duas telas abertas não se atropelam).
static FILE_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

// ---------- Contas ----------

/// Média de referência por minuto de um herói num elo.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rates {
    pub kills: f64,
    pub deaths: f64,
    pub assists: f64,
    pub souls: f64,
    pub last_hits: f64,
}

/// Totais por partida do herói divididos pela duração média das partidas do elo. `None` com
/// partidas de menos (a média do herói ainda é ruído).
pub fn ref_rates(row: &TierHeroStat, minutes: f64) -> Option<Rates> {
    if row.matches < MIN_REF_MATCHES || minutes <= 0.0 {
        return None;
    }
    let per_min = |total: u64| total as f64 / row.matches as f64 / minutes;
    Some(Rates {
        kills: per_min(row.total_kills),
        deaths: per_min(row.total_deaths),
        assists: per_min(row.total_assists),
        souls: per_min(row.total_net_worth),
        last_hits: per_min(row.total_last_hits),
    })
}

/// (k + a) / mortes, com 1 morte no mínimo.
pub fn kda(kills: u64, deaths: u64, assists: u64) -> f64 {
    (kills + assists) as f64 / deaths.max(1) as f64
}

/// Resultado de uma métrica: a sua média, a da referência (com a mesma mistura de heróis e as
/// mesmas durações das suas partidas), a diferença e a margem de 95%.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gap {
    pub you: f64,
    pub reference: f64,
    pub delta: f64,
    pub margin: f64,
    pub n: usize,
    /// A diferença passa da margem (e há partidas suficientes).
    pub clear: bool,
}

/// Compara por minuto. Cada amostra é (total na partida, minutos, taxa de referência do herói).
///
/// Você = Σx / Σm; referência = Σ(r·m) / Σm, ou seja, o esperado de alguém do outro elo com os
/// mesmos heróis e partidas do mesmo tamanho. A margem é o erro padrão do estimador de razão
/// (`√(n/(n−1)·Σ(eᵢ − Δ·mᵢ)²) / Σm`, com eᵢ = xᵢ − rᵢ·mᵢ) vezes 1,96. A referência vem de milhares
/// de partidas: a incerteza dela é desprezível perto da sua.
pub fn compare(samples: &[(f64, f64, f64)]) -> Option<Gap> {
    let n = samples.len();
    let total_m: f64 = samples.iter().map(|s| s.1).sum();
    if n == 0 || total_m <= 0.0 {
        return None;
    }
    let you = samples.iter().map(|s| s.0).sum::<f64>() / total_m;
    let reference = samples.iter().map(|s| s.2 * s.1).sum::<f64>() / total_m;
    let delta = you - reference;
    let margin = if n > 1 {
        let ss: f64 = samples
            .iter()
            .map(|&(x, m, r)| (x - r * m - delta * m).powi(2))
            .sum();
        Z95 * (n as f64 / (n as f64 - 1.0) * ss).sqrt() / total_m
    } else {
        f64::INFINITY
    };
    let clear = n >= MIN_MATCHES && delta.abs() > margin;
    Some(Gap {
        you,
        reference,
        delta,
        margin,
        n,
        clear,
    })
}

/// Percentil do elo na distribuição.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Percentile {
    /// % de jogadores com elo abaixo do seu.
    pub below: f64,
    /// % de jogadores com o seu elo ou acima ("top X%").
    pub top: f64,
    pub players: u64,
    /// Jogadores por tier (0–11), para o gráfico.
    pub tiers: Vec<u64>,
}

pub fn percentile(dist: &[RankCount], badge: u32) -> Option<Percentile> {
    let players: u64 = dist.iter().map(|r| r.players).sum();
    if players == 0 || badge == 0 {
        return None;
    }
    let below: u64 = dist
        .iter()
        .filter(|r| r.badge < badge)
        .map(|r| r.players)
        .sum();
    let mut tiers = vec![0u64; 12];
    for r in dist {
        tiers[(r.badge / 10).min(11) as usize] += r.players;
    }
    Some(Percentile {
        below: 100.0 * below as f64 / players as f64,
        top: 100.0 * (players - below) as f64 / players as f64,
        players,
        tiers,
    })
}

// ---------- O que a janela recebe ----------

/// Elo, evolução e contexto.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub account_id: u32,
    /// Conta protegida (opt-out no deadlock-api.com/data-privacy): nada mais é mostrado.
    pub protected: bool,
    /// Elo atual (`/rank`), senão o da última ranqueada guardada; `None` sem elo.
    pub badge: Option<u32>,
    pub history: Vec<Point>,
    pub percentile: Option<Percentile>,
}

/// Um herói do jogador e a média do herói no elo dele.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeroRow {
    pub hero_id: u32,
    pub matches: u64,
    pub win_rate: f64,
    pub kda: f64,
    pub souls_per_min: f64,
    pub last_hits_per_min: f64,
    pub last_played: u64,
    pub reference: Option<HeroRef>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeroRef {
    pub matches: u64,
    pub win_rate: f64,
    pub kda: f64,
    pub souls_per_min: f64,
    pub last_hits_per_min: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeroesView {
    pub protected: bool,
    /// Tier da referência (o seu, ou o das configurações se você não tem elo). No Street Brawl a
    /// referência é de todos os elos.
    pub tier: u8,
    pub days: u32,
    /// Fila dos seus números (e, no Street Brawl, da referência).
    pub queue: Queue,
    pub rows: Vec<HeroRow>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Metric {
    pub key: &'static str,
    /// Mortes: menos é melhor.
    pub lower_is_better: bool,
    #[serde(flatten)]
    pub gap: Gap,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VsNext {
    /// Tier da referência (o seguinte ao seu; no topo, o próprio). 0 no Street Brawl.
    pub tier: u8,
    pub same_tier: bool,
    pub days: u32,
    /// Fila das suas partidas e da referência (`Settings::queue`). No Street Brawl não há elo: nada
    /// é comparado e a janela explica.
    pub queue: Queue,
    /// Partidas que entraram (da fila, inteiras, com referência do herói).
    pub matches: usize,
    pub min_matches: usize,
    pub metrics: Vec<Metric>,
}

pub fn hero_rows(mine: &[PlayerHeroStat], tier: &[TierHeroStat], minutes: f64) -> Vec<HeroRow> {
    let by_hero: HashMap<u32, &TierHeroStat> = tier.iter().map(|r| (r.hero_id, r)).collect();
    let mut rows: Vec<HeroRow> = mine
        .iter()
        .filter(|h| h.matches_played > 0)
        .map(|h| {
            let reference = by_hero.get(&h.hero_id).and_then(|r| {
                let rates = ref_rates(r, minutes)?;
                Some(HeroRef {
                    matches: r.matches,
                    win_rate: 100.0 * r.wins as f64 / r.matches as f64,
                    kda: kda(r.total_kills, r.total_deaths, r.total_assists),
                    souls_per_min: rates.souls,
                    last_hits_per_min: rates.last_hits,
                })
            });
            HeroRow {
                hero_id: h.hero_id,
                matches: h.matches_played,
                win_rate: 100.0 * h.wins as f64 / h.matches_played as f64,
                kda: kda(h.kills, h.deaths, h.assists),
                souls_per_min: h.networth_per_min,
                last_hits_per_min: h.last_hits_per_min,
                last_played: h.last_played,
                reference,
            }
        })
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.matches));
    rows
}

/// A partida entra na comparação com o próximo elo na fila `queue`: ranqueada ou casual do modo
/// normal (a base das médias do deadlock-api), só a da fila se ela não for "todas". Lobby privado e
/// Street Brawl (sem elo) nunca entram.
fn in_vs_queue(queue: Queue, m: &HistoryRow) -> bool {
    match Queue::of(m.game_mode, m.match_mode) {
        Some(q @ (Queue::Ranked | Queue::Casual)) => queue == Queue::All || queue == q,
        _ => false,
    }
}

/// As últimas partidas inteiras da fila `queue`, comparadas métrica a métrica com a referência.
pub fn vs_metrics(
    history: &[HistoryRow],
    refs: &HashMap<u32, Rates>,
    queue: Queue,
) -> (usize, Vec<Metric>) {
    let used: Vec<(&HistoryRow, &Rates)> = history
        .iter()
        .filter(|m| {
            in_vs_queue(queue, m)
                && m.match_duration_s >= MIN_DURATION_S
                && m.abandoned_time_s.unwrap_or(0) == 0
        })
        .filter_map(|m| refs.get(&m.hero_id).map(|r| (m, r)))
        .take(RECENT)
        .collect();
    type Pick = fn(&HistoryRow, &Rates) -> (u64, f64);
    let defs: [(&'static str, bool, Pick); 5] = [
        ("kills", false, |m, r| (m.player_kills, r.kills)),
        ("deaths", true, |m, r| (m.player_deaths, r.deaths)),
        ("assists", false, |m, r| (m.player_assists, r.assists)),
        ("souls", false, |m, r| (m.net_worth, r.souls)),
        ("lastHits", false, |m, r| (m.last_hits, r.last_hits)),
    ];
    let metrics = defs
        .iter()
        .filter_map(|&(key, lower_is_better, pick)| {
            let samples: Vec<(f64, f64, f64)> = used
                .iter()
                .map(|(m, r)| {
                    let (x, rate) = pick(m, r);
                    (x as f64, m.match_duration_s as f64 / 60.0, rate)
                })
                .collect();
            compare(&samples).map(|gap| Metric {
                key,
                lower_is_better,
                gap,
            })
        })
        .collect();
    (used.len(), metrics)
}

/// O elo atual: o do `/rank`, senão o último ponto guardado.
fn current_badge(rank: Option<&Value>, history: &[Point]) -> Option<u32> {
    rank.and_then(|r| r["badge"].as_u64())
        .and_then(|b| u32::try_from(b).ok())
        .filter(|b| *b > 0)
        .or_else(|| history.last().map(|p| p.badge))
}

fn parse_history(rows: Vec<Value>) -> Vec<HistoryRow> {
    rows.into_iter()
        .filter_map(|v| serde_json::from_value(v).ok())
        .collect()
}

async fn account(shared: &Shared) -> Option<u32> {
    shared.status.lock().await.steam.account_id
}

/// Lê o elo e o histórico, guarda as mudanças de elo e devolve a evolução.
async fn load_overview(shared: &Shared, account_id: u32) -> Result<Overview, Error> {
    let rank = shared.dapi.player_rank(account_id).await?;
    let Some(rank) = rank else {
        // 403: conta protegida. Nada mais vai ao deadlock-api.
        return Ok(Overview {
            account_id,
            protected: true,
            badge: None,
            history: Vec::new(),
            percentile: None,
        });
    };
    let matches = parse_history(shared.dapi.match_history(account_id).await?);
    let new = points_from(&matches, Some(&rank));
    let path = shared.settings_path.with_file_name("profile.json");
    let history = {
        let _guard = FILE_LOCK.lock().await;
        let mut file = ProfileFile::load(&path);
        if file.record(account_id, &new) {
            let _ = file.save(&path);
        }
        file.accounts
            .get(&account_id.to_string())
            .cloned()
            .unwrap_or_default()
    };
    let badge = current_badge(Some(&rank), &history);
    let percentile = match badge {
        Some(b) => shared
            .dapi
            .rank_distribution()
            .await
            .ok()
            .and_then(|d| percentile(&d, b)),
        None => None,
    };
    Ok(Overview {
        account_id,
        protected: false,
        badge,
        history,
        percentile,
    })
}

/// Tier do jogador: o do elo atual, senão o último guardado no `profile.json`.
async fn my_tier(shared: &Shared, account_id: u32) -> Result<Option<u8>, Error> {
    let rank = shared.dapi.player_rank(account_id).await?;
    let path = shared.settings_path.with_file_name("profile.json");
    let saved = {
        let _guard = FILE_LOCK.lock().await;
        ProfileFile::load(&path)
            .accounts
            .remove(&account_id.to_string())
            .unwrap_or_default()
    };
    Ok(current_badge(rank.as_ref(), &saved).map(|b| u8::try_from(b / 10).unwrap_or(11).min(11)))
}

#[tauri::command]
pub async fn get_profile(shared: State<'_, Arc<Shared>>) -> Result<Option<Overview>, String> {
    let Some(id) = account(&shared).await else {
        return Ok(None);
    };
    load_overview(&shared, id)
        .await
        .map(Some)
        .map_err(|e| e.to_string())
}

/// Os seus heróis na fila das configurações (`Settings::queue`).
#[tauri::command]
pub async fn get_profile_heroes(
    shared: State<'_, Arc<Shared>>,
) -> Result<Option<HeroesView>, String> {
    let Some(id) = account(&shared).await else {
        return Ok(None);
    };
    let (fallback_tier, days, queue) = {
        let s = shared.settings.lock().await;
        (s.rank_tier, s.days, s.queue)
    };
    let err = |e: Error| e.to_string();
    let Some(mine) = shared
        .dapi
        .player_hero_stats(id, queue)
        .await
        .map_err(err)?
    else {
        return Ok(Some(HeroesView {
            protected: true,
            tier: fallback_tier,
            days,
            queue,
            rows: Vec::new(),
        }));
    };
    let tier = my_tier(&shared, id)
        .await
        .map_err(err)?
        .unwrap_or(fallback_tier)
        .max(1);
    // A referência de "Seus heróis" é o seu tier todo (ranqueadas e casuais); no Street Brawl, o modo.
    let scope = match queue {
        Queue::StreetBrawl => RefScope::Brawl,
        _ => RefScope::Tier(tier, Queue::All),
    };
    // Sem a referência (rede, API fora), os seus números ainda aparecem.
    let reference = match shared.dapi.ref_hero_stats(scope, days).await {
        Ok(rows) => match shared.dapi.ref_minutes(scope, days).await {
            Ok(minutes) => Some((rows, minutes)),
            Err(_) => None,
        },
        Err(_) => None,
    };
    let rows = match &reference {
        Some((rows, minutes)) => hero_rows(&mine, rows, *minutes),
        None => hero_rows(&mine, &[], 0.0),
    };
    Ok(Some(HeroesView {
        protected: false,
        tier,
        days,
        queue,
        rows,
    }))
}

/// Você contra o próximo elo na fila das configurações (`Settings::queue`): as suas partidas e a
/// referência (o tier seguinte) da mesma fila. No Street Brawl não há elo: nada vai ao deadlock-api.
#[tauri::command]
pub async fn get_profile_vs_next(shared: State<'_, Arc<Shared>>) -> Result<Option<VsNext>, String> {
    let Some(id) = account(&shared).await else {
        return Ok(None);
    };
    let (days, queue) = {
        let s = shared.settings.lock().await;
        (s.days, s.queue)
    };
    if queue == Queue::StreetBrawl {
        return Ok(Some(VsNext {
            tier: 0,
            same_tier: false,
            days,
            queue,
            matches: 0,
            min_matches: MIN_MATCHES,
            metrics: Vec::new(),
        }));
    }
    let err = |e: Error| e.to_string();
    let Some(tier) = my_tier(&shared, id).await.map_err(err)? else {
        return Ok(None);
    };
    let next = (tier + 1).min(11);
    let scope = RefScope::new(queue, next);
    let rows = shared.dapi.ref_hero_stats(scope, days).await.map_err(err)?;
    let minutes = shared.dapi.ref_minutes(scope, days).await.map_err(err)?;
    let refs: HashMap<u32, Rates> = rows
        .iter()
        .filter_map(|r| ref_rates(r, minutes).map(|x| (r.hero_id, x)))
        .collect();
    let history = parse_history(shared.dapi.match_history(id).await.map_err(err)?);
    let (matches, metrics) = vs_metrics(&history, &refs, queue);
    Ok(Some(VsNext {
        tier: next,
        same_tier: next == tier,
        days,
        queue,
        matches,
        min_matches: MIN_MATCHES,
        metrics: if matches >= MIN_MATCHES {
            metrics
        } else {
            Vec::new()
        },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(time: u64, badge: u32, m: u64) -> Point {
        Point {
            time,
            badge,
            match_id: Some(m),
        }
    }

    #[test]
    fn merge_keeps_only_changes_in_time_order() {
        let old = vec![p(100, 74, 1), p(500, 75, 5)];
        // Fora de ordem, repetido (match 5) e um 74 no meio do trecho 74.
        let new = vec![p(300, 74, 3), p(500, 75, 5), p(700, 74, 7), p(50, 0, 9)];
        let out = merge(&old, &new);
        assert_eq!(out, vec![p(100, 74, 1), p(500, 75, 5), p(700, 74, 7)]);
        // Juntar de novo não muda nada.
        assert_eq!(merge(&out, &new), out);
    }

    #[test]
    fn merge_drops_oldest_beyond_limit() {
        let new: Vec<Point> = (0..(MAX_POINTS as u64 + 10))
            .map(|i| p(i, 70 + (i % 2) as u32 + 1, i))
            .collect();
        let out = merge(&[], &new);
        assert_eq!(out.len(), MAX_POINTS);
        assert_eq!(out[0].time, 10);
    }

    #[test]
    fn profile_file_format() {
        let mut f = ProfileFile::default();
        assert!(f.record(12345, &[p(10, 74, 1)]));
        assert!(!f.record(12345, &[p(10, 74, 1)]));
        let json = serde_json::to_value(&f).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"version": 1, "accounts": {"12345": [{"time": 10, "badge": 74, "matchId": 1}]}})
        );
        // Ponto sem partida (sem `matchId`) e arquivo de versão futura com campos a mais.
        let back: ProfileFile = serde_json::from_str(
            r#"{"version": 2, "extra": true, "accounts": {"1": [{"time": 5, "badge": 31}]}}"#,
        )
        .unwrap();
        assert_eq!(back.accounts["1"][0].match_id, None);
        // Arquivo estragado vira vazio.
        let dir = std::env::temp_dir().join(format!("dc-profile-test-{}", std::process::id()));
        let path = dir.join("profile.json");
        crate::util::write_atomic(&path, b"{nope").unwrap();
        assert_eq!(ProfileFile::load(&path), ProfileFile::default());
        f.save(&path).unwrap();
        assert_eq!(ProfileFile::load(&path), f);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn points_from_history_and_rank() {
        let rows = vec![
            HistoryRow {
                match_id: 2,
                start_time: 1000,
                match_duration_s: 1800,
                ranked_display_badge: Some(105),
                ..Default::default()
            },
            HistoryRow {
                match_id: 1,
                start_time: 100,
                ranked_display_badge: None,
                ..Default::default()
            },
        ];
        let rank =
            serde_json::json!({"badge": 104, "last_match": {"match_id": 3, "start_time": 4000}});
        let pts = points_from(&rows, Some(&rank));
        assert_eq!(pts, vec![p(2800, 105, 2), p(4000, 104, 3)]);
        let unranked = serde_json::json!({"badge": 0, "last_match": null});
        assert_eq!(points_from(&[], Some(&unranked)), vec![]);
    }

    #[test]
    fn reference_rates_per_minute() {
        let row = TierHeroStat {
            hero_id: 1,
            wins: 50,
            matches: 100,
            total_kills: 600,
            total_deaths: 500,
            total_assists: 1200,
            total_net_worth: 4_000_000,
            total_last_hits: 15_000,
        };
        let r = ref_rates(&row, 32.0).unwrap();
        assert!((r.kills - 6.0 / 32.0).abs() < 1e-12);
        assert!((r.souls - 40_000.0 / 32.0).abs() < 1e-9);
        assert!((r.last_hits - 150.0 / 32.0).abs() < 1e-12);
        let few = TierHeroStat {
            matches: MIN_REF_MATCHES - 1,
            ..row
        };
        assert!(ref_rates(&few, 32.0).is_none());
        assert_eq!(kda(6, 0, 4), 10.0);
    }

    #[test]
    fn compare_same_as_reference_is_not_clear() {
        // Exatamente na taxa da referência em todas as partidas: diferença 0, margem 0.
        let s: Vec<_> = (0..10)
            .map(|i| (30.0 + i as f64, 30.0 + i as f64, 1.0))
            .collect();
        let g = compare(&s).unwrap();
        assert!(g.delta.abs() < 1e-12 && g.margin < 1e-12 && !g.clear);
    }

    #[test]
    fn compare_math() {
        // Três partidas de 30, 20 e 10 min; referência 1/min nas duas primeiras e 2/min na outra.
        let s = [(36.0, 30.0, 1.0), (18.0, 20.0, 1.0), (24.0, 10.0, 2.0)];
        let g = compare(&s).unwrap();
        // Você = 78/60 = 1,3; referência = (30 + 20 + 20)/60 = 7/6.
        assert!((g.you - 1.3).abs() < 1e-12);
        assert!((g.reference - 7.0 / 6.0).abs() < 1e-12);
        assert!((g.delta - (1.3 - 7.0 / 6.0)).abs() < 1e-12);
        // eᵢ = 6, −2, 4; Δ·mᵢ = 4, 8/3, 4/3 → resíduos 2, −14/3, 8/3.
        let ss: f64 = 4.0 + (14.0f64 / 3.0).powi(2) + (8.0f64 / 3.0).powi(2);
        let want = 1.96 * (1.5 * ss).sqrt() / 60.0;
        assert!((g.margin - want).abs() < 1e-12);
        // Poucas partidas: nunca é "clara".
        assert!(!g.clear);
        assert_eq!(g.n, 3);
        assert!(compare(&[]).is_none());
        assert!(compare(&[(5.0, 30.0, 0.1)]).unwrap().margin.is_infinite());
    }

    #[test]
    fn compare_flags_a_consistent_gap() {
        // Sempre ~50% acima da referência, com pouca variação: diferença clara.
        let s: Vec<_> = (0..12)
            .map(|i| {
                let m = 30.0 + (i % 3) as f64;
                (m * 1.5 + if i % 2 == 0 { 0.5 } else { -0.5 }, m, 1.0)
            })
            .collect();
        let g = compare(&s).unwrap();
        assert!(g.delta > 0.45 && g.clear, "{g:?}");
    }

    #[test]
    fn percentile_of_badge() {
        let d = [
            RankCount {
                badge: 11,
                players: 10,
            },
            RankCount {
                badge: 74,
                players: 30,
            },
            RankCount {
                badge: 75,
                players: 40,
            },
            RankCount {
                badge: 116,
                players: 20,
            },
        ];
        let p = percentile(&d, 75).unwrap();
        assert_eq!((p.below, p.top, p.players), (40.0, 60.0, 100));
        assert_eq!(p.tiers[1], 10);
        assert_eq!(p.tiers[7], 70);
        assert_eq!(p.tiers[11], 20);
        assert!(percentile(&d, 0).is_none());
        assert!(percentile(&[], 75).is_none());
    }

    #[test]
    fn vs_metrics_filters_matches() {
        let refs: HashMap<u32, Rates> = [(
            1,
            Rates {
                kills: 0.2,
                deaths: 0.2,
                assists: 0.4,
                souls: 1200.0,
                last_hits: 5.0,
            },
        )]
        .into();
        let good = HistoryRow {
            hero_id: 1,
            game_mode: 1,
            match_mode: 4,
            match_duration_s: 1800,
            player_kills: 6,
            player_deaths: 6,
            player_assists: 12,
            net_worth: 36_000,
            last_hits: 150,
            ..Default::default()
        };
        let rows = vec![
            good.clone(),
            HistoryRow {
                hero_id: 2, // sem referência
                ..good.clone()
            },
            HistoryRow {
                match_duration_s: 300, // curta demais
                ..good.clone()
            },
            HistoryRow {
                game_mode: 4, // outro modo de jogo
                ..good.clone()
            },
            HistoryRow {
                abandoned_time_s: Some(900),
                ..good.clone()
            },
            good.clone(),
        ];
        let (n, metrics) = vs_metrics(&rows, &refs, Queue::All);
        assert_eq!(n, 2);
        assert_eq!(metrics.len(), 5);
        let deaths = metrics.iter().find(|m| m.key == "deaths").unwrap();
        assert!(deaths.lower_is_better);
        assert!(deaths.gap.delta.abs() < 1e-12);
        let souls = metrics.iter().find(|m| m.key == "souls").unwrap();
        assert!((souls.gap.you - 1200.0).abs() < 1e-9);
    }

    #[test]
    fn vs_metrics_follows_the_queue() {
        let refs: HashMap<u32, Rates> = [(
            1,
            Rates {
                kills: 0.2,
                deaths: 0.2,
                assists: 0.4,
                souls: 1200.0,
                last_hits: 5.0,
            },
        )]
        .into();
        let row = |match_id, game_mode, match_mode| HistoryRow {
            match_id,
            hero_id: 1,
            game_mode,
            match_mode,
            match_duration_s: 1800,
            player_kills: match_id,
            ..Default::default()
        };
        // 3 ranqueadas, 2 casuais, 1 lobby privado e 1 Street Brawl.
        let rows = vec![
            row(1, 1, 4),
            row(2, 1, 1),
            row(3, 1, 4),
            row(4, 1, 2),
            row(5, 4, 1),
            row(6, 1, 1),
            row(7, 1, 4),
        ];
        let kills = |queue| {
            let (n, metrics) = vs_metrics(&rows, &refs, queue);
            let k = metrics.iter().find(|m| m.key == "kills").map(|m| m.gap.you);
            (n, k.map(|you| (you * 30.0 * n as f64).round() as u64))
        };
        // Todas: ranqueadas e casuais (1+2+3+6+7 abates), sem o lobby privado nem o Street Brawl.
        assert_eq!(kills(Queue::All), (5, Some(19)));
        assert_eq!(kills(Queue::Ranked), (3, Some(1 + 3 + 7)));
        assert_eq!(kills(Queue::Casual), (2, Some(2 + 6)));
        // Street Brawl não tem elo: nada entra.
        assert_eq!(kills(Queue::StreetBrawl), (0, None));
    }

    #[test]
    fn reference_scope_follows_the_queue() {
        let since = day_floor_ago(14);
        let badge = format!("min_unix_timestamp={since}&min_average_badge=80&max_average_badge=89");
        let path = "/v1/analytics/hero-stats";
        // "Todas" é a URL de antes (o cache continua valendo).
        assert_eq!(
            RefScope::new(Queue::All, 8).query(path, 14),
            format!("{path}?{badge}")
        );
        assert_eq!(
            RefScope::new(Queue::Ranked, 8).query(path, 14),
            format!("{path}?{badge}&match_mode=ranked")
        );
        assert_eq!(
            RefScope::new(Queue::Casual, 8).query(path, 14),
            format!("{path}?{badge}&match_mode=unranked")
        );
        // Street Brawl: sem filtro de elo (400 no deadlock-api).
        assert_eq!(RefScope::new(Queue::StreetBrawl, 8), RefScope::Brawl);
        assert_eq!(
            RefScope::Tier(8, Queue::StreetBrawl).query(path, 14),
            format!("{path}?{badge}")
        );
    }

    #[test]
    fn hero_rows_with_reference() {
        let mine = vec![PlayerHeroStat {
            hero_id: 7,
            matches_played: 10,
            wins: 6,
            kills: 50,
            deaths: 40,
            assists: 70,
            networth_per_min: 1100.0,
            last_hits_per_min: 4.5,
            last_played: 123,
        }];
        let tier = vec![TierHeroStat {
            hero_id: 7,
            wins: 500,
            matches: 1000,
            total_kills: 6000,
            total_deaths: 6000,
            total_assists: 12000,
            total_net_worth: 40_000_000,
            total_last_hits: 160_000,
        }];
        let rows = hero_rows(&mine, &tier, 32.0);
        assert_eq!(rows.len(), 1);
        assert!((rows[0].win_rate - 60.0).abs() < 1e-12);
        assert!((rows[0].kda - 3.0).abs() < 1e-12);
        let r = rows[0].reference.as_ref().unwrap();
        assert!((r.win_rate - 50.0).abs() < 1e-12);
        assert!((r.kda - 3.0).abs() < 1e-12);
        assert!((r.souls_per_min - 1250.0).abs() < 1e-9);
        assert!(hero_rows(&mine, &[], 0.0)[0].reference.is_none());
    }
}
