//! Builds (F2): itens por fase com WR, escolha e WPA, ordem de habilidades, builds da comunidade e o
//! código para "Colar build" no jogo (`build_code.rs`).
//!
//! Tudo vem do deadlock-api (cache e ritmo do `Dapi::get`). Por herói são quatro consultas de estatística,
//! cada uma de uma vez (os minutos de compra vêm em `bucket=game_time_min` e são somados por fase aqui),
//! mais os assets (heróis e itens, 24 h).

use crate::app::Shared;
use crate::build_code::{self, Item as CodeItem, ModCategory};
use crate::dapi::{Dapi, Error, GameMode, Scope, Ttl, query, stats_query};
use crate::i18n::Lang;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};
use tauri::State;

/// Fases da partida pelo minuto da compra: início 0–10, meio 10–20, fim 20+. Alinhadas com as faixas de
/// 10 minutos do WPA (`item-wpa-stats` compara compras na mesma faixa).
pub const PHASES: [(&str, u32, Option<u32>); 3] = [
    ("early", 0, Some(10)),
    ("mid", 10, Some(20)),
    ("late", 20, None),
];
/// No Street Brawl as partidas duram ~15 min (quase nenhuma compra depois dos 20): início 0–5, meio
/// 5–10, fim 10+.
pub const BRAWL_PHASES: [(&str, u32, Option<u32>); 3] = [
    ("early", 0, Some(5)),
    ("mid", 5, Some(10)),
    ("late", 10, None),
];

fn phase_table(mode: GameMode) -> &'static [(&'static str, u32, Option<u32>); 3] {
    match mode {
        GameMode::Normal => &PHASES,
        GameMode::StreetBrawl => &BRAWL_PHASES,
    }
}

/// Item com menos compras que isto (na fase) não aparece: amostra pequena demais.
const MIN_MATCHES: u64 = 50;
/// Nem com escolha abaixo disto (% das partidas do herói).
const MIN_PICK: f64 = 1.0;
/// Para entrar na build sugerida, o item precisa ser comprado em ao menos esta fração das partidas.
const CORE_PICK: f64 = 10.0;
/// Itens por fase na build sugerida (3 fases × 4 = 12, os espaços da loja).
const CORE_PER_PHASE: usize = 4;
/// Ativos no núcleo da build (o jogo tem 4 teclas de ativo).
const MAX_ACTIVES: usize = 4;
/// Itens da categoria opcional "Situacional".
const SITUATIONAL: usize = 4;
/// O WPA aceita no máximo 62 dias.
const WPA_MAX_DAYS: u32 = 62;
/// Builds da comunidade mostradas.
const COMMUNITY: usize = 10;
/// Nome de build da comunidade na janela (texto de usuário: cortado).
const NAME_MAX: usize = 60;

// ---------------------------------------------------------------- assets

/// Item da loja (`/v1/assets/items`, só os upgrades compráveis).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShopItem {
    pub id: u32,
    pub name: String,
    pub image: Option<String>,
    pub cost: u32,
    /// `weapon`, `vitality` ou `spirit`.
    pub slot: String,
    pub tier: u8,
    pub active: bool,
}

/// Habilidade de herói (nome e ícone do jogo).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ability {
    pub id: u32,
    pub name: String,
    pub image: Option<String>,
}

struct Assets {
    lang: &'static str,
    at: Instant,
    shop: Arc<Vec<ShopItem>>,
    /// Habilidades pelo nome interno (`ability_incendiary_projectile`).
    abilities: Arc<HashMap<String, Ability>>,
}

/// O JSON de itens tem uns 6 MB: lido do cache de disco uma vez por hora e idioma, não a cada tela.
static ASSETS: Mutex<Option<Assets>> = Mutex::new(None);
const ASSETS_MEMO: Duration = Duration::from_secs(3600);

fn img(v: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|k| v[*k].as_str().map(String::from))
}

fn parse_items(raw: &[Value]) -> (Vec<ShopItem>, HashMap<String, Ability>) {
    let mut shop = Vec::new();
    let mut abilities = HashMap::new();
    for v in raw {
        let Some(id) = v["id"].as_u64().and_then(|i| u32::try_from(i).ok()) else {
            continue;
        };
        let name = v["name"].as_str().unwrap_or_default().to_string();
        match v["type"].as_str() {
            Some("upgrade")
                if v["shopable"].as_bool() == Some(true)
                    && v["disabled"].as_bool() != Some(true) =>
            {
                let slot = v["item_slot_type"].as_str().unwrap_or_default();
                if !matches!(slot, "weapon" | "vitality" | "spirit") || name.is_empty() {
                    continue;
                }
                shop.push(ShopItem {
                    id,
                    name,
                    image: img(v, &["shop_image_webp", "shop_image", "image_webp", "image"]),
                    cost: v["cost"].as_u64().unwrap_or(0) as u32,
                    slot: slot.to_string(),
                    tier: v["item_tier"].as_u64().unwrap_or(0) as u8,
                    active: v["is_active_item"].as_bool().unwrap_or(false),
                });
            }
            Some("ability") => {
                if let Some(class) = v["class_name"].as_str() {
                    abilities.insert(
                        class.to_string(),
                        Ability {
                            id,
                            name,
                            image: img(v, &["image_webp", "image"]),
                        },
                    );
                }
            }
            _ => {}
        }
    }
    shop.sort_by(|a, b| {
        (&a.slot, a.tier, a.cost, &a.name).cmp(&(&b.slot, b.tier, b.cost, &b.name))
    });
    (shop, abilities)
}

impl Dapi {
    /// Itens da loja e habilidades, no idioma pedido (`steam::assets_language`).
    pub(crate) async fn build_assets(
        &self,
        language: &'static str,
    ) -> Result<(Arc<Vec<ShopItem>>, Arc<HashMap<String, Ability>>), Error> {
        {
            let memo = ASSETS.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(a) = memo.as_ref()
                && a.lang == language
                && a.at.elapsed() < ASSETS_MEMO
            {
                return Ok((a.shop.clone(), a.abilities.clone()));
            }
        }
        let raw: Vec<Value> = self
            .get(
                &query("/v1/assets/items", &[("language", language)]),
                Ttl::Assets,
            )
            .await?;
        let (shop, abilities) = parse_items(&raw);
        let (shop, abilities) = (Arc::new(shop), Arc::new(abilities));
        *ASSETS.lock().unwrap_or_else(|e| e.into_inner()) = Some(Assets {
            lang: language,
            at: Instant::now(),
            shop: shop.clone(),
            abilities: abilities.clone(),
        });
        Ok((shop, abilities))
    }

