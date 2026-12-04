//! Meta (F3): tier list com nota por herói, tendência do win rate e confrontos (counters e sinergia).
//!
//! Tudo vem de consultas que cobrem **todos** os heróis de uma vez (uma URL por filtro, cache de 3 h
//! em `dapi.rs`); a fatia de um herói é tirada aqui, sem uma requisição por herói.
//! O filtro de elo é o das configurações, pela **média do lobby** (`average_badge`), e o modo também
//! (normal ou Street Brawl, que não tem elo no deadlock-api: `dapi::Scope`).

use crate::app::Shared;
use crate::dapi::{Dapi, Error, GameMode, HeroStat, Scope, Ttl, stats_query};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::SystemTime;
use tauri::State;

// ---- Consultas ao deadlock-api ----

/// Linha de `/v1/analytics/hero-stats?bucket=start_time_day` (só o que a tendência usa).
#[derive(Debug, Clone, Deserialize)]
pub struct DailyStat {
    pub hero_id: u32,
    /// Início do dia (unix, UTC).
    pub bucket: u64,
    pub wins: u64,
    pub matches: u64,
}

/// Linha de `/v1/analytics/hero-counter-stats`: `hero_id` contra `enemy_hero_id`. Vem nos dois
/// sentidos (A×B e B×A, com `wins` somando `matches_played`).
#[derive(Debug, Clone, Deserialize)]
pub struct CounterRow {
    pub hero_id: u32,
    pub enemy_hero_id: u32,
    pub wins: u64,
    pub matches_played: u64,
}

/// Linha de `/v1/analytics/hero-synergy-stats`: `hero_id1` e `hero_id2` no mesmo time. Vem num
/// sentido só (`hero_id1 < hero_id2`).
#[derive(Debug, Clone, Deserialize)]
pub struct SynergyRow {
    pub hero_id1: u32,
    pub hero_id2: u32,
    pub wins: u64,
    pub matches_played: u64,
}

impl Dapi {
    /// `hero-stats` por dia (para a tendência). ~30 KB por dia do período: com 30 dias, < 1 MB.
    pub async fn hero_stats_daily(&self, scope: Scope, days: u32) -> Result<Vec<DailyStat>, Error> {
        self.get(
            &stats_query(
                "/v1/analytics/hero-stats",
                &[],
                day_floor_ago(days),
                scope,
                &[("bucket", "start_time_day")],
            ),
            Ttl::Stats,
        )
        .await
    }

    /// Todos os confrontos herói × herói do filtro (~1900 linhas, ~700 KB).
    pub async fn hero_counters(
        &self,
        scope: Scope,
        days: u32,
        same_lane: bool,
    ) -> Result<Vec<CounterRow>, Error> {
        self.get(
            &pair_query("/v1/analytics/hero-counter-stats", scope, days, same_lane),
            Ttl::Stats,
        )
        .await
    }

    /// Todas as duplas no mesmo time do filtro (~950 linhas, ~340 KB).
    pub async fn hero_synergy(
        &self,
        scope: Scope,
        days: u32,
        same_lane: bool,
    ) -> Result<Vec<SynergyRow>, Error> {
        self.get(
            &pair_query("/v1/analytics/hero-synergy-stats", scope, days, same_lane),
            Ttl::Stats,
        )
        .await
    }
}

fn pair_query(path: &str, scope: Scope, days: u32, same_lane: bool) -> String {
    stats_query(
        path,
        &[],
        day_floor_ago(days),
        scope,
        &[("same_lane_filter", if same_lane { "true" } else { "false" })],
    )
}

/// Início do dia (UTC) de `days` dias atrás (o mesmo arredondamento de `dapi.rs`: URL estável no dia).
fn day_floor_ago(days: u32) -> u64 {
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let day = 86_400;
    (now / day).saturating_sub(u64::from(days)) * day
}

// ---- Nota da tier list ----

