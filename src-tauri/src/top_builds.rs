//! Builds do alto elo (pedido de 2026-12-04, à moda do mod "Better Builds"), com duas fontes:
//!
//! - **Estatística** (padrão): as builds publicadas que os jogadores das partidas de elo mais alto
//!   mais usaram, com o WR delas nessas partidas. De `/v1/analytics/hero-build-stats` (a build que
//!   cada jogador tinha escolhida quando a partida começou, das partidas com demo analisada)
//!   filtrado pela média do lobby.
//! - **Jogadores do topo** (issue #17): as builds que os primeiros do leaderboard do herói numa
//!   região usaram nos últimos dias e as que eles mesmos publicaram. É o critério do mod: a aba
//!   "High Elo" do Better Builds (de paul lock; o código está no QOL Lock, `civo7/QOLLOCK`,
//!   `panorama/scripts/manifests/ql_better_builds/`) lista as builds escritas por um "jogador
//!   confiável" ou usadas por pelo menos dois deles, e "confiável" é quem está no leaderboard (NA e
//!   EU), quem joga a Night Shift e contas escolhidas à mão, com os dados do deadlock-api. O app usa
//!   só a parte pública e reproduzível disso: o leaderboard do herói (`/v1/leaderboard/{região}/
//!   {herói}`), o `hero-build-stats` com `account_ids` e a busca `/v1/builds?author_id=`.
//!
//! Cada build vem pelo id em `/v1/builds` (a busca no banco do deadlock-api, nunca o Game
//! Coordinator: o id veio da própria estatística, que só traz builds que estão lá; nada de
//! `/v1/builds/by-author`). Nada do autor sai daqui além do nome da build e, na fonte do topo, o
//! lugar dele no leaderboard. O leaderboard traz o nome de cada jogador: ele não vai para o disco
//! (o cache guarda só lugar e account id, [`Dapi::get_reduced`]) nem para a janela.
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

/// Jogadores do leaderboard do herói considerados (só os de account id único).
const LEADERS: usize = 30;
/// Dos jogadores do topo, quantos têm as builds publicadas procuradas (uma requisição cada).
const AUTHORS: usize = 5;
/// Partidas dos jogadores do topo com uma build para ela entrar.
const LEADER_MIN_MATCHES: u64 = 3;

/// De onde vêm as builds do cartão.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TopSource {
    /// As mais usadas nas partidas de elo alto (média do lobby).
    #[default]
    Stats,
    /// As usadas e as publicadas pelos primeiros do leaderboard do herói.
    Leaders,
}

/// Região do leaderboard (`/v1/leaderboard/{region}`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Region {
    #[default]
    Europe,
    NorthAmerica,
    SouthAmerica,
    Asia,
    Oceania,
}

impl Region {
    /// O nome no caminho do deadlock-api.
    pub fn path(self) -> &'static str {
        match self {
            Region::Europe => "Europe",
            Region::NorthAmerica => "NAmerica",
            Region::SouthAmerica => "SAmerica",
            Region::Asia => "Asia",
            Region::Oceania => "Oceania",
        }
    }
}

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