    /// Heróis como vêm do deadlock-api (a mesma URL de `Dapi::heroes`, então o mesmo cache).
    async fn heroes_raw(&self, language: &str) -> Result<Vec<Value>, Error> {
        self.get(
            &query(
                "/v1/assets/heroes",
                &[("language", language), ("only_active", "true")],
            ),
            Ttl::Assets,
        )
        .await
    }

    async fn item_stats(&self, hero: u32, f: &Filter) -> Result<Vec<ItemStatRow>, Error> {
        let hero = hero.to_string();
        self.get(
            &stats_query(
                "/v1/analytics/item-stats",
                &[("hero_id", &hero)],
                day_floor_ago(f.days),
                f.scope(),
                &[("bucket", "game_time_min")],
            ),
            Ttl::Stats,
        )
        .await
    }

    /// WPA por item (endpoint experimental): em faixas de 10 minutos de compra. Não tem `game_mode`
    /// (é só do modo normal): no Street Brawl nem é pedido (`hero_builds`).
    async fn item_wpa(&self, hero: u32, f: &Filter) -> Result<Vec<WpaRow>, Error> {
        let hero = hero.to_string();
        self.get(
            &stats_query(
                "/v1/analytics/item-wpa-stats",
                &[("hero_ids", &hero)],
                day_floor_ago(f.days.min(WPA_MAX_DAYS)),
                Scope::normal(f.badge),
                &[("bucket", "game_time_min")],
            ),
            Ttl::Stats,
        )
        .await
    }

    async fn ability_orders(&self, hero: u32, f: &Filter) -> Result<Vec<AbilityRow>, Error> {
        let hero = hero.to_string();
        self.get(
            &stats_query(
                "/v1/analytics/ability-order-stats",
                &[("hero_id", &hero)],
                day_floor_ago(f.days),
                f.scope(),
                &[],
            ),
            Ttl::Stats,
        )
        .await
    }

    /// Builds mais favoritadas na semana (só a última versão de cada uma).
    async fn community_builds(&self, hero: u32) -> Result<Vec<Value>, Error> {
        let limit = COMMUNITY.to_string();
        self.get(
            &query(
                "/v1/builds",
                &[
                    ("hero_id", &hero.to_string()),
                    ("sort_by", "weekly_favorites"),
                    ("only_latest", "true"),
                    ("limit", &limit),
                ],
            ),
            Ttl::Stats,
        )
        .await
    }
}

/// Filtro das estatísticas (configurações: elo pela média do lobby, período e modo).
#[derive(Debug, Clone, Copy)]
pub struct Filter {
    pub badge: crate::dapi::Badge,
    pub days: u32,
    pub mode: GameMode,
}

impl Filter {
    fn scope(&self) -> Scope {
        Scope {
            badge: self.badge,
            mode: self.mode,
        }
    }
}

/// Início do dia (UTC) de `days` dias atrás: a URL fica igual o dia todo e o cache acerta.
fn day_floor_ago(days: u32) -> u64 {
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    (now / 86_400).saturating_sub(u64::from(days)) * 86_400
}

// ---------------------------------------------------------------- respostas do deadlock-api

#[derive(Debug, Clone, Deserialize)]
struct ItemStatRow {
    item_id: u32,
    bucket: u32,
    wins: u64,
    matches: u64,
    #[serde(default)]
    avg_buy_time_s: f64,
}

#[derive(Debug, Clone, Deserialize)]
struct WpaRow {
    item_id: u32,
    bucket: u32,
    wpa: f64,
    wpa_low: f64,
    wpa_high: f64,
    standard_error: f64,
    purchases: u64,
}

#[derive(Debug, Clone, Deserialize)]
struct AbilityRow {
    abilities: Vec<u32>,
    wins: u64,
    matches: u64,
}

