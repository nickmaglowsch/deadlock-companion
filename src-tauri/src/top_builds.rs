//! Builds do alto elo (pedido de 2026-12-04, à moda do mod "Better Builds"): as builds publicadas que
//! os jogadores das partidas de elo mais alto mais usaram, com o WR delas nessas partidas.
//!
//! De onde vem: `/v1/analytics/hero-build-stats` (a build que cada jogador tinha escolhida quando a
//! partida começou, das partidas com demo analisada) filtrado pela média do lobby; depois cada build
//! pelo id em `/v1/builds` (a busca no banco do deadlock-api, nunca o Game Coordinator: o id veio da
//! própria estatística, que só traz builds que estão lá). Nada do autor sai daqui além do nome da build.
//!
//! O `hero-build-stats` não tem `game_mode`: é sempre do modo normal (a janela diz isso).

use crate::app::Shared;
use crate::builds::{self, CommunityBuild};
use crate::dapi::{Dapi, Error, Ttl, query};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
use std::time::SystemTime;
use tauri::State;

/// Tiers tentados, do mais alto: Ascendente+ e, se der pouca build, Fantasma+.
const TIERS: [u8; 2] = [10, 9];
/// Período da estatística.
const DAYS: u32 = 30;
/// Partidas de uma build para ela entrar.
const MIN_MATCHES: u64 = 10;
/// Abaixo disto no tier mais alto, tenta o seguinte.
const ENOUGH: usize = 3;
/// Builds mostradas.
const SHOW: usize = 6;

/// Linha de `/v1/analytics/hero-build-stats`.
#[derive(Debug, Clone, Deserialize)]
struct BuildStatRow {
    hero_build_id: u32,
    #[serde(default)]
    wins: u64,
    #[serde(default)]
    matches: u64,
    /// Jogadores diferentes que usaram a build.
    #[serde(default)]
    players: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopBuild {
    #[serde(flatten)]
    pub build: CommunityBuild,
    /// Partidas do alto elo com a build, vitórias e jogadores diferentes.
    pub matches: u64,
    pub wins: u64,
    pub players: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopBuilds {
    pub hero_id: u32,
    /// Tier mínimo da média do lobby (10 = Ascendente).
    pub tier: u8,
    pub days: u32,
    pub builds: Vec<TopBuild>,
}

/// Início do dia (UTC) de `days` dias atrás (a mesma URL o dia todo).
fn day_floor_ago(days: u32) -> u64 {
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    (now / 86_400).saturating_sub(u64::from(days)) * 86_400
}

impl Dapi {
    async fn hero_build_stats(&self, hero: u32, tier: u8) -> Result<Vec<BuildStatRow>, Error> {
        let (hero, since, min, matches) = (
            hero.to_string(),
            day_floor_ago(DAYS).to_string(),
            (u32::from(tier) * 10).to_string(),
            MIN_MATCHES.to_string(),
        );
        self.get(
            &query(
                "/v1/analytics/hero-build-stats",
                &[
                    ("hero_ids", &hero),
                    ("min_unix_timestamp", &since),
                    ("min_average_badge", &min),
                    ("max_average_badge", "116"),
                    ("min_matches", &matches),
                ],
            ),
            Ttl::Stats,
        )
        .await
    }

    /// A última versão de uma build que a estatística citou (busca no banco deles, sem Game Coordinator).
    async fn build_by_id(&self, hero: u32, id: u32) -> Result<Vec<Value>, Error> {
        self.get(
            &query(
                "/v1/builds",
                &[
                    ("hero_id", &hero.to_string()),
                    ("build_id", &id.to_string()),
                    ("only_latest", "true"),
                ],
            ),
            Ttl::Stats,
        )
        .await
    }
}

/// As mais usadas primeiro (jogadores diferentes, depois partidas), só as com amostra.
fn rank(mut rows: Vec<BuildStatRow>) -> Vec<BuildStatRow> {
    rows.retain(|r| r.matches >= MIN_MATCHES && r.hero_build_id > 0);
    rows.sort_by(|a, b| {
        (b.players, b.matches, a.hero_build_id).cmp(&(a.players, a.matches, b.hero_build_id))
    });
    rows
}

pub async fn top_builds(dapi: &Dapi, hero_id: u32) -> Result<TopBuilds, Error> {
    let mut chosen = (TIERS[0], Vec::new());
    for tier in TIERS {
        let rows = rank(dapi.hero_build_stats(hero_id, tier).await?);
        let enough = rows.len() >= ENOUGH;
        if enough || chosen.1.is_empty() || rows.len() > chosen.1.len() {
            chosen = (tier, rows);
        }
        if enough {
            break;
        }
    }
    let (tier, rows) = chosen;
    let mut builds = Vec::new();
    for r in rows {
        if builds.len() >= SHOW {
            break;
        }
        // Uma build apagada ou escondida some da busca: fica de fora, sem nova tentativa.
        let Ok(raw) = dapi.build_by_id(hero_id, r.hero_build_id).await else {
            continue;
        };
        if let Some(build) = builds::community_from(&raw)
            .into_iter()
            .find(|b| b.id == r.hero_build_id)
        {
            builds.push(TopBuild {
                build,
                matches: r.matches,
                wins: r.wins,
                players: r.players,
            });
        }
    }
    Ok(TopBuilds {
        hero_id,
        tier,
        days: DAYS,
        builds,
    })
}

#[tauri::command]
pub async fn get_top_builds(
    shared: State<'_, Arc<Shared>>,
    hero_id: u32,
) -> Result<TopBuilds, String> {
    top_builds(&shared.dapi, hero_id)
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: u32, matches: u64, players: u64) -> BuildStatRow {
        BuildStatRow {
            hero_build_id: id,
            wins: matches / 2,
            matches,
            players,
        }
    }

    #[test]
    fn most_used_by_distinct_players_first() {
        let out = rank(vec![
            row(1, 400, 20),
            row(2, 50, 30),
            row(3, 5, 99),
            row(4, 60, 30),
        ]);
        let ids: Vec<u32> = out.iter().map(|r| r.hero_build_id).collect();
        // A 3 tem poucas partidas; a 4 empata em jogadores com a 2 e tem mais partidas.
        assert_eq!(ids, vec![4, 2, 1]);
    }
}