/// Um jogador do leaderboard, sem o nome: o lugar e o account id (só quando é um só).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Leader {
    rank: u32,
    account_id: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopBuild {
    #[serde(flatten)]
    pub build: CommunityBuild,
    /// Partidas com a build (do alto elo ou dos jogadores do topo), vitórias e jogadores diferentes.
    pub matches: u64,
    pub wins: u64,
    pub players: u64,
    /// Fonte do topo: o lugar do autor no leaderboard do herói, se ele está entre os considerados.
    pub author_rank: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopBuilds {
    pub hero_id: u32,
    pub source: TopSource,
    /// Tier mínimo da média do lobby (10 = Ascendente); só na estatística.
    pub tier: u8,
    pub days: u32,
    /// Fonte do topo: a região e quantos jogadores do leaderboard entraram.
    pub region: Option<Region>,
    pub leaders: u32,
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

    /// As builds que os jogadores `accounts` começaram partidas com o herói, nos últimos dias.
    async fn leader_build_stats(
        &self,
        hero: u32,
        accounts: &[Leader],
    ) -> Result<Vec<BuildStatRow>, Error> {
        let ids = accounts
            .iter()
            .map(|l| l.account_id.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let (hero, since, matches) = (
            hero.to_string(),
            day_floor_ago(DAYS).to_string(),
            LEADER_MIN_MATCHES.to_string(),
        );
        self.get(
            &query(
                "/v1/analytics/hero-build-stats",
                &[
                    ("hero_ids", &hero),
                    ("min_unix_timestamp", &since),
                    ("min_matches", &matches),
                    ("account_ids", &ids),
                ],
            ),
            Ttl::Stats,
        )
        .await
    }

    /// Os primeiros do leaderboard do herói na região, sem nomes (o cache guarda só lugar e id).
    async fn hero_leaders(&self, hero: u32, region: Region) -> Result<Vec<Leader>, Error> {
        let path = format!("/v1/leaderboard/{}/{hero}", region.path());
        match self
            .get_reduced(&path, Ttl::Stats, |v| leaders_from(&v))
            .await
        {
            Ok(l) => Ok(l),
            Err(Error::NotFound) => Ok(Vec::new()),
            Err(e) => Err(e),
        }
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

    /// As builds do herói publicadas por um jogador do topo (busca no banco deles; nunca o
    /// `/v1/builds/by-author`, que vai ao Game Coordinator).
    async fn builds_by_author(&self, hero: u32, author: u32) -> Result<Vec<Value>, Error> {
        self.get(
            &query(
                "/v1/builds",
                &[
                    ("hero_id", &hero.to_string()),
                    ("author_id", &author.to_string()),
                    ("only_latest", "true"),
                ],
            ),
            Ttl::Stats,
        )
        .await
    }
}

/// Os primeiros [`LEADERS`] do leaderboard com um account id só (o deadlock-api avisa que
/// `possible_account_ids` erra quando o nome se repete: esses ficam de fora). O nome não é lido.
fn leaders_from(raw: &Value) -> Vec<Leader> {
    let Some(entries) = raw["entries"].as_array() else {
        return Vec::new();
    };
    entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            let ids = e["possible_account_ids"].as_array()?;
            let [id] = ids.as_slice() else {
                return None;
            };
            let account_id = u32::try_from(id.as_u64()?).ok().filter(|id| *id > 0)?;
            let rank = e["rank"]
                .as_u64()
                .and_then(|r| u32::try_from(r).ok())
                .filter(|r| *r > 0)
                .unwrap_or_else(|| u32::try_from(i + 1).unwrap_or(u32::MAX));
            Some(Leader { rank, account_id })
        })
        .take(LEADERS)
        .collect()
}

/// O autor de uma build da resposta de `/v1/builds`.
fn author_of(raw: &[Value], build: u32) -> Option<u32> {
    raw.iter()
        .find(|v| v["hero_build"]["hero_build_id"].as_u64() == Some(u64::from(build)))
        .and_then(|v| v["hero_build"]["author_account_id"].as_u64())
        .and_then(|a| u32::try_from(a).ok())
}

/// O lugar no leaderboard de um account id, se ele está entre os considerados.
fn rank_of(leaders: &[Leader], account: Option<u32>) -> Option<u32> {
    let account = account?;
    leaders
        .iter()
        .find(|l| l.account_id == account)
        .map(|l| l.rank)
}

/// As mais usadas primeiro (jogadores diferentes, depois partidas), só as com `min` partidas.
fn rank(mut rows: Vec<BuildStatRow>, min: u64) -> Vec<BuildStatRow> {
    rows.retain(|r| r.matches >= min && r.hero_build_id > 0);
    rows.sort_by(|a, b| {
        (b.players, b.matches, a.hero_build_id).cmp(&(a.players, a.matches, b.hero_build_id))
    });
    rows
}

/// Junta as builds usadas pelos jogadores do topo (na ordem de [`rank`]) com as que eles publicaram
/// e ninguém do topo usou (depois, pelo lugar do autor), sem repetir, até [`SHOW`].
fn merge(used: Vec<TopBuild>, authored: Vec<TopBuild>) -> Vec<TopBuild> {
    let mut out = used;
    out.truncate(SHOW);
    let mut authored = authored;
    authored.sort_by_key(|b| (b.author_rank.unwrap_or(u32::MAX), b.build.id));
    for b in authored {
        if out.len() >= SHOW {
            break;
        }
        if !out.iter().any(|o| o.build.id == b.build.id) {
            out.push(b);
        }
    }
    out
}

pub async fn top_builds(dapi: &Dapi, hero_id: u32) -> Result<TopBuilds, Error> {
    let mut chosen = (TIERS[0], Vec::new());
    for tier in TIERS {
        let rows = rank(dapi.hero_build_stats(hero_id, tier).await?, MIN_MATCHES);
        let enough = rows.len() >= ENOUGH;
        if enough || chosen.1.is_empty() || rows.len() > chosen.1.len() {
            chosen = (tier, rows);
        }
        if enough {
            break;
        }
    }
    let (tier, rows) = chosen;
    let builds = fetch_used(dapi, hero_id, rows, &[]).await;
    Ok(TopBuilds {
        hero_id,
        source: TopSource::Stats,
        tier,
        days: DAYS,
        region: None,
        leaders: 0,
        builds,
    })
}

/// Busca cada build citada pela estatística, até [`SHOW`]. Uma build apagada ou escondida some da
/// busca: fica de fora, sem nova tentativa.
async fn fetch_used(
    dapi: &Dapi,
    hero_id: u32,
    rows: Vec<BuildStatRow>,
    leaders: &[Leader],
) -> Vec<TopBuild> {
    let mut builds = Vec::new();
    for r in rows {
        if builds.len() >= SHOW {
            break;
        }
        let Ok(raw) = dapi.build_by_id(hero_id, r.hero_build_id).await else {
            continue;
        };
        if let Some(build) = builds::community_from(&raw)
            .into_iter()
            .find(|b| b.id == r.hero_build_id)
        {
            builds.push(TopBuild {
                author_rank: rank_of(leaders, author_of(&raw, build.id)),
                build,
                matches: r.matches,
                wins: r.wins,
                players: r.players,
            });
        }
    }
    builds
}

/// Fonte do topo: as builds usadas e as publicadas pelos primeiros do leaderboard do herói.
pub async fn leader_builds(dapi: &Dapi, hero_id: u32, region: Region) -> Result<TopBuilds, Error> {
    let leaders = dapi.hero_leaders(hero_id, region).await?;
    let mut builds = Vec::new();
    if !leaders.is_empty() {
        let rows = rank(
            dapi.leader_build_stats(hero_id, &leaders).await?,
            LEADER_MIN_MATCHES,
        );
        let used = fetch_used(dapi, hero_id, rows, &leaders).await;
        let mut authored = Vec::new();
        for l in leaders.iter().take(AUTHORS) {
            // Sem builds publicadas (o comum) ou erro: segue para o próximo.
            let Ok(raw) = dapi.builds_by_author(hero_id, l.account_id).await else {
                continue;
            };
            for build in builds::community_from(&raw) {
                if author_of(&raw, build.id) != Some(l.account_id) {
                    continue;
                }
                authored.push(TopBuild {
                    build,
                    matches: 0,
                    wins: 0,
                    players: 0,
                    author_rank: Some(l.rank),
                });
            }
        }
        builds = merge(used, authored);
    }
    Ok(TopBuilds {
        hero_id,
        source: TopSource::Leaders,
        tier: 0,
        days: DAYS,
        region: Some(region),
        leaders: u32::try_from(leaders.len()).unwrap_or(u32::MAX),
        builds,
    })
}

#[tauri::command]
pub async fn get_top_builds(
    shared: State<'_, Arc<Shared>>,
    hero_id: u32,
    source: Option<TopSource>,
    region: Option<Region>,
) -> Result<TopBuilds, String> {
    let r = match source.unwrap_or_default() {
        TopSource::Stats => top_builds(&shared.dapi, hero_id).await,
        TopSource::Leaders => {
            leader_builds(&shared.dapi, hero_id, region.unwrap_or_default()).await
        }
    };
    r.map_err(|e| e.to_string())
}

/// `cargo run -- --top-builds <herói> [topo] [europe|north_america|south_america|asia|oceania]`:
/// as builds do cartão, para conferir contra o deadlock-api.
pub async fn cli(args: &[String]) {
    let Some(who) = args.first() else {
        println!("uso: --top-builds <id ou nome do herói> [topo] [região]");
        return;
    };
    let leaders = args[1..].iter().any(|a| a == "topo");
    let region = args[1..]
        .iter()
        .find_map(|a| serde_json::from_value::<Region>(Value::String(a.clone())).ok())
        .unwrap_or_default();
    let api = Dapi::new(std::env::temp_dir().join("deadlock-companion-diag"));
    let heroes = match api.heroes("english").await {
        Ok(h) => h,
        Err(e) => return println!("Heróis: erro {e}"),
    };
    let norm = |s: &str| s.to_lowercase().replace([' ', '&', '-'], "");
    let Some(hero) = heroes
        .iter()
        .find(|h| who.parse::<u32>().ok() == Some(h.id) || norm(&h.name).contains(&norm(who)))
    else {
        return println!("Herói não encontrado: {who}");
    };
    let data = if leaders {
        leader_builds(&api, hero.id, region).await
    } else {
        top_builds(&api, hero.id).await
    };
    let data = match data {
        Ok(d) => d,
        Err(e) => return println!("Erro: {e}"),
    };
    match data.source {
        TopSource::Stats => println!(
            "{} — builds do alto elo (média do lobby tier {}+, {} dias)",
            hero.name, data.tier, data.days
        ),
        TopSource::Leaders => println!(
            "{} — jogadores do topo ({:?}: {} do leaderboard do herói, {} dias)",
            hero.name, region, data.leaders, data.days
        ),
    }
    if data.builds.is_empty() {
        println!("  (nenhuma build)");
    }
    for b in &data.builds {
        let author = b
            .author_rank
            .map_or(String::new(), |r| format!(" · autor #{r}"));
        println!(
            "  {} (id {}): {} partidas, {} vitórias, {} jogadores{author}",
            b.build.name, b.build.id, b.matches, b.wins, b.players
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row(id: u32, matches: u64, players: u64) -> BuildStatRow {
        BuildStatRow {
            hero_build_id: id,
            wins: matches / 2,
            matches,
            players,
        }
    }

    fn top(id: u32, author_rank: Option<u32>) -> TopBuild {
        TopBuild {
            build: CommunityBuild {
                id,
                version: 1,
                name: format!("b{id}"),
                weekly_favorites: 0,
                favorites: 0,
                updated: None,
                items: Vec::new(),
                code: None,
                source: Default::default(),
            },
            matches: 0,
            wins: 0,
            players: 0,
            author_rank,
        }
    }

    #[test]
    fn most_used_by_distinct_players_first() {
        let out = rank(
            vec![
                row(1, 400, 20),
                row(2, 50, 30),
                row(3, 5, 99),
                row(4, 60, 30),
            ],
            MIN_MATCHES,
        );
        let ids: Vec<u32> = out.iter().map(|r| r.hero_build_id).collect();
        // A 3 tem poucas partidas; a 4 empata em jogadores com a 2 e tem mais partidas.
        assert_eq!(ids, vec![4, 2, 1]);
        // Entre os jogadores do topo, poucas partidas já bastam.
        assert_eq!(
            rank(vec![row(3, 5, 1), row(0, 9, 9)], LEADER_MIN_MATCHES).len(),
            1
        );
    }

    #[test]
    fn leaders_skip_ambiguous_ids_and_names() {
        let raw = json!({"entries": [
            {"account_name": "A", "possible_account_ids": [11], "rank": 1, "top_hero_ids": []},
            {"account_name": "B", "possible_account_ids": [12, 13], "rank": 2, "top_hero_ids": []},
            {"account_name": "C", "possible_account_ids": [], "rank": 3, "top_hero_ids": []},
            {"account_name": "D", "possible_account_ids": [14], "rank": null, "top_hero_ids": []},
            {"account_name": "E", "possible_account_ids": [0], "rank": 5, "top_hero_ids": []}
        ]});
        let l = leaders_from(&raw);
        assert_eq!(
            l,
            vec![
                Leader {
                    rank: 1,
                    account_id: 11
                },
                // Sem lugar: a posição na lista.
                Leader {
                    rank: 4,
                    account_id: 14
                },
            ]
        );
        // O que vai para o cache não tem nome.
        let saved = serde_json::to_string(&l).unwrap();
        assert!(!saved.contains("account_name") && !saved.contains("\"A\""));
        assert!(leaders_from(&json!({})).is_empty());
    }

    #[test]
    fn leaders_are_capped() {
        let entries: Vec<Value> = (1..=100)
            .map(|i| json!({"possible_account_ids": [i], "rank": i}))
            .collect();
        let l = leaders_from(&json!({ "entries": entries }));
        assert_eq!(l.len(), LEADERS);
        assert_eq!(l.last().unwrap().rank, LEADERS as u32);
    }

    #[test]
    fn author_rank_from_build() {
        let raw = vec![json!({"hero_build": {"hero_build_id": 7, "author_account_id": 14}})];
        let leaders = [Leader {
            rank: 4,
            account_id: 14,
        }];
        assert_eq!(author_of(&raw, 7), Some(14));
        assert_eq!(author_of(&raw, 8), None);
        assert_eq!(rank_of(&leaders, author_of(&raw, 7)), Some(4));
        assert_eq!(rank_of(&leaders, Some(99)), None);
        assert_eq!(rank_of(&leaders, None), None);
    }

    #[test]
    fn merge_keeps_used_first_without_repeats() {
        let used = vec![top(1, None), top(2, Some(3))];
        let authored = vec![top(9, Some(5)), top(2, Some(3)), top(8, Some(1))];
        let ids: Vec<u32> = merge(used, authored).iter().map(|b| b.build.id).collect();
        // A 2 já estava entre as usadas; as publicadas seguem pelo lugar do autor.
        assert_eq!(ids, vec![1, 2, 8, 9]);
        let many: Vec<TopBuild> = (1..=10).map(|i| top(i, None)).collect();
        assert_eq!(merge(many, vec![top(99, Some(1))]).len(), SHOW);
    }

    #[test]
    fn source_and_region_names() {
        assert_eq!(
            serde_json::to_string(&TopSource::Leaders).unwrap(),
            "\"leaders\""
        );
        let r: Region = serde_json::from_str("\"north_america\"").unwrap();
        assert_eq!(r.path(), "NAmerica");
        assert_eq!(Region::default().path(), "Europe");
    }
}