#[derive(Debug, Clone, Deserialize)]
struct BuildRow {
    hero_build: BuildHero,
    num_favorites: Option<u64>,
    num_weekly_favorites: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
struct BuildHero {
    hero_id: u32,
    hero_build_id: u32,
    name: String,
    description: Option<String>,
    #[serde(default)]
    version: u32,
    last_updated_timestamp: Option<i64>,
    #[serde(default)]
    tags: Vec<u32>,
    details: BuildDetails,
}

#[derive(Debug, Clone, Deserialize)]
struct BuildDetails {
    #[serde(default)]
    mod_categories: Vec<BuildCategory>,
    ability_order: Option<BuildAbilityOrder>,
}

#[derive(Debug, Clone, Deserialize)]
struct BuildCategory {
    #[serde(default)]
    name: String,
    description: Option<String>,
    width: Option<f32>,
    height: Option<f32>,
    optional: Option<bool>,
    mods: Option<Vec<BuildMod>>,
}

#[derive(Debug, Clone, Deserialize)]
struct BuildMod {
    ability_id: u32,
    annotation: Option<String>,
    required_flex_slots: Option<u32>,
    sell_priority: Option<u32>,
    imbue_target_ability_id: Option<u32>,
}

#[derive(Debug, Clone, Deserialize)]
struct BuildAbilityOrder {
    currency_changes: Option<Vec<BuildCurrencyChange>>,
}

#[derive(Debug, Clone, Deserialize)]
struct BuildCurrencyChange {
    ability_id: u32,
    currency_type: i32,
    delta: i32,
    annotation: Option<String>,
}

// ---------------------------------------------------------------- o que vai para a janela

/// WPA de um item numa fase, em pontos percentuais.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Wpa {
    pub value: f64,
    pub low: f64,
    pub high: f64,
    pub purchases: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemRow {
    pub id: u32,
    pub wins: u64,
    pub matches: u64,
    /// Win rate, 0–100.
    pub wr: f64,
    /// Escolha: % das partidas do herói (no filtro) com a compra nesta fase.
    pub pick: f64,
    pub avg_buy_s: f64,
    pub wpa: Option<Wpa>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Phase {
    pub key: &'static str,
    pub from_min: u32,
    pub to_min: Option<u32>,
    pub items: Vec<ItemRow>,
}

/// Uma ordem de pontos de habilidade (um id por ponto, destravar incluído).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AbilityPath {
    pub abilities: Vec<u32>,
    pub wins: u64,
    pub matches: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AbilityOrders {
    /// A ordem mais seguida, passo a passo.
    pub common: Option<AbilityPath>,
    /// A ordem completa de maior WR (entre as com amostra boa).
    pub best: Option<AbilityPath>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Metric {
    Wr,
    Wpa,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestedItem {
    pub id: u32,
    pub annotation: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestedCategory {
    /// `early`, `mid`, `late` ou `situational`.
    pub key: &'static str,
    /// Nome que vai para o jogo, com a estatística ("Início · WR 54,1%").
    pub name: String,
    pub optional: bool,
    pub items: Vec<SuggestedItem>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggested {
    pub metric: Metric,
    pub name: String,
    pub categories: Vec<SuggestedCategory>,
    pub abilities: Vec<u32>,
    /// Código `KLUv…`; `None` se a build ficou vazia ou grande demais.
    pub code: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommunityBuild {
    pub id: u32,
    pub version: u32,
    /// Nome dado pelo autor (texto de usuário, cortado; a janela não interpreta).
    pub name: String,
    pub weekly_favorites: u64,
    pub favorites: u64,
    pub updated: Option<i64>,
    /// Primeiros itens dos blocos obrigatórios, para a prévia.
    pub items: Vec<u32>,
    pub code: Option<String>,
    /// Blocos e ordem de habilidades, para salvar como "Minha build" (`my_builds.rs`); não vai para a janela.
    #[serde(skip)]
    pub source: CommunitySource,
}

/// O que uma build da comunidade tem de itens (por bloco: opcional e ids) e de habilidades (um id por ponto).
#[derive(Debug, Clone, Default)]
pub struct CommunitySource {
    pub categories: Vec<(bool, Vec<u32>)>,
    pub abilities: Vec<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeroBuilds {
    pub hero_id: u32,
    /// Partidas do herói no filtro (base da escolha).
    pub matches: u64,
    pub tier: u8,
    pub days: u32,
    pub phases: Vec<Phase>,
    /// O WPA (experimental) respondeu.
    pub wpa: bool,
    pub abilities: Vec<Ability>,
    pub ability_orders: AbilityOrders,
    pub suggested: Vec<Suggested>,
    pub community: Vec<CommunityBuild>,
    /// As builds da comunidade responderam.
    pub community_ok: bool,
    /// Modo das estatísticas (no Street Brawl não há elo nem WPA).
    pub mode: GameMode,
}

// ---------------------------------------------------------------- cálculo

fn phase_of(table: &[(&str, u32, Option<u32>)], minute: u32) -> usize {
    table
        .iter()
        .position(|(_, from, to)| minute >= *from && to.is_none_or(|t| minute < t))
        .unwrap_or(table.len() - 1)
}

/// [`phases_in`] com as fases do modo normal.
#[cfg(test)]
fn phases(
    stats: &[ItemStatRow],
    wpa: &[WpaRow],
    hero_matches: u64,
    shop: &HashMap<u32, &ShopItem>,
) -> Vec<Phase> {
    phases_in(&PHASES, stats, wpa, hero_matches, shop)
}

/// Junta os minutos de compra nas fases de `table`, com WR, escolha e WPA (combinado por variância
/// inversa quando a fase cobre mais de uma faixa de 10 minutos).
fn phases_in(
    table: &[(&'static str, u32, Option<u32>)],
    stats: &[ItemStatRow],
    wpa: &[WpaRow],
    hero_matches: u64,
    shop: &HashMap<u32, &ShopItem>,
) -> Vec<Phase> {
    #[derive(Default)]
    struct Acc {
        wins: u64,
        matches: u64,
        buy: f64,
        // Σ w·wpa, Σ w (w = 1/se²), compras.
        wpa_sum: f64,
        weight: f64,
        purchases: u64,
        one: Option<(f64, f64, f64)>,
        rows: u32,
    }
    let mut acc: Vec<HashMap<u32, Acc>> = table.iter().map(|_| HashMap::new()).collect();
    for r in stats.iter().filter(|r| shop.contains_key(&r.item_id)) {
        let a = acc[phase_of(table, r.bucket)].entry(r.item_id).or_default();
        a.wins += r.wins;
        a.matches += r.matches;
        a.buy += r.avg_buy_time_s * r.matches as f64;
    }
    for r in wpa.iter().filter(|r| shop.contains_key(&r.item_id)) {
        let a = acc[phase_of(table, r.bucket)].entry(r.item_id).or_default();
        let se = r.standard_error.max(1e-6);
        let w = 1.0 / (se * se);
        a.wpa_sum += w * r.wpa;
        a.weight += w;
        a.purchases += r.purchases;
        a.one = Some((r.wpa, r.wpa_low, r.wpa_high));
        a.rows += 1;
    }
    let base = hero_matches.max(1) as f64;
    table
        .iter()
        .zip(acc)
        .map(|(&(key, from_min, to_min), acc)| {
            let mut items: Vec<ItemRow> = acc
                .into_iter()
                .filter_map(|(id, a)| {
                    let pick = (100.0 * a.matches as f64 / base).min(100.0);
                    if a.matches < MIN_MATCHES || pick < MIN_PICK {
                        return None;
                    }
                    let wpa = (a.weight > 0.0).then(|| {
                        let value = a.wpa_sum / a.weight;
                        let (low, high) = match a.one {
                            Some((_, low, high)) if a.rows == 1 => (low, high),
                            // Mesma conta do deadlock-api: 95% + 0,35 pp de folga.
                            _ => {
                                let half = 1.96 / a.weight.sqrt() + 0.35;
                                (value - half, value + half)
                            }
                        };
                        Wpa {
                            value,
                            low,
                            high,
                            purchases: a.purchases,
                        }
                    });
                    Some(ItemRow {
                        id,
                        wins: a.wins,
                        matches: a.matches,
                        wr: 100.0 * a.wins as f64 / a.matches as f64,
                        pick,
                        avg_buy_s: a.buy / a.matches as f64,
                        wpa,
                    })
                })
                .collect();
            items.sort_by(|a, b| b.matches.cmp(&a.matches).then(a.id.cmp(&b.id)));
            Phase {
                key,
                from_min,
                to_min,
                items,
            }
        })
        .collect()
}

/// A ordem mais comum (a cada passo, a habilidade mais escolhida por quem seguiu até ali) e a
/// completa de maior WR com amostra boa.
fn ability_orders(rows: &[AbilityRow], signature: &[u32]) -> AbilityOrders {
    let rows: Vec<&AbilityRow> = rows
        .iter()
        .filter(|r| {
            !r.abilities.is_empty()
                && (signature.is_empty() || r.abilities.iter().all(|a| signature.contains(a)))
        })
        .collect();
    let mut path = Vec::new();
    let mut pool = rows.clone();
    loop {
        let mut next: HashMap<u32, u64> = HashMap::new();
        for r in &pool {
            if let Some(&a) = r.abilities.get(path.len()) {
                *next.entry(a).or_default() += r.matches;
            }
        }
        let Some((&a, _)) = next
            .iter()
            .max_by_key(|(id, m)| (**m, std::cmp::Reverse(**id)))
        else {
            break;
        };
        path.push(a);
        pool.retain(|r| r.abilities.get(path.len() - 1) == Some(&a));
    }
    let common = (!path.is_empty()).then(|| AbilityPath {
        abilities: path,
        wins: pool.iter().map(|r| r.wins).sum(),
        matches: pool.iter().map(|r| r.matches).sum(),
    });
    let longest = rows.iter().map(|r| r.abilities.len()).max().unwrap_or(0);
    let total: u64 = rows.iter().map(|r| r.matches).sum();
    let min = (total / 100).max(30);
    let best = rows
        .iter()
        .filter(|r| r.abilities.len() + 1 >= longest && r.matches >= min)
        .max_by(|a, b| {
            let wr = |r: &AbilityRow| r.wins as f64 / r.matches.max(1) as f64;
            wr(a).total_cmp(&wr(b))
        })
        .map(|r| AbilityPath {
            abilities: r.abilities.clone(),
            wins: r.wins,
            matches: r.matches,
        });
    AbilityOrders { common, best }
}

fn score(r: &ItemRow, metric: Metric) -> Option<f64> {
    match metric {
        Metric::Wr => Some(r.wr),
        Metric::Wpa => r.wpa.map(|w| w.value),
    }
}

/// Itens escolhidos por categoria (ainda sem texto): 4 por fase entre os comprados em ≥ 10% das
/// partidas, os melhores pela métrica, sem repetir item e com no máximo 4 ativos; na ordem média de
/// compra. Depois, até 4 situacionais (opcionais) do meio e do fim.
fn pick_items<'a>(
    phases: &'a [Phase],
    shop: &HashMap<u32, &ShopItem>,
    metric: Metric,
) -> Vec<(&'static str, bool, Vec<&'a ItemRow>)> {
    let mut used = HashSet::new();
    let mut actives = 0;
    let mut out = Vec::new();
    let ranked = |p: &'a Phase, min_pick: f64| {
        let mut c: Vec<&ItemRow> = p
            .items
            .iter()
            .filter(|r| r.pick >= min_pick && score(r, metric).is_some())
            .collect();
        c.sort_by(|a, b| {
            score(b, metric)
                .unwrap_or(0.0)
                .total_cmp(&score(a, metric).unwrap_or(0.0))
        });
        c
    };
    for p in phases {
        let mut chosen: Vec<&ItemRow> = Vec::new();
        let mut cands = ranked(p, CORE_PICK);
        if cands.len() < CORE_PER_PHASE {
            cands = ranked(p, MIN_PICK);
        }
        for r in cands {
            if chosen.len() == CORE_PER_PHASE || used.contains(&r.id) {
                continue;
            }
            let active = shop.get(&r.id).is_some_and(|i| i.active);
            if active && actives == MAX_ACTIVES {
                continue;
            }
            actives += usize::from(active);
            used.insert(r.id);
            chosen.push(r);
        }
        chosen.sort_by(|a, b| a.avg_buy_s.total_cmp(&b.avg_buy_s));
        if !chosen.is_empty() {
            out.push((p.key, false, chosen));
        }
    }
    let mut extra: Vec<&ItemRow> = phases
        .iter()
        .skip(1)
        .flat_map(|p| ranked(p, CORE_PICK / 2.0))
        .filter(|r| !used.contains(&r.id))
        .collect();
    extra.sort_by(|a, b| {
        score(b, metric)
            .unwrap_or(0.0)
            .total_cmp(&score(a, metric).unwrap_or(0.0))
    });
    let mut situational = Vec::new();
    for r in extra {
        if situational.len() < SITUATIONAL && used.insert(r.id) {
            situational.push(r);
        }
    }
    if !situational.is_empty() {
        out.push(("situational", true, situational));
    }
    out
}

/// "+1,2" / "-0,4" no idioma.
fn signed(lang: &Lang, x: f64) -> String {
    format!("{x:+.1}").replace('.', &lang.t("fmt.decimal"))
}

/// Textos de uma build (no idioma da janela).
struct Texts<'a> {
    lang: &'a Lang,
    hero: &'a str,
    tier: &'a str,
    mode: GameMode,
}

fn suggest(
    phases: &[Phase],
    shop: &HashMap<u32, &ShopItem>,
    hero_id: u32,
    abilities: &[u32],
    metric: Metric,
    tx: &Texts,
) -> Suggested {
    let lang = tx.lang;
    let metric_name = match metric {
        Metric::Wr => "WR",
        Metric::Wpa => "WPA",
    };
    let categories: Vec<SuggestedCategory> = pick_items(phases, shop, metric)
        .into_iter()
        .map(|(key, optional, rows)| {
            let phase = lang.t(&format!("builds.{key}"));
            let name = match metric {
                Metric::Wr => {
                    let (w, m) = rows
                        .iter()
                        .fold((0, 0), |(w, m), r| (w + r.wins, m + r.matches));
                    let wr = lang.pct(100.0 * w as f64 / m.max(1) as f64);
                    lang.tf("builds.categoryWr", &[("phase", &phase), ("wr", &wr)])
                }
                Metric::Wpa => {
                    let (s, n) = rows
                        .iter()
                        .filter_map(|r| r.wpa)
                        .fold((0.0, 0), |(s, n), w| {
                            (s + w.value * w.purchases as f64, n + w.purchases)
                        });
                    let wpa = signed(lang, s / n.max(1) as f64);
                    lang.tf("builds.categoryWpa", &[("phase", &phase), ("wpa", &wpa)])
                }
            };
            let items = rows
                .iter()
                .map(|r| {
                    let pick = lang.pct(r.pick);
                    let annotation = match (metric, r.wpa) {
                        (Metric::Wpa, Some(w)) => lang.tf(
                            "builds.annotationWpa",
                            &[("wpa", &signed(lang, w.value)), ("pick", &pick)],
                        ),
                        _ => lang.tf(
                            "builds.annotationWr",
                            &[("wr", &lang.pct(r.wr)), ("pick", &pick)],
                        ),
                    };
                    SuggestedItem {
                        id: r.id,
                        annotation,
                    }
                })
                .collect();
            SuggestedCategory {
                key,
                name,
                optional,
                items,
            }
        })
        .collect();
    let (label, description) = match tx.mode {
        GameMode::Normal => (
            metric_name.to_string(),
            lang.tf(
                "builds.buildDescription",
                &[("metric", &metric_name), ("tier", &tx.tier)],
            ),
        ),
        // Sem elo; o nome diz o modo, para a build não se confundir com a do normal no jogo.
        GameMode::StreetBrawl => (
            format!("{metric_name}, Street Brawl"),
            lang.tf("mode.buildDescription", &[("metric", &metric_name)]),
        ),
    };
    let name = lang.tf(
        "builds.buildName",
        &[("hero", &tx.hero), ("metric", &label)],
    );
    let code = (!categories.is_empty())
        .then(|| {
            let cats: Vec<ModCategory> = categories
                .iter()
                .map(|c| {
                    let items: Vec<CodeItem> = c
                        .items
                        .iter()
                        .map(|i| CodeItem {
                            id: i.id,
                            annotation: Some(&i.annotation),
                        })
                        .collect();
                    ModCategory::new(&c.name, &items, c.optional)
                })
                .collect();
            let msg = build_code::HeroBuild::new(
                hero_id,
                &name,
                &description,
                cats,
                Some(build_code::ability_order(abilities)),
            );
            build_code::encode(&msg).ok()
        })
        .flatten();
    Suggested {
        metric,
        name,
        categories,
        abilities: abilities.to_vec(),
        code,
    }
}

/// Corta no limite de caracteres (não de bytes), com reticências.
fn truncate(s: &str, max: usize) -> String {
    let s = s.trim();
    match s.char_indices().nth(max) {
        Some((i, _)) => format!("{}…", s[..i].trim_end()),
        None => s.to_string(),
    }
}

/// Código de uma build da comunidade, como o jogo copiaria (sem o autor). Se passar do tamanho, sai
/// sem a descrição e, se ainda assim passar, sem as anotações.
fn community_code(b: &BuildHero) -> Option<String> {
    let make = |description: bool, notes: bool| {
        let details = build_code::Details {
            mod_categories: b
                .details
                .mod_categories
                .iter()
                .map(|c| build_code::ModCategory {
                    mods: c
                        .mods
                        .iter()
                        .flatten()
                        .map(|m| build_code::ModEntry {
                            ability_id: Some(m.ability_id),
                            annotation: m.annotation.clone().filter(|_| notes),
                            required_flex_slots: m.required_flex_slots,
                            sell_priority: m.sell_priority,
                            imbue_target_ability_id: m.imbue_target_ability_id,
                        })
                        .collect(),
                    name: Some(c.name.clone()),
                    description: Some(c.description.clone().filter(|_| notes).unwrap_or_default()),
                    width: c.width,
                    height: c.height,
                    optional: c.optional.filter(|o| *o),
                })
                .collect(),
            ability_order: b
                .details
                .ability_order
                .as_ref()
                .map(|o| build_code::AbilityOrder {
                    currency_changes: o
                        .currency_changes
                        .iter()
                        .flatten()
                        .map(|c| build_code::CurrencyChange {
                            ability_id: Some(c.ability_id),
                            currency_type: Some(c.currency_type),
                            delta: Some(c.delta),
                            annotation: c.annotation.clone().filter(|_| notes),
                        })
                        .collect(),
                }),
        };
        let msg = build_code::HeroBuild {
            hero_build_id: Some(b.hero_build_id.max(build_code::PASTE_BUILD_ID)),
            hero_id: Some(b.hero_id),
            name: Some(b.name.clone()),
            description: Some(
                b.description
                    .clone()
                    .filter(|_| description)
                    .unwrap_or_default(),
            ),
            language: Some(0),
            version: Some(0),
            details: Some(details),
            tags: b.tags.clone(),
            ..Default::default()
        };
        build_code::encode(&msg)
    };
    make(true, true)
        .or_else(|_| make(false, true))
        .or_else(|_| make(false, false))
        .ok()
}

/// Builds de uma resposta de `/v1/builds` no formato da janela (para as builds do alto elo, `top_builds.rs`).
pub(crate) fn community_from(raw: &[Value]) -> Vec<CommunityBuild> {
    community(raw)
}

fn community(raw: &[Value]) -> Vec<CommunityBuild> {
    raw.iter()
        .filter_map(|v| serde_json::from_value::<BuildRow>(v.clone()).ok())
        .take(COMMUNITY)
        .map(|r| {
            let b = &r.hero_build;
            let mut items = Vec::new();
            for c in b
                .details
                .mod_categories
                .iter()
                .filter(|c| c.optional != Some(true))
            {
                for m in c.mods.iter().flatten() {
                    if items.len() < 12 && !items.contains(&m.ability_id) {
                        items.push(m.ability_id);
                    }
                }
            }
            CommunityBuild {
                id: b.hero_build_id,
                version: b.version,
                name: truncate(&b.name, NAME_MAX),
                weekly_favorites: r.num_weekly_favorites.unwrap_or(0),
                favorites: r.num_favorites.unwrap_or(0),
                updated: b.last_updated_timestamp,
                items,
                code: community_code(b),
                source: CommunitySource {
                    categories: b
                        .details
                        .mod_categories
                        .iter()
                        .map(|c| {
                            let ids = c.mods.iter().flatten().map(|m| m.ability_id).collect();
                            (c.optional == Some(true), ids)
                        })
                        .collect(),
                    // Um id por ponto gasto (destravar incluído), como a ordem das sugeridas.
                    abilities: b
                        .details
                        .ability_order
                        .iter()
                        .flat_map(|o| o.currency_changes.iter().flatten())
                        .filter(|c| c.delta < 0)
                        .map(|c| c.ability_id)
                        .collect(),
                },
            }
        })
        .collect()
}

/// Nome do elo (`/v1/assets/ranks`) do tier, ou o número.
async fn tier_name(dapi: &Dapi, language: &str, tier: u8) -> String {
    dapi.ranks(language)
        .await
        .ok()
        .and_then(|v| {
            v.as_array()?
                .iter()
                .find(|r| r["tier"].as_u64() == Some(u64::from(tier)))?["name"]
                .as_str()
                .map(String::from)
        })
        .unwrap_or_else(|| tier.to_string())
}

/// Tudo da tela do herói. WPA, habilidades e builds da comunidade são opcionais: se falharem, a tela
/// mostra o resto.
pub async fn hero_builds(
    dapi: &Dapi,
    language: &'static str,
    lang: &Lang,
    hero_id: u32,
    tier: u8,
    days: u32,
) -> Result<HeroBuilds, Error> {
    hero_builds_in(dapi, language, lang, hero_id, tier, days, GameMode::Normal).await
}

/// [`hero_builds`] no modo `mode`. No Street Brawl: sem elo, sem WPA (o `item-wpa-stats` não tem
/// `game_mode`) e com fases mais curtas ([`BRAWL_PHASES`]).
pub async fn hero_builds_in(
    dapi: &Dapi,
    language: &'static str,
    lang: &Lang,
    hero_id: u32,
    tier: u8,
    days: u32,
    mode: GameMode,
) -> Result<HeroBuilds, Error> {
    let scope = Scope::new(tier, mode);
    let f = Filter {
        badge: scope.badge,
        days,
        mode,
    };
    let (shop, abilities_by_class) = dapi.build_assets(language).await?;
    let heroes = dapi.heroes_raw(language).await?;
    let hero = heroes
        .iter()
        .find(|h| h["id"].as_u64() == Some(u64::from(hero_id)))
        .ok_or(Error::NotFound)?;
    let hero_name = hero["name"].as_str().unwrap_or_default().to_string();
    let abilities: Vec<Ability> = (1..=4)
        .filter_map(|i| hero["items"][format!("signature{i}")].as_str())
        .filter_map(|class| abilities_by_class.get(class).cloned())
        .collect();
    let signature: Vec<u32> = abilities.iter().map(|a| a.id).collect();

    let hero_matches = dapi
        .hero_stats_in(scope, days)
        .await?
        .iter()
        .find(|r| r.hero_id == hero_id)
        .map_or(0, |r| r.matches);
    let stats = dapi.item_stats(hero_id, &f).await?;
    // O WPA só existe para o modo normal: no Street Brawl, nem pede (números do normal enganariam).
    let wpa = match mode {
        GameMode::Normal => dapi.item_wpa(hero_id, &f).await.ok(),
        GameMode::StreetBrawl => None,
    };
    let wpa_ok = wpa.is_some();
    let wpa = wpa.unwrap_or_default();
    let orders = dapi.ability_orders(hero_id, &f).await.unwrap_or_default();
    let (community_raw, community_ok) = match dapi.community_builds(hero_id).await {
        Ok(v) => (v, true),
        Err(_) => (Vec::new(), false),
    };

    let by_id: HashMap<u32, &ShopItem> = shop.iter().map(|i| (i.id, i)).collect();
    // Sem a linha do herói (filtro estreito demais), a escolha usa o item mais comprado como base.
    let hero_matches = if hero_matches > 0 {
        hero_matches
    } else {
        stats.iter().map(|r| r.matches).max().unwrap_or(0)
    };
    let phases = phases_in(phase_table(mode), &stats, &wpa, hero_matches, &by_id);
    let ability_orders = ability_orders(&orders, &signature);
    let order: Vec<u32> = ability_orders
        .common
        .as_ref()
        .map(|p| p.abilities.clone())
        .unwrap_or_default();
    let tier_label = match mode {
        GameMode::Normal => tier_name(dapi, language, tier).await,
        GameMode::StreetBrawl => String::new(),
    };
    let tx = Texts {
        lang,
        hero: &hero_name,
        tier: &tier_label,
        mode,
    };
    let mut suggested = vec![suggest(&phases, &by_id, hero_id, &order, Metric::Wr, &tx)];
    if wpa_ok {
        suggested.push(suggest(&phases, &by_id, hero_id, &order, Metric::Wpa, &tx));
    }
    Ok(HeroBuilds {
        hero_id,
        matches: hero_matches,
        tier,
        days,
        phases,
        wpa: wpa_ok,
        abilities,
        ability_orders,
        suggested,
        community: community(&community_raw),
        community_ok,
        mode,
    })
}

/// A última tela de herói calculada (herói, elo, período, modo e idioma), por alguns minutos: "Minhas builds"
/// (`my_builds.rs`) compara com ela a cada edição sem refazer a conta.
static LAST: Mutex<Option<(String, Instant, Arc<HeroBuilds>)>> = Mutex::new(None);
const LAST_MEMO: Duration = Duration::from_secs(600);

/// [`hero_builds_in`] no elo, período, modo e idioma das configurações, com a última guardada.
pub async fn hero_builds_cached(shared: &Shared, hero_id: u32) -> Result<Arc<HeroBuilds>, Error> {
    let (tier, days, mode) = {
        let s = shared.settings.lock().await;
        (s.rank_tier, s.days, s.game_mode)
    };
    let lang = Lang::current();
    let key = format!("{hero_id}:{tier}:{days}:{mode:?}:{}", lang.locale);
    {
        let last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((k, at, data)) = last.as_ref()
            && *k == key
            && at.elapsed() < LAST_MEMO
        {
            return Ok(data.clone());
        }
    }
    let language = shared.assets_language();
    let data =
        Arc::new(hero_builds_in(&shared.dapi, language, &lang, hero_id, tier, days, mode).await?);
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some((key, Instant::now(), data.clone()));
    Ok(data)
}

// ---------------------------------------------------------------- comandos

#[tauri::command]
pub async fn get_shop_items(shared: State<'_, Arc<Shared>>) -> Result<Vec<ShopItem>, String> {
    let lang = shared.assets_language();
    let (shop, _) = shared
        .dapi
        .build_assets(lang)
        .await
        .map_err(|e| e.to_string())?;
    Ok(shop.as_ref().clone())
}

#[tauri::command]
pub async fn get_hero_builds(
    shared: State<'_, Arc<Shared>>,
    hero_id: u32,
) -> Result<HeroBuilds, String> {
    hero_builds_cached(&shared, hero_id)
        .await
        .map(|d| d.as_ref().clone())
        .map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- terminal

/// `cargo run -- --build-code <id ou nome do herói> [wr|wpa] [brawl]`: mostra a build sugerida e o
/// código, para testar o "Colar build" no jogo. Elo e período padrão das configurações (tier 6+, 14
/// dias); com `brawl`, do Street Brawl (sem elo).
pub async fn cli(args: &[String]) {
    let Some(who) = args.first() else {
        println!("uso: --build-code <id ou nome do herói> [wr|wpa] [brawl]");
        return;
    };
    let has = |a: &str| args[1..].iter().any(|x| x == a);
    let metric = if has("wr") { Metric::Wr } else { Metric::Wpa };
    let mode = if has("brawl") {
        GameMode::StreetBrawl
    } else {
        GameMode::Normal
    };
    let st = crate::steam::read();
    let locale = st
        .language
        .as_deref()
        .and_then(crate::steam::locale_of)
        .unwrap_or("pt_BR");
    let language = crate::steam::assets_language(locale);
    let lang = Lang::of(locale);
    let settings = crate::settings::Settings::default();
    let api = Dapi::new(std::env::temp_dir().join("deadlock-companion-diag"));
    let heroes = match api.heroes(language).await {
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
    let (tier, days) = (settings.rank_tier, settings.days);
    let data = match hero_builds_in(&api, language, &lang, hero.id, tier, days, mode).await {
        Ok(d) => d,
        Err(e) => return println!("Erro: {e}"),
    };
    let scope = match mode {
        GameMode::Normal => format!("tier {tier}+ (elo médio da partida)"),
        GameMode::StreetBrawl => "Street Brawl (sem elo)".into(),
    };
    let (shop, _) = api.build_assets(language).await.unwrap_or_default();
    let item_name = |id: u32| {
        shop.iter()
            .find(|i| i.id == id)
            .map_or_else(|| id.to_string(), |i| i.name.clone())
    };
    let ability_name = |id: u32| {
        data.abilities
            .iter()
            .find(|a| a.id == id)
            .map_or_else(|| id.to_string(), |a| a.name.clone())
    };
    println!(
        "{} (id {}) · {scope} · {days} dias · {} partidas · WPA {}",
        hero.name,
        hero.id,
        data.matches,
        if data.wpa { "ok" } else { "indisponível" }
    );
    let Some(s) = data
        .suggested
        .iter()
        .find(|s| s.metric == metric)
        .or(data.suggested.first())
    else {
        return println!("Sem dados.");
    };
    println!("\n{}", s.name);
    for c in &s.categories {
        let opt = if c.optional { " (opcional)" } else { "" };
        println!("  [{}]{opt}", c.name);
        for i in &c.items {
            println!("    {:<28} {}", item_name(i.id), i.annotation);
        }
    }
    if !s.abilities.is_empty() {
        let names: Vec<String> = s.abilities.iter().map(|&a| ability_name(a)).collect();
        println!("  Habilidades: {}", names.join(" → "));
    }
    match &s.code {
        Some(code) => println!(
            "\nCódigo ({} caracteres). No jogo: Build Browser → Criar/Editar → Opções da build → Colar build.\n\
             (Ainda não conferido no jogo.)\n\n{code}",
            code.len()
        ),
        None => println!("\nSem código (build vazia ou grande demais)."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shop() -> Vec<ShopItem> {
        (1..=12)
            .map(|i| ShopItem {
                id: i,
                name: format!("Item {i}"),
                image: None,
                cost: 800 * i,
                slot: ["weapon", "vitality", "spirit"][i as usize % 3].into(),
                tier: 1,
                active: i >= 9,
            })
            .collect()
    }

    fn stat(item: u32, minute: u32, wins: u64, matches: u64) -> ItemStatRow {
        ItemStatRow {
            item_id: item,
            bucket: minute,
            wins,
            matches,
            avg_buy_time_s: f64::from(minute * 60 + item),
        }
    }

    fn wpa(item: u32, minute: u32, wpa: f64, se: f64) -> WpaRow {
        WpaRow {
            item_id: item,
            bucket: minute,
            wpa,
            wpa_low: wpa - 2.0 * se,
            wpa_high: wpa + 2.0 * se,
            standard_error: se,
            purchases: 500,
        }
    }

    #[test]
    fn phases_sum_minutes_and_hide_small_samples() {
        let shop = shop();
        let by_id: HashMap<u32, &ShopItem> = shop.iter().map(|i| (i.id, i)).collect();
        let stats = vec![
            stat(1, 2, 300, 600),
            stat(1, 8, 100, 400),
            stat(2, 12, 60, 100),
            stat(3, 30, 10, 20),   // amostra pequena
            stat(99, 5, 500, 900), // não é item da loja
        ];
        let w = vec![
            wpa(2, 10, 1.0, 1.0),
            wpa(4, 20, 2.0, 1.0),
            wpa(4, 30, 4.0, 1.0),
        ];
        let p = phases(&stats, &w, 2000, &by_id);
        assert_eq!(p.len(), 3);
        let early = &p[0].items;
        assert_eq!(early.len(), 1);
        assert_eq!(
            (early[0].id, early[0].wins, early[0].matches),
            (1, 400, 1000)
        );
        assert!((early[0].wr - 40.0).abs() < 1e-9);
        assert!((early[0].pick - 50.0).abs() < 1e-9);
        assert!(early[0].wpa.is_none());
        assert_eq!(p[1].items[0].wpa.unwrap().value, 1.0);
        // Item 4 só tem WPA (sem compras na estatística de WR): não aparece.
        assert!(p[2].items.is_empty());
    }

    #[test]
    fn wpa_buckets_combine_by_inverse_variance() {
        let shop = shop();
        let by_id: HashMap<u32, &ShopItem> = shop.iter().map(|i| (i.id, i)).collect();
        let stats = vec![stat(5, 20, 300, 600), stat(5, 30, 300, 600)];
        let w = vec![wpa(5, 20, 2.0, 1.0), wpa(5, 30, 5.0, 2.0)];
        let p = phases(&stats, &w, 2000, &by_id);
        let got = p[2].items[0].wpa.unwrap();
        // (2·1 + 5·0,25) / 1,25 = 2,6
        assert!((got.value - 2.6).abs() < 1e-9, "{got:?}");
        assert!(got.low < got.value && got.high > got.value);
        assert_eq!(got.purchases, 1000);
    }

    #[test]
    fn suggestion_takes_the_best_popular_items_once() {
        let shop = shop();
        let by_id: HashMap<u32, &ShopItem> = shop.iter().map(|i| (i.id, i)).collect();
        let mut stats = Vec::new();
        // Início: itens 1..=6, WR crescente; o 6 quase ninguém compra (fica de fora do núcleo).
        for i in 1..=6u32 {
            let m = if i == 6 { 30 } else { 400 };
            stats.push(stat(i, 5, u64::from(40 + i) * m / 100, m));
        }
        // Meio: o 5 de novo (já usado) e os ativos 9..=12.
        stats.push(stat(5, 15, 300, 400));
        for i in 9..=12u32 {
            stats.push(stat(i, 15, u64::from(50 + i) * 4, 400));
        }
        let p = phases(&stats, &[], 1000, &by_id);
        let cats = pick_items(&p, &by_id, Metric::Wr);
        let ids: Vec<(&str, Vec<u32>)> = cats
            .iter()
            .map(|(k, _, rows)| (*k, rows.iter().map(|r| r.id).collect()))
            .collect();
        // Início: os 4 melhores (2..=5), na ordem de compra; meio: os ativos, sem repetir o 5.
        assert_eq!(ids[0], ("early", vec![2, 3, 4, 5]));
        assert_eq!(ids[1].0, "mid");
        assert_eq!(ids[1].1.len(), 4);
        assert!(!ids[1].1.contains(&5));
        // Sem WPA, a build por WPA sai vazia.
        assert!(pick_items(&p, &by_id, Metric::Wpa).is_empty());
    }

    #[test]
    fn suggestion_names_carry_the_stats_and_encode() {
        let shop = shop();
        let by_id: HashMap<u32, &ShopItem> = shop.iter().map(|i| (i.id, i)).collect();
        let stats = vec![stat(1, 3, 270, 500), stat(2, 4, 230, 500)];
        let p = phases(&stats, &[], 1000, &by_id);
        let lang = Lang::of("pt_BR");
        let tx = Texts {
            lang: &lang,
            hero: "Infernus",
            tier: "Emissário",
            mode: GameMode::Normal,
        };
        let s = suggest(&p, &by_id, 1, &[7, 7, 8], Metric::Wr, &tx);
        assert_eq!(s.categories[0].name, "Início · WR 50,0%");
        assert_eq!(
            s.categories[0].items[0].annotation,
            "WR 54,0% · escolha 50,0%"
        );
        let back = build_code::decode(s.code.as_deref().unwrap()).unwrap();
        let cats = &back.details.as_ref().unwrap().mod_categories;
        assert_eq!(cats[0].name.as_deref(), Some("Início · WR 50,0%"));
        assert_eq!(cats[0].mods.len(), 2);
        let order = back.details.unwrap().ability_order.unwrap();
        assert_eq!(order.currency_changes.len(), 3);
        // Street Brawl: o modo no nome e na descrição, sem elo.
        let tx = Texts {
            mode: GameMode::StreetBrawl,
            tier: "",
            ..tx
        };
        let s = suggest(&p, &by_id, 1, &[7, 7, 8], Metric::Wr, &tx);
        assert!(s.name.contains("WR, Street Brawl"), "{}", s.name);
        let back = build_code::decode(s.code.as_deref().unwrap()).unwrap();
        let description = back.description.unwrap_or_default();
        assert!(description.contains("Street Brawl"), "{description}");
        assert!(!description.contains("+"), "{description}");
    }

    #[test]
    fn brawl_phases_are_shorter() {
        let shop = shop();
        let by_id: HashMap<u32, &ShopItem> = shop.iter().map(|i| (i.id, i)).collect();
        // Minutos 2, 8 e 12: início, meio e fim no Street Brawl; no normal, os três no início e meio.
        let stats = vec![
            stat(1, 2, 60, 100),
            stat(2, 8, 60, 100),
            stat(3, 12, 60, 100),
        ];
        let brawl = phases_in(phase_table(GameMode::StreetBrawl), &stats, &[], 300, &by_id);
        let ids = |p: &Phase| p.items.iter().map(|r| r.id).collect::<Vec<_>>();
        assert_eq!(
            brawl.iter().map(ids).collect::<Vec<_>>(),
            vec![vec![1], vec![2], vec![3]]
        );
        assert_eq!((brawl[2].from_min, brawl[2].to_min), (10, None));
        let normal = phases_in(phase_table(GameMode::Normal), &stats, &[], 300, &by_id);
        assert_eq!(normal[0].items.len(), 2);
        assert!(normal[2].items.is_empty());
    }

    #[test]
    fn ability_paths() {
        let row = |a: &[u32], wins, matches| AbilityRow {
            abilities: a.to_vec(),
            wins,
            matches,
        };
        let rows = vec![
            row(&[1, 1, 2, 2], 50, 100),
            row(&[1, 1, 2, 3], 70, 100),
            row(&[1, 2, 2, 3], 20, 150),
            row(&[2, 2, 1, 1], 10, 20),
            row(&[9, 9], 10, 500), // habilidade de outro herói
        ];
        let o = ability_orders(&rows, &[1, 2, 3, 4]);
        let common = o.common.unwrap();
        // 1 (350) → 1 (200, contra 150) → 2 → 2 ou 3 (empate: menor id).
        assert_eq!(common.abilities, vec![1, 1, 2, 2]);
        assert_eq!((common.wins, common.matches), (50, 100));
        let best = o.best.unwrap();
        assert_eq!(best.abilities, vec![1, 1, 2, 3]);
    }

    #[test]
    fn community_builds_are_trimmed_and_copyable() {
        let v = serde_json::json!([{
            "hero_build": {
                "hero_id": 1, "hero_build_id": 570657, "author_account_id": 1, "name": "x".repeat(80),
                "description": "d", "language": 8, "version": 7, "origin_build_id": 0, "tags": [47026193],
                "last_updated_timestamp": 1776648111,
                "details": {
                    "mod_categories": [
                        {"name": "A", "width": 300.0, "mods": [{"ability_id": 2829638276u32, "annotation": "n", "sell_priority": 0}]},
                        {"name": "B", "optional": true, "mods": [{"ability_id": 668299740}]}
                    ],
                    "ability_order": {"currency_changes": [{"ability_id": 1593133799, "currency_type": 2, "delta": -1}]}
                }
            },
            "num_weekly_favorites": 2982
        }, {"hero_build": {"broken": true}}]);
        let list = community(v.as_array().unwrap());
        assert_eq!(list.len(), 1);
        let b = &list[0];
        assert_eq!(b.name.chars().count(), NAME_MAX + 1);
        assert_eq!(b.items, vec![2829638276]);
        assert_eq!(b.weekly_favorites, 2982);
        assert_eq!(
            b.source.categories,
            vec![(false, vec![2829638276]), (true, vec![668299740])]
        );
        assert_eq!(b.source.abilities, vec![1593133799]);
        let msg = build_code::decode(b.code.as_deref().unwrap()).unwrap();
        assert_eq!(msg.author_account_id, None);
        assert_eq!(msg.hero_build_id, Some(570657));
        let d = msg.details.unwrap();
        assert_eq!(d.mod_categories.len(), 2);
        assert_eq!(d.mod_categories[1].optional, Some(true));
        assert_eq!(d.mod_categories[0].mods[0].annotation.as_deref(), Some("n"));
    }

    #[test]
    fn items_asset_keeps_only_shop_upgrades() {
        let raw = serde_json::json!([
            {"type": "upgrade", "id": 1548066885, "name": "Extended Magazine", "shopable": true, "cost": 800,
             "item_slot_type": "weapon", "item_tier": 1, "is_active_item": false, "shop_image_webp": "a.webp"},
            {"type": "upgrade", "id": 2, "name": "Velho", "shopable": false, "disabled": true, "item_slot_type": "weapon"},
            {"type": "ability", "id": 491391007, "class_name": "ability_incendiary_projectile", "name": "Napalm", "image_webp": "n.webp"},
            {"type": "weapon", "id": 3, "name": "Arma"}
        ]);
        let (shop, abilities) = parse_items(raw.as_array().unwrap());
        assert_eq!(shop.len(), 1);
        assert_eq!(shop[0].image.as_deref(), Some("a.webp"));
        assert_eq!(abilities["ability_incendiary_projectile"].id, 491391007);
    }

    #[test]
    fn truncates_by_chars() {
        assert_eq!(truncate("  abc  ", 5), "abc");
        assert_eq!(truncate("ПОДЖОГ ОЧКА", 6), "ПОДЖОГ…");
    }
}