/// Nota do herói na tier list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Grade {
    #[serde(rename = "S+")]
    SPlus,
    S,
    A,
    B,
    C,
    D,
}

/// Força mínima e máxima da priori, em partidas "fictícias".
const PRIOR_MIN: f64 = 50.0;
const PRIOR_MAX: f64 = 20_000.0;
/// Priori usada quando não dá para estimar (poucos heróis ou dispersão toda explicada pelo ruído).
const PRIOR_FALLBACK: f64 = 1_000.0;

/// Média global `p0` e força `k` da priori Beta, estimadas dos próprios dados (empirical Bayes,
/// método dos momentos, ponderado pelas partidas para herói com pouca amostra não inflar a conta):
///
/// - `p0 = Σwins / Σmatches` (perto de 50%), `N = Σmatches`, `m` = número de heróis;
/// - cada WR `p_i` varia em torno de `p0` pela diferença real entre heróis (`τ²`) mais o ruído da
///   amostra (`p0·(1−p0)/n_i`), então `E[Σ n_i·(p_i − p0)²] ≈ τ²·N + (m−1)·p0·(1−p0)`, de onde
///   `τ² = (Σ n_i·(p_i − p0)² − (m−1)·p0·(1−p0)) / N`;
/// - uma Beta de média `p0` e variância `τ²` tem `k = p0·(1−p0)/τ² − 1` (limitado a
///   `[PRIOR_MIN, PRIOR_MAX]`; sem `τ²` positivo ou com menos de 3 heróis, `PRIOR_FALLBACK`).
///
/// `rows` são pares `(wins, matches)`; heróis sem partida ficam de fora.
pub fn prior(rows: &[(u64, u64)]) -> (f64, f64) {
    let rows: Vec<(f64, f64)> = rows
        .iter()
        .filter(|(_, n)| *n > 0)
        .map(|&(w, n)| (w as f64, n as f64))
        .collect();
    let (w, n) = rows
        .iter()
        .fold((0.0, 0.0), |(sw, sn), (w, n)| (sw + w, sn + n));
    if n <= 0.0 {
        return (0.5, PRIOR_FALLBACK);
    }
    let p0 = w / n;
    if rows.len() < 3 {
        return (p0, PRIOR_FALLBACK);
    }
    let spread: f64 = rows.iter().map(|(w, n)| n * (w / n - p0).powi(2)).sum();
    let noise = (rows.len() - 1) as f64 * p0 * (1.0 - p0);
    let tau2 = (spread - noise) / n;
    let k = if tau2 > 0.0 {
        (p0 * (1.0 - p0) / tau2 - 1.0).clamp(PRIOR_MIN, PRIOR_MAX)
    } else {
        PRIOR_FALLBACK
    };
    (p0, k)
}

/// WR "puxado" para a média: `(wins + k·p0) / (matches + k)`. Com muita partida fica no WR real;
/// com pouca, perto de `p0`. Resultado de 0 a 1.
pub fn shrink(wins: u64, matches: u64, p0: f64, k: f64) -> f64 {
    (wins as f64 + k * p0) / (matches as f64 + k)
}

/// Nota pelo desvio do WR ajustado em relação aos outros heróis (`z` = desvios-padrão da média):
/// S+ ≥ 1,5 · S ≥ 0,75 · A ≥ 0,25 · B ≥ −0,25 · C ≥ −1 · D abaixo.
pub fn grade(z: f64) -> Grade {
    match z {
        z if z >= 1.5 => Grade::SPlus,
        z if z >= 0.75 => Grade::S,
        z if z >= 0.25 => Grade::A,
        z if z >= -0.25 => Grade::B,
        z if z >= -1.0 => Grade::C,
        _ => Grade::D,
    }
}

/// Linha da tier list: a estatística do herói, o WR ajustado (0–100) e a nota.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TierRow {
    #[serde(flatten)]
    pub stat: HeroStat,
    pub score: f64,
    pub grade: Grade,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TierList {
    pub rows: Vec<TierRow>,
    /// WR médio das partidas (0–100).
    pub mean: f64,
    /// Força da priori (partidas fictícias) usada no ajuste.
    pub prior: f64,
}

/// Nota para cada herói: WR ajustado pela amostra ([`prior`] + [`shrink`]) e nota pelo `z` desse
/// WR ajustado entre os heróis ([`grade`]).
pub fn tier_list(stats: Vec<HeroStat>) -> TierList {
    let stats: Vec<HeroStat> = stats.into_iter().filter(|s| s.matches > 0).collect();
    let pairs: Vec<(u64, u64)> = stats.iter().map(|s| (s.wins, s.matches)).collect();
    let (p0, k) = prior(&pairs);
    let scores: Vec<f64> = stats
        .iter()
        .map(|s| shrink(s.wins, s.matches, p0, k))
        .collect();
    let len = scores.len().max(1) as f64;
    let mean = scores.iter().sum::<f64>() / len;
    let sd = (scores.iter().map(|s| (s - mean).powi(2)).sum::<f64>() / len).sqrt();
    let rows = stats
        .into_iter()
        .zip(scores)
        .map(|(stat, s)| {
            let z = if sd > 1e-9 { (s - mean) / sd } else { 0.0 };
            TierRow {
                stat,
                score: 100.0 * s,
                grade: grade(z),
            }
        })
        .collect();
    TierList {
        rows,
        mean: 100.0 * p0,
        prior: k,
    }
}

// ---- Tendência ----

/// WR por dia e a diferença entre a metade recente e a antiga do período.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trend {
    pub hero_id: u32,
    /// WR da metade mais recente dos dias menos o da metade anterior, em pontos (0–100).
    pub delta: Option<f64>,
    /// WR (0–100) de cada dia com partida, do mais antigo ao mais novo.
    pub points: Vec<f64>,
}

pub fn trends(rows: &[DailyStat]) -> Vec<Trend> {
    let mut days: Vec<u64> = rows.iter().map(|r| r.bucket).collect();
    days.sort_unstable();
    days.dedup();
    // Dias da metade antiga (o resto é a recente).
    let split = days.get(days.len() / 2).copied().unwrap_or(u64::MAX);
    let mut by_hero: BTreeMap<u32, Vec<&DailyStat>> = BTreeMap::new();
    for r in rows {
        by_hero.entry(r.hero_id).or_default().push(r);
    }
    by_hero
        .into_iter()
        .map(|(hero_id, mut list)| {
            list.sort_by_key(|r| r.bucket);
            let (mut old, mut new) = ((0, 0), (0, 0));
            for r in &list {
                let half = if r.bucket < split { &mut old } else { &mut new };
                half.0 += r.wins;
                half.1 += r.matches;
            }
            let wr = |(w, n): (u64, u64)| 100.0 * w as f64 / n as f64;
            Trend {
                hero_id,
                delta: (old.1 > 0 && new.1 > 0).then(|| wr(new) - wr(old)),
                points: list
                    .iter()
                    .filter(|r| r.matches > 0)
                    .map(|r| wr((r.wins, r.matches)))
                    .collect(),
            }
        })
        .collect()
}

// ---- Confrontos ----

/// Partidas fictícias com que o WR de uma dupla é puxado para o WR base do herói.
const PAIR_PRIOR: f64 = 100.0;

/// Um herói do outro lado (inimigo ou aliado).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pair {
    pub hero_id: u32,
    pub wins: u64,
    pub matches: u64,
    /// WR do herói escolhido com/contra este (0–100), sem ajuste.
    pub wr: f64,
    /// WR ajustado pela amostra menos o WR base do herói, em pontos.
    pub delta: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Side {
    /// WR base do herói nestas linhas (0–100).
    pub base: f64,
    pub pairs: Vec<Pair>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Matchups {
    pub hero_id: u32,
    /// Contra cada inimigo.
    pub enemies: Side,
    /// Com cada aliado.
    pub allies: Side,
}

/// Linhas `(outro herói, wins do escolhido, partidas)` → base e diferença de cada um para a base.
fn side(rows: Vec<(u32, u64, u64)>) -> Side {
    let (w, n) = rows
        .iter()
        .fold((0, 0), |(sw, sn), &(_, w, n)| (sw + w, sn + n));
    let base = if n > 0 { w as f64 / n as f64 } else { 0.5 };
    let mut pairs: Vec<Pair> = rows
        .into_iter()
        .filter(|&(_, _, n)| n > 0)
        .map(|(hero_id, wins, matches)| Pair {
            hero_id,
            wins,
            matches,
            wr: 100.0 * wins as f64 / matches as f64,
            delta: 100.0 * (shrink(wins, matches, base, PAIR_PRIOR) - base),
        })
        .collect();
    pairs.sort_by(|a, b| b.delta.total_cmp(&a.delta));
    Side {
        base: 100.0 * base,
        pairs,
    }
}

/// Fatia de um herói nas tabelas de todos os confrontos.
pub fn matchups(hero_id: u32, counters: &[CounterRow], synergy: &[SynergyRow]) -> Matchups {
    let enemies = counters
        .iter()
        .filter(|r| r.hero_id == hero_id && r.enemy_hero_id != hero_id)
        .map(|r| (r.enemy_hero_id, r.wins, r.matches_played))
        .collect();
    let allies = synergy
        .iter()
        .filter_map(|r| {
            let other = if r.hero_id1 == hero_id {
                r.hero_id2
            } else if r.hero_id2 == hero_id {
                r.hero_id1
            } else {
                return None;
            };
            (other != hero_id).then_some((other, r.wins, r.matches_played))
        })
        .collect();
    Matchups {
        hero_id,
        enemies: side(enemies),
        allies: side(allies),
    }
}

// ---- Comandos ----

/// Elo, modo e período das configurações (os mesmos da tela de heróis).
async fn scope(shared: &Shared) -> (Scope, u32) {
    let s = shared.settings.lock().await;
    (Scope::new(s.rank_tier, s.game_mode), s.days)
}

#[tauri::command]
pub async fn meta_tier_list(shared: State<'_, Arc<Shared>>) -> Result<TierList, String> {
    let (scope, days) = scope(&shared).await;
    let stats = shared
        .dapi
        .hero_stats_in(scope, days)
        .await
        .map_err(|e| e.to_string())?;
    Ok(tier_list(stats))
}

#[tauri::command]
pub async fn meta_trends(shared: State<'_, Arc<Shared>>) -> Result<Vec<Trend>, String> {
    let (scope, days) = scope(&shared).await;
    let rows = shared
        .dapi
        .hero_stats_daily(scope, days)
        .await
        .map_err(|e| e.to_string())?;
    Ok(trends(&rows))
}

#[tauri::command]
pub async fn meta_matchups(
    shared: State<'_, Arc<Shared>>,
    hero_id: u32,
    same_lane: bool,
) -> Result<Matchups, String> {
    let (scope, days) = scope(&shared).await;
    // O filtro de lane é do modo normal (a janela o desliga no Street Brawl).
    let same_lane = same_lane && scope.mode == GameMode::Normal;
    let counters = shared
        .dapi
        .hero_counters(scope, days, same_lane)
        .await
        .map_err(|e| e.to_string())?;
    let synergy = shared
        .dapi
        .hero_synergy(scope, days, same_lane)
        .await
        .map_err(|e| e.to_string())?;
    Ok(matchups(hero_id, &counters, &synergy))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dapi::Badge;

    fn stat(hero_id: u32, wins: u64, matches: u64) -> HeroStat {
        HeroStat {
            hero_id,
            wins,
            losses: matches - wins,
            matches,
            total_kills: 0,
            total_deaths: 0,
            total_assists: 0,
            total_net_worth: 0,
        }
    }

    #[test]
    fn shrink_pulls_small_samples_to_the_mean() {
        // 3 de 3 com priori de 100 partidas a 50%: quase 50%.
        let small = shrink(3, 3, 0.5, 100.0);
        assert!((small - 53.0 / 103.0).abs() < 1e-12);
        // Com muita partida, fica perto do WR real.
        let big = shrink(60_000, 100_000, 0.5, 100.0);
        assert!((big - 0.6).abs() < 0.001);
        // Sem partida, é a média.
        assert_eq!(shrink(0, 0, 0.52, 10.0), 0.52);
    }

    #[test]
    fn prior_from_moments() {
        // WR 45%, 50% e 55% com 10 000 partidas: Σn·(p−p0)² = 50, ruído = 2·0,25.
        let (p0, k) = prior(&[(4_500, 10_000), (5_000, 10_000), (5_500, 10_000)]);
        assert!((p0 - 0.5).abs() < 1e-12);
        let tau2 = (50.0 - 0.5) / 30_000.0;
        assert!((k - (0.25 / tau2 - 1.0)).abs() < 1e-6, "k = {k}");
        // Todos iguais: a dispersão é só ruído, vale a priori padrão.
        let (_, k) = prior(&[(500, 1_000), (500, 1_000), (500, 1_000)]);
        assert_eq!(k, PRIOR_FALLBACK);
        // Poucos heróis ou nenhum: priori padrão, média 50% sem dados.
        assert_eq!(prior(&[]), (0.5, PRIOR_FALLBACK));
        assert_eq!(prior(&[(6, 10)]).1, PRIOR_FALLBACK);
        // Dispersão enorme: k fica no mínimo.
        let (_, k) = prior(&[(100, 1_000), (900, 1_000), (500, 1_000)]);
        assert_eq!(k, PRIOR_MIN);
    }

    #[test]
    fn grade_thresholds() {
        assert_eq!(grade(2.0), Grade::SPlus);
        assert_eq!(grade(1.5), Grade::SPlus);
        assert_eq!(grade(1.0), Grade::S);
        assert_eq!(grade(0.3), Grade::A);
        assert_eq!(grade(0.0), Grade::B);
        assert_eq!(grade(-0.5), Grade::C);
        assert_eq!(grade(-1.0), Grade::C);
        assert_eq!(grade(-1.01), Grade::D);
        assert_eq!(serde_json::to_string(&Grade::SPlus).unwrap(), "\"S+\"");
    }

    #[test]
    fn tier_list_orders_by_adjusted_wr() {
        let list = tier_list(vec![
            stat(1, 5_600, 10_000),
            stat(2, 5_200, 10_000),
            stat(3, 5_000, 10_000),
            stat(4, 4_800, 10_000),
            stat(5, 4_400, 10_000),
            // 3 de 3: WR de 100%, mas a amostra é minúscula.
            stat(6, 3, 3),
            stat(7, 0, 0),
        ]);
        assert_eq!(list.rows.len(), 6, "herói sem partida fica de fora");
        let by = |id: u32| list.rows.iter().find(|r| r.stat.hero_id == id).unwrap();
        assert_eq!(by(1).grade, Grade::SPlus);
        assert_eq!(by(5).grade, Grade::D);
        assert!(by(1).score > by(2).score && by(2).score > by(4).score);
        // O 100% em 3 partidas fica perto da média, longe do topo.
        assert!(by(6).score < by(2).score, "score = {}", by(6).score);
        assert!(by(6).score > 49.0);
        // Todos iguais: todos B.
        let flat = tier_list(vec![stat(1, 50, 100), stat(2, 50, 100), stat(3, 50, 100)]);
        assert!(flat.rows.iter().all(|r| r.grade == Grade::B));
    }

    #[test]
    fn tier_row_serializes_flat() {
        let list = tier_list(vec![stat(1, 50, 100)]);
        let v = serde_json::to_value(&list).unwrap();
        assert_eq!(v["rows"][0]["heroId"], 1);
        assert_eq!(v["rows"][0]["grade"], "B");
        assert!(v["rows"][0]["score"].is_number());
    }

    #[test]
    fn trend_compares_halves() {
        let day = |hero_id, bucket, wins, matches| DailyStat {
            hero_id,
            bucket,
            wins,
            matches,
        };
        let rows = vec![
            day(1, 0, 40, 100),
            day(1, 86_400, 40, 100),
            day(1, 172_800, 60, 100),
            day(1, 259_200, 60, 100),
            day(2, 259_200, 5, 10),
        ];
        let t = trends(&rows);
        assert_eq!(t[0].hero_id, 1);
        assert!((t[0].delta.unwrap() - 20.0).abs() < 1e-9);
        assert_eq!(t[0].points, vec![40.0, 40.0, 60.0, 60.0]);
        // Só a metade recente: sem diferença.
        assert_eq!(t[1].delta, None);
        assert!(trends(&[]).is_empty());
    }

    #[test]
    fn matchups_slice_one_hero() {
        let c = |hero_id, enemy_hero_id, wins, matches_played| CounterRow {
            hero_id,
            enemy_hero_id,
            wins,
            matches_played,
        };
        let counters = vec![
            c(1, 2, 600, 1_000),
            c(2, 1, 400, 1_000),
            c(1, 3, 400, 1_000),
            c(3, 1, 600, 1_000),
            c(1, 4, 10, 10),
        ];
        let synergy = vec![
            SynergyRow {
                hero_id1: 1,
                hero_id2: 2,
                wins: 550,
                matches_played: 1_000,
            },
            SynergyRow {
                hero_id1: 0,
                hero_id2: 1,
                wins: 450,
                matches_played: 1_000,
            },
            SynergyRow {
                hero_id1: 2,
                hero_id2: 3,
                wins: 900,
                matches_played: 1_000,
            },
        ];
        let m = matchups(1, &counters, &synergy);
        // Base contra: 1010 de 2010.
        assert!((m.enemies.base - 100.0 * 1_010.0 / 2_010.0).abs() < 1e-9);
        let ids: Vec<u32> = m.enemies.pairs.iter().map(|p| p.hero_id).collect();
        // 10 de 10 contra o 4 é pouca amostra: fica entre os dois de verdade.
        assert_eq!(ids, vec![2, 4, 3]);
        let p4 = &m.enemies.pairs[1];
        assert_eq!(p4.wr, 100.0);
        assert!(p4.delta < m.enemies.pairs[0].delta);
        // Aliados: lê os dois sentidos e ignora duplas sem o herói.
        let allies: Vec<u32> = m.allies.pairs.iter().map(|p| p.hero_id).collect();
        assert_eq!(allies, vec![2, 0]);
        assert!((m.allies.base - 50.0).abs() < 1e-9);
        assert!(m.allies.pairs[0].delta > 0.0 && m.allies.pairs[1].delta < 0.0);
    }

    #[test]
    fn pair_queries_are_stable() {
        let a = pair_query("/v1/x", Scope::new(6, GameMode::Normal), 14, true);
        assert!(a.contains("min_average_badge=60&max_average_badge=116&same_lane_filter=true"));
        assert_eq!(
            a,
            pair_query("/v1/x", Scope::new(6, GameMode::Normal), 14, true)
        );
        assert!(
            pair_query("/v1/x", Scope::normal(Badge::ALL), 7, false)
                .ends_with("same_lane_filter=false")
        );
        let b = pair_query("/v1/x", Scope::new(6, GameMode::StreetBrawl), 14, false);
        assert!(b.ends_with("&game_mode=street_brawl&same_lane_filter=false"));
        assert!(!b.contains("average_badge"));
    }
}
