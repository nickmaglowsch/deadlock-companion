//! Minhas builds (F4): variações da build salvas por herói, editadas na janela, com a diferença de WR
//! de cada item para a build sugerida (o "padrão") e o mesmo código de "Colar build" (`build_code.rs`).
//!
//! - Ficam em `my-builds.json`, ao lado do `settings.json` (arquivo do próprio app): só ids de itens e
//!   habilidades, o nome dado pelo jogador e de onde a variação veio. Nada de outros jogadores.
//! - **Não** grava o `cached_hero_builds.kv3` do jogo (nível 2 do PLAN.md): o caminho para o jogo
//!   continua sendo copiar o código e colar no editor de builds.
//! - Cada variação tem quatro partes: início, meio, fim (as fases de `builds::PHASES`) e situacional
//!   (opcional no jogo). A diferença de WR de um item é o WR dele na fase menos o WR do bloco da mesma
//!   fase da build sugerida por WR (o número que vai no nome do bloco, "Início · WR 54%").
//!
//! Formato: `{"version": 1, "heroes": {"<heroId>": [{id, name, sections: {early, mid, late,
//! situational}, abilities, origin, savedAt}]}}`.

use crate::app::Shared;
use crate::build_code::{self, Item as CodeItem, ModCategory};
use crate::builds::{self, CommunityBuild, HeroBuilds, ItemRow, Metric, Phase, Suggested};
use crate::i18n::Lang;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;
use tauri::State;

/// Arquivo, ao lado do `settings.json`.
pub const FILE: &str = "my-builds.json";
/// Nome da variação (vai como nome da build no jogo).
pub const MAX_NAME: usize = 40;
/// Variações por herói.
pub const MAX_BUILDS: usize = 20;
/// Itens por parte (a loja tem 12 espaços; sobra para os situacionais e as trocas).
pub const MAX_SECTION: usize = 16;
/// Pontos de habilidade guardados (4 habilidades × 4 pontos, com folga).
const MAX_POINTS: usize = 32;
/// Erro de limite de variações: a janela traduz.
pub const FULL: &str = "my_builds_full";
/// Partes da variação, na ordem do jogo.
pub const SECTIONS: [&str; 4] = ["early", "mid", "late", "situational"];
const SITUATIONAL: &str = "situational";

// ---------------------------------------------------------------- arquivo

/// Itens por parte, na ordem em que vão para a loja.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sections {
    pub early: Vec<u32>,
    pub mid: Vec<u32>,
    pub late: Vec<u32>,
    pub situational: Vec<u32>,
}

impl Sections {
    pub fn get(&self, key: &str) -> &Vec<u32> {
        match key {
            "early" => &self.early,
            "mid" => &self.mid,
            "late" => &self.late,
            _ => &self.situational,
        }
    }

    fn get_mut(&mut self, key: &str) -> &mut Vec<u32> {
        match key {
            "early" => &mut self.early,
            "mid" => &mut self.mid,
            "late" => &mut self.late,
            _ => &mut self.situational,
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&'static str, &Vec<u32>)> {
        SECTIONS.iter().map(move |k| (*k, self.get(k)))
    }
}

/// Uma variação do jogador.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MyBuild {
    /// Único dentro do herói (0 = nova, ao salvar).
    pub id: u32,
    pub name: String,
    pub sections: Sections,
    /// Um id de habilidade por ponto gasto (o primeiro de cada uma é o destravar).
    pub abilities: Vec<u32>,
    /// De onde veio: `suggested:wr`, `suggested:wpa`, `community:<id da build>` ou vazio.
    pub origin: String,
    /// Segundos desde 1970 da última gravação.
    pub saved_at: u64,
}

/// Nome dado pelo jogador, limpo: sem caracteres de controle nem espaços sobrando, até [`MAX_NAME`].
pub fn clean_name(name: &str) -> String {
    let joined = name
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    match joined.char_indices().nth(MAX_NAME) {
        Some((i, _)) => joined[..i].trim_end().to_string(),
        None => joined,
    }
}

impl MyBuild {
    /// Como fica gravada: nome limpo, cada item uma vez só (vale a primeira parte em que aparece), só
    /// itens da loja (quando a lista é conhecida) e limites de tamanho.
    pub fn cleaned(mut self, shop: Option<&HashSet<u32>>) -> Self {
        self.name = clean_name(&self.name);
        let mut seen = HashSet::new();
        for key in SECTIONS {
            let items = self.sections.get_mut(key);
            items.retain(|id| shop.is_none_or(|s| s.contains(id)) && seen.insert(*id));
            items.truncate(MAX_SECTION);
        }
        self.abilities.truncate(MAX_POINTS);
        self.origin = self
            .origin
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == ':')
            .take(40)
            .collect();
        self
    }
}

/// `my-builds.json`: as variações por herói.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MyBuildsFile {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub heroes: BTreeMap<String, Vec<MyBuild>>,
}

impl MyBuildsFile {
    pub const VERSION: u32 = 1;

    /// Arquivo ausente ou estragado = vazio.
    pub fn load(path: &Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        crate::util::write_atomic(path, &serde_json::to_vec_pretty(self).unwrap_or_default())
    }

    pub fn list(&self, hero_id: u32) -> &[MyBuild] {
        self.heroes
            .get(&hero_id.to_string())
            .map_or(&[], Vec::as_slice)
    }

    /// Grava a variação: com o id de uma que existe, troca no lugar (nome vazio mantém o antigo);
    /// senão é nova, com o próximo id. Devolve o id, ou [`FULL`] no limite.
    pub fn upsert(&mut self, hero_id: u32, mut b: MyBuild) -> Result<u32, &'static str> {
        self.version = Self::VERSION;
        let list = self.heroes.entry(hero_id.to_string()).or_default();
        if let Some(slot) = list.iter_mut().find(|x| b.id != 0 && x.id == b.id) {
            if b.name.is_empty() {
                b.name = slot.name.clone();
            }
            *slot = b;
            return Ok(slot.id);
        }
        if list.len() >= MAX_BUILDS {
            return Err(FULL);
        }
        b.id = list.iter().map(|x| x.id).max().unwrap_or(0) + 1;
        if b.name.is_empty() {
            b.name = format!("Build {}", b.id);
        }
        let id = b.id;
        list.push(b);
        Ok(id)
    }

    /// Tira a variação; devolve `true` se existia.
    pub fn remove(&mut self, hero_id: u32, id: u32) -> bool {
        let key = hero_id.to_string();
        let Some(list) = self.heroes.get_mut(&key) else {
            return false;
        };
        let before = list.len();
        list.retain(|b| b.id != id);
        let removed = list.len() != before;
        if list.is_empty() {
            self.heroes.remove(&key);
        }
        removed
    }
}

// ---------------------------------------------------------------- de onde vem

/// Base de uma variação nova.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Source {
    /// A build sugerida da métrica.
    Suggested { metric: Metric },
    /// Uma build da comunidade ou do alto elo da tela (pelo id que veio do deadlock-api).
    Community { id: u32 },
}

/// A build sugerida como variação: os blocos já são as partes.
pub fn from_suggested(s: &Suggested) -> MyBuild {
    let mut b = MyBuild {
        abilities: s.abilities.clone(),
        origin: match s.metric {
            Metric::Wr => "suggested:wr",
            Metric::Wpa => "suggested:wpa",
        }
        .into(),
        ..Default::default()
    };
    for c in &s.categories {
        b.sections
            .get_mut(c.key)
            .extend(c.items.iter().map(|i| i.id));
    }
    b
}

/// Uma build da comunidade nas quatro partes: cada item na fase em que ele é mais comprado (sem
/// amostra, pelo tier da loja: 1–2 início, 3 meio, 4 fim); os blocos opcionais vão para o situacional.
/// Os nomes dos blocos do autor não são guardados.
pub fn from_community(
    c: &CommunityBuild,
    phases: &[Phase],
    tier: impl Fn(u32) -> Option<u8>,
) -> MyBuild {
    let mut b = MyBuild {
        name: c.name.clone(),
        abilities: c.source.abilities.clone(),
        origin: format!("community:{}", c.id),
        ..Default::default()
    };
    for (optional, ids) in &c.source.categories {
        for &id in ids {
            let key = if *optional {
                SITUATIONAL
            } else {
                phases
                    .iter()
                    .filter_map(|p| p.items.iter().find(|r| r.id == id).map(|r| (p.key, r)))
                    .max_by_key(|(_, r)| r.matches)
                    .map(|(k, _)| k)
                    .unwrap_or_else(|| match tier(id) {
                        Some(3) => "mid",
                        Some(4..) => "late",
                        _ => "early",
                    })
            };
            b.sections.get_mut(key).push(id);
        }
    }
    b
}

// ---------------------------------------------------------------- comparação com o padrão

/// Um item da variação contra o padrão.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemCompare {
    pub id: u32,
    /// Fase da estatística: a da parte; no situacional, a fase em que o item é mais comprado.
    /// `None` = sem amostra (o deadlock-api não tem o item nessa fase com compras suficientes).
    pub phase: Option<&'static str>,
    /// 0–100.
    pub wr: Option<f64>,
    pub pick: Option<f64>,
    pub matches: u64,
    /// WR do item menos o WR do padrão na mesma fase, em pontos.
    pub delta: Option<f64>,
    /// O item também está na build sugerida por WR.
    pub in_default: bool,
}

/// Uma parte da variação: WR dos itens dela (vitórias e partidas somadas) contra o bloco igual do padrão.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionCompare {
    pub key: &'static str,
    pub items: Vec<ItemCompare>,
    pub wr: Option<f64>,
    pub base: Option<f64>,
    pub delta: Option<f64>,
}

/// A variação inteira contra o padrão (o resumo usa só início, meio e fim, como o padrão).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Compare {
    pub sections: Vec<SectionCompare>,
    pub wr: Option<f64>,
    pub base: Option<f64>,
    pub delta: Option<f64>,
}

/// WR do padrão por fase (o seletor de itens da janela mostra a diferença de qualquer item com ele).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Bases {
    pub early: Option<f64>,
    pub mid: Option<f64>,
    pub late: Option<f64>,
}

impl Bases {
    fn get(&self, key: &str) -> Option<f64> {
        match key {
            "early" => self.early,
            "mid" => self.mid,
            "late" => self.late,
            _ => None,
        }
    }
}

/// O padrão: a build sugerida por WR.
fn default_build(data: &HeroBuilds) -> Option<&Suggested> {
    data.suggested.iter().find(|s| s.metric == Metric::Wr)
}

/// A linha do item na fase em que a estatística dele conta: a da parte ou, no situacional, a fase em
/// que ele é mais comprado.
fn stat_row<'a>(phases: &'a [Phase], key: &str, id: u32) -> Option<(&'static str, &'a ItemRow)> {
    let find = |p: &'a Phase| p.items.iter().find(|r| r.id == id).map(|r| (p.key, r));
    match phases.iter().find(|p| p.key == key) {
        Some(p) => find(p),
        None => phases
            .iter()
            .filter_map(find)
            .max_by_key(|(_, r)| r.matches),
    }
}

/// WR somando vitórias e partidas (a mesma conta do nome dos blocos da sugerida).
fn pooled<'a>(rows: impl IntoIterator<Item = &'a ItemRow>) -> Option<f64> {
    let (w, m) = rows
        .into_iter()
        .fold((0u64, 0u64), |(w, m), r| (w + r.wins, m + r.matches));
    (m > 0).then(|| 100.0 * w as f64 / m as f64)
}

/// Linhas dos itens de um bloco do padrão.
fn default_rows<'a>(data: &'a HeroBuilds, keys: &[&str]) -> Vec<&'a ItemRow> {
    default_build(data)
        .into_iter()
        .flat_map(|s| &s.categories)
        .filter(|c| keys.contains(&c.key))
        .flat_map(|c| {
            c.items
                .iter()
                .filter_map(|i| stat_row(&data.phases, c.key, i.id).map(|(_, r)| r))
        })
        .collect()
}

/// WR do padrão em cada fase: o bloco da sugerida por WR; sem esse bloco, a média da fase.
pub fn bases(data: &HeroBuilds) -> Bases {
    let base = |key: &str| {
        pooled(default_rows(data, &[key])).or_else(|| {
            pooled(
                data.phases
                    .iter()
                    .filter(|p| p.key == key)
                    .flat_map(|p| &p.items),
            )
        })
    };
    Bases {
        early: base("early"),
        mid: base("mid"),
        late: base("late"),
    }
}

/// A variação contra o padrão, item por item e parte por parte.
pub fn compare(b: &MyBuild, data: &HeroBuilds) -> Compare {
    let bases = bases(data);
    let in_default: HashSet<u32> = default_build(data)
        .into_iter()
        .flat_map(|s| &s.categories)
        .flat_map(|c| &c.items)
        .map(|i| i.id)
        .collect();
    let diff = |a: Option<f64>, b: Option<f64>| a.zip(b).map(|(a, b)| a - b);
    let mut core: Vec<&ItemRow> = Vec::new();
    let sections = b
        .sections
        .iter()
        .map(|(key, ids)| {
            let mut rows = Vec::new();
            let items = ids
                .iter()
                .map(|&id| {
                    let hit = stat_row(&data.phases, key, id);
                    if let Some((_, r)) = hit {
                        rows.push(r);
                    }
                    ItemCompare {
                        id,
                        phase: hit.map(|(k, _)| k),
                        wr: hit.map(|(_, r)| r.wr),
                        pick: hit.map(|(_, r)| r.pick),
                        matches: hit.map_or(0, |(_, r)| r.matches),
                        delta: hit.and_then(|(k, r)| Some(r.wr - bases.get(k)?)),
                        in_default: in_default.contains(&id),
                    }
                })
                .collect();
            let wr = pooled(rows.iter().copied());
            let base = match key {
                SITUATIONAL => pooled(default_rows(data, &[SITUATIONAL])),
                _ => bases.get(key),
            };
            if key != SITUATIONAL {
                core.extend(&rows);
            }
            SectionCompare {
                key,
                items,
                wr,
                base,
                delta: diff(wr, base),
            }
        })
        .collect();
    let wr = pooled(core);
    let base = pooled(default_rows(data, &["early", "mid", "late"]));
    Compare {
        sections,
        wr,
        base,
        delta: diff(wr, base),
    }
}

// ---------------------------------------------------------------- código para o jogo

/// Código `KLUv…` da variação, como o da sugerida: o nome de cada bloco leva o WR dos itens dele e
/// cada item leva o WR e a escolha na fase. Sem estatística, sai só com os nomes das fases; grande
/// demais, sem as anotações; vazia, `None`.
pub fn code(hero_id: u32, b: &MyBuild, cmp: Option<&Compare>, lang: &Lang) -> Option<String> {
    let make = |notes: bool| {
        let cats: Vec<ModCategory> = b
            .sections
            .iter()
            .filter(|(_, ids)| !ids.is_empty())
            .map(|(key, ids)| {
                let sc = cmp.and_then(|c| c.sections.iter().find(|s| s.key == key));
                let phase = lang.t(&format!("builds.{key}"));
                let name = match sc.and_then(|s| s.wr) {
                    Some(wr) => {
                        let wr = lang.pct(wr);
                        lang.tf("builds.categoryWr", &[("phase", &phase), ("wr", &wr)])
                    }
                    None => phase,
                };
                let texts: Vec<Option<String>> = ids
                    .iter()
                    .map(|id| {
                        let i = sc?.items.iter().find(|i| i.id == *id)?;
                        let (wr, pick) = (lang.pct(i.wr?), lang.pct(i.pick?));
                        notes.then(|| {
                            lang.tf("builds.annotationWr", &[("wr", &wr), ("pick", &pick)])
                        })
                    })
                    .collect();
                let items: Vec<CodeItem> = ids
                    .iter()
                    .zip(&texts)
                    .map(|(id, text)| CodeItem {
                        id: *id,
                        annotation: text.as_deref(),
                    })
                    .collect();
                ModCategory::new(&name, &items, key == SITUATIONAL)
            })
            .collect();
        if cats.is_empty() {
            return None;
        }
        let msg = build_code::HeroBuild::new(
            hero_id,
            &b.name,
            "",
            cats,
            Some(build_code::ability_order(&b.abilities)),
        );
        build_code::encode(&msg).ok()
    };
    make(true).or_else(|| make(false))
}

// ---------------------------------------------------------------- o que vai para a janela

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MyBuildView {
    #[serde(flatten)]
    pub build: MyBuild,
    /// `None` sem a estatística do herói (deadlock-api fora do ar, por exemplo).
    pub compare: Option<Compare>,
    pub code: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MyBuildsView {
    pub hero_id: u32,
    pub builds: Vec<MyBuildView>,
    pub bases: Option<Bases>,
    /// Id da variação que acabou de ser gravada.
    pub saved: Option<u32>,
    pub max: usize,
}

pub fn view(
    hero_id: u32,
    list: &[MyBuild],
    data: Option<&HeroBuilds>,
    lang: &Lang,
    saved: Option<u32>,
) -> MyBuildsView {
    MyBuildsView {
        hero_id,
        builds: list
            .iter()
            .map(|b| {
                let compare = data.map(|d| compare(b, d));
                MyBuildView {
                    code: code(hero_id, b, compare.as_ref(), lang),
                    build: b.clone(),
                    compare,
                }
            })
            .collect(),
        bases: data.map(bases),
        saved,
        max: MAX_BUILDS,
    }
}

// ---------------------------------------------------------------- comandos

/// Uma gravação do `my-builds.json` por vez.
static FILE_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn path(shared: &Shared) -> PathBuf {
    shared.settings_path.with_file_name(FILE)
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Ids dos itens da loja (para limpar o que a janela manda), se os assets responderem.
async fn shop_ids(shared: &Shared) -> Option<HashSet<u32>> {
    let (shop, _) = shared
        .dapi
        .build_assets(shared.assets_language())
        .await
        .ok()?;
    Some(shop.iter().map(|i| i.id).collect())
}

/// Lê, muda e grava o arquivo (com a trava); devolve o arquivo como ficou.
async fn modify<T>(
    shared: &Shared,
    f: impl FnOnce(&mut MyBuildsFile) -> Result<T, String>,
) -> Result<(MyBuildsFile, T), String> {
    let _guard = FILE_LOCK.lock().await;
    let path = path(shared);
    let mut file = MyBuildsFile::load(&path);
    let out = f(&mut file)?;
    file.save(&path).map_err(|e| e.to_string())?;
    Ok((file, out))
}

/// A resposta de todos os comandos: as variações do herói com a comparação e o código.
async fn respond(
    shared: &Shared,
    hero_id: u32,
    file: &MyBuildsFile,
    saved: Option<u32>,
) -> MyBuildsView {
    let data = builds::hero_builds_cached(shared, hero_id).await.ok();
    view(
        hero_id,
        file.list(hero_id),
        data.as_deref(),
        &Lang::current(),
        saved,
    )
}

#[tauri::command]
pub async fn my_builds_list(
    shared: State<'_, Arc<Shared>>,
    hero_id: u32,
) -> Result<MyBuildsView, String> {
    let file = {
        let _guard = FILE_LOCK.lock().await;
        MyBuildsFile::load(&path(&shared))
    };
    Ok(respond(&shared, hero_id, &file, None).await)
}

/// Grava a variação editada na janela (id 0 = nova, por exemplo ao duplicar).
#[tauri::command]
pub async fn my_builds_save(
    shared: State<'_, Arc<Shared>>,
    hero_id: u32,
    build: MyBuild,
) -> Result<MyBuildsView, String> {
    let shop = shop_ids(&shared).await;
    let build = MyBuild {
        saved_at: now(),
        ..build.cleaned(shop.as_ref())
    };
    let (file, id) = modify(&shared, |f| f.upsert(hero_id, build).map_err(String::from)).await?;
    Ok(respond(&shared, hero_id, &file, Some(id)).await)
}

/// Variação nova a partir da build sugerida ou de uma da comunidade da tela do herói.
#[tauri::command]
pub async fn my_builds_import(
    shared: State<'_, Arc<Shared>>,
    hero_id: u32,
    source: Source,
    name: String,
) -> Result<MyBuildsView, String> {
    let data = builds::hero_builds_cached(&shared, hero_id)
        .await
        .map_err(|e| e.to_string())?;
    let (shop, _) = shared
        .dapi
        .build_assets(shared.assets_language())
        .await
        .map_err(|e| e.to_string())?;
    let mut build = match source {
        Source::Suggested { metric } => data
            .suggested
            .iter()
            .find(|s| s.metric == metric)
            .map(from_suggested),
        Source::Community { id } => {
            let tier = |item| shop.iter().find(|i| i.id == item).map(|i| i.tier);
            match data.community.iter().find(|c| c.id == id) {
                Some(c) => Some(from_community(c, &data.phases, tier)),
                // As do alto elo (`top_builds.rs`) vêm do cache por URL: a mesma lista da tela.
                None => crate::top_builds::top_builds(&shared.dapi, hero_id)
                    .await
                    .ok()
                    .and_then(|t| t.builds.into_iter().find(|b| b.build.id == id))
                    .map(|b| from_community(&b.build, &data.phases, tier)),
            }
        }
    }
    .ok_or_else(|| "build não encontrada".to_string())?;
    if !clean_name(&name).is_empty() {
        build.name = name;
    }
    let ids: HashSet<u32> = shop.iter().map(|i| i.id).collect();
    let build = MyBuild {
        saved_at: now(),
        ..build.cleaned(Some(&ids))
    };
    let (file, id) = modify(&shared, |f| f.upsert(hero_id, build).map_err(String::from)).await?;
    Ok(respond(&shared, hero_id, &file, Some(id)).await)
}

#[tauri::command]
pub async fn my_builds_delete(
    shared: State<'_, Arc<Shared>>,
    hero_id: u32,
    id: u32,
) -> Result<MyBuildsView, String> {
    let (file, _) = modify(&shared, |f| Ok(f.remove(hero_id, id))).await?;
    Ok(respond(&shared, hero_id, &file, None).await)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builds::{AbilityOrders, CommunitySource, SuggestedCategory, SuggestedItem};

    fn row(id: u32, wins: u64, matches: u64) -> ItemRow {
        ItemRow {
            id,
            wins,
            matches,
            wr: 100.0 * wins as f64 / matches as f64,
            pick: matches as f64 / 10.0,
            avg_buy_s: 0.0,
            wpa: None,
        }
    }

    fn phase(key: &'static str, items: Vec<ItemRow>) -> Phase {
        Phase {
            key,
            from_min: 0,
            to_min: None,
            items,
        }
    }

    fn category(key: &'static str, ids: &[u32]) -> SuggestedCategory {
        SuggestedCategory {
            key,
            name: key.into(),
            optional: key == SITUATIONAL,
            items: ids
                .iter()
                .map(|&id| SuggestedItem {
                    id,
                    annotation: String::new(),
                })
                .collect(),
        }
    }

    /// Início: 1 (55%), 2 (45%), 3 (50%); meio: 4 (60%), 5 (40%), 2 (52%); fim: 6 (50%), 7 (60%).
    /// Sugerida por WR: início [1, 2] (50%), meio [4] (60%), situacional [7]; sem bloco de fim.
    fn data() -> HeroBuilds {
        HeroBuilds {
            hero_id: 1,
            matches: 1000,
            tier: 6,
            days: 14,
            phases: vec![
                phase(
                    "early",
                    vec![row(1, 55, 100), row(2, 45, 100), row(3, 50, 100)],
                ),
                phase(
                    "mid",
                    vec![row(4, 60, 100), row(5, 40, 100), row(2, 52, 100)],
                ),
                phase("late", vec![row(6, 50, 100), row(7, 30, 50)]),
            ],
            wpa: false,
            abilities: Vec::new(),
            ability_orders: AbilityOrders {
                common: None,
                best: None,
            },
            suggested: vec![Suggested {
                metric: Metric::Wr,
                name: "x".into(),
                categories: vec![
                    category("early", &[1, 2]),
                    category("mid", &[4]),
                    category(SITUATIONAL, &[7]),
                ],
                abilities: vec![10, 10, 11],
                code: None,
            }],
            community: Vec::new(),
            community_ok: true,
            mode: crate::dapi::GameMode::Normal,
        }
    }

    fn mine() -> MyBuild {
        MyBuild {
            id: 1,
            name: "Teste".into(),
            sections: Sections {
                early: vec![1, 3],
                mid: vec![5, 2],
                late: vec![6],
                situational: vec![7, 99],
            },
            abilities: vec![10, 11, 10],
            ..Default::default()
        }
    }

    fn close(a: Option<f64>, b: f64) -> bool {
        a.is_some_and(|a| (a - b).abs() < 1e-9)
    }

    #[test]
    fn bases_come_from_the_default_build_or_the_phase() {
        let b = bases(&data());
        assert!(close(b.early, 50.0));
        assert!(close(b.mid, 60.0));
        // Sem bloco de fim na sugerida: a média da fase, (30 + 50) / 150.
        assert!(close(b.late, 80.0 / 1.5));
    }

    #[test]
    fn each_item_is_compared_with_the_default_in_its_phase() {
        let c = compare(&mine(), &data());
        let item = |s: usize, i: usize| &c.sections[s].items[i];
        assert_eq!(c.sections.len(), 4);
        assert!(close(item(0, 0).delta, 5.0) && item(0, 0).in_default);
        assert!(close(item(0, 1).delta, 0.0) && !item(0, 1).in_default);
        assert!(close(item(1, 0).delta, -20.0));
        // O item 2 no meio conta com o WR dele no meio (52%), não no início.
        assert!(close(item(1, 1).wr, 52.0) && close(item(1, 1).delta, -8.0));
        assert_eq!(item(1, 1).phase, Some("mid"));
        // Situacional: a fase em que o item mais é comprado.
        assert_eq!(item(3, 0).phase, Some("late"));
        assert!(close(item(3, 0).delta, 60.0 - 80.0 / 1.5));
        // Sem amostra: sem número, sem quebrar.
        assert_eq!(
            (item(3, 1).phase, item(3, 1).delta, item(3, 1).matches),
            (None, None, 0)
        );
        // Partes: início (55 + 50) / 200 contra 50; situacional contra o situacional da sugerida.
        assert!(close(c.sections[0].wr, 52.5) && close(c.sections[0].delta, 2.5));
        assert!(close(c.sections[3].base, 60.0) && close(c.sections[3].delta, 0.0));
        // Tudo (sem o situacional): 247 / 500 contra 160 / 300.
        assert!(close(c.wr, 49.4));
        assert!(close(c.delta, 49.4 - 160.0 / 3.0));
    }

    #[test]
    fn the_default_build_compares_to_zero() {
        let d = data();
        let b = from_suggested(&d.suggested[0]);
        assert_eq!(b.sections.early, vec![1, 2]);
        assert_eq!(b.abilities, vec![10, 10, 11]);
        assert_eq!(b.origin, "suggested:wr");
        let c = compare(&b, &d);
        assert!(close(c.delta, 0.0));
        assert!(close(c.sections[0].delta, 0.0) && close(c.sections[1].delta, 0.0));
    }

    #[test]
    fn code_carries_names_notes_and_abilities() {
        let d = data();
        let b = mine();
        let lang = Lang::of("pt_BR");
        let c = compare(&b, &d);
        let back = build_code::decode(&code(1, &b, Some(&c), &lang).unwrap()).unwrap();
        assert_eq!(back.name.as_deref(), Some("Teste"));
        let det = back.details.unwrap();
        let cats = &det.mod_categories;
        assert_eq!(cats.len(), 4);
        assert_eq!(cats[0].name.as_deref(), Some("Início · WR 52,5%"));
        assert_eq!(
            cats[0].mods[0].annotation.as_deref(),
            Some("WR 55,0% · escolha 10,0%")
        );
        assert_eq!(cats[3].optional, Some(true));
        // Item sem amostra vai sem anotação.
        assert_eq!(cats[3].mods[1].annotation, None);
        assert_eq!(det.ability_order.unwrap().currency_changes.len(), 3);
        // Sem estatística: só os nomes das fases.
        let plain = build_code::decode(&code(1, &b, None, &lang).unwrap()).unwrap();
        assert_eq!(
            plain.details.unwrap().mod_categories[1].name.as_deref(),
            Some("Meio")
        );
        // Vazia: sem código.
        assert_eq!(code(1, &MyBuild::default(), None, &lang), None);
    }

    #[test]
    fn community_items_go_to_the_phase_they_are_bought() {
        let d = data();
        let c = CommunityBuild {
            id: 570657,
            version: 1,
            name: "Da comunidade".into(),
            weekly_favorites: 0,
            favorites: 0,
            updated: None,
            items: Vec::new(),
            code: None,
            source: CommunitySource {
                // 4 é do meio; 7 do fim; 50 sem amostra, tier 4; 51 sem amostra, sem tier; 3 opcional.
                categories: vec![(false, vec![4, 7, 50, 51]), (true, vec![3])],
                abilities: vec![10, 11],
            },
        };
        let tier = |id: u32| (id == 50).then_some(4);
        let b = from_community(&c, &d.phases, tier);
        assert_eq!(b.sections.early, vec![51]);
        assert_eq!(b.sections.mid, vec![4]);
        assert_eq!(b.sections.late, vec![7, 50]);
        assert_eq!(b.sections.situational, vec![3]);
        assert_eq!(
            (b.origin.as_str(), b.name.as_str()),
            ("community:570657", "Da comunidade")
        );
        assert_eq!(b.abilities, vec![10, 11]);
    }

    #[test]
    fn cleaning_keeps_each_item_once_and_only_shop_items() {
        let b = MyBuild {
            name: "  Minha\tbuild \n de   teste  ".into(),
            sections: Sections {
                early: vec![1, 2, 2, 999],
                mid: vec![1, 3],
                late: (100..130).collect(),
                situational: vec![3, 4],
            },
            abilities: vec![7; 50],
            origin: "community:12<script>".into(),
            ..Default::default()
        };
        let shop: HashSet<u32> = (1..=4).chain(100..130).collect();
        let b = b.cleaned(Some(&shop));
        assert_eq!(b.name, "Minha build de teste");
        assert_eq!(b.sections.early, vec![1, 2]);
        assert_eq!(b.sections.mid, vec![3]);
        assert_eq!(b.sections.late.len(), MAX_SECTION);
        assert_eq!(b.sections.situational, vec![4]);
        assert_eq!(b.abilities.len(), MAX_POINTS);
        assert_eq!(b.origin, "community:12script");
        assert_eq!(clean_name(&"x".repeat(60)).chars().count(), MAX_NAME);
        assert_eq!(clean_name(" \u{7} "), "");
    }

    #[test]
    fn file_saves_updates_and_reads_back() {
        let mut f = MyBuildsFile::default();
        let a = f.upsert(5, mine()).unwrap();
        // id que não existe = nova; sem nome, um padrão.
        let b = f
            .upsert(
                5,
                MyBuild {
                    id: 0,
                    name: String::new(),
                    ..mine()
                },
            )
            .unwrap();
        assert_eq!((a, b), (1, 2));
        assert_eq!(f.list(5)[1].name, "Build 2");
        // Editar troca no lugar e mantém o nome se vier vazio.
        let mut edited = f.list(5)[0].clone();
        edited.sections.early = vec![3];
        edited.name.clear();
        assert_eq!(f.upsert(5, edited), Ok(1));
        assert_eq!(f.list(5)[0].sections.early, vec![3]);
        assert_eq!(f.list(5)[0].name, "Teste");
        assert!(f.list(6).is_empty());

        let dir = std::env::temp_dir().join(format!("dc-my-builds-test-{}", std::process::id()));
        let path = dir.join(FILE);
        f.save(&path).unwrap();
        let back = MyBuildsFile::load(&path);
        assert_eq!(back, f);
        let json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(json["version"], 1);
        assert_eq!(
            json["heroes"]["5"][0]["sections"]["mid"],
            serde_json::json!([5, 2])
        );
        assert!(json["heroes"]["5"][0].get("savedAt").is_some());
        // Arquivo estragado (ou de versão futura com campos a mais) não quebra.
        crate::util::write_atomic(&path, b"{nope").unwrap();
        assert_eq!(MyBuildsFile::load(&path), MyBuildsFile::default());
        let future: MyBuildsFile = serde_json::from_str(
            r#"{"version": 2, "x": 1, "heroes": {"1": [{"id": 3, "name": "a", "sections": {"early": [1]}, "novo": true}]}}"#,
        )
        .unwrap();
        assert_eq!(future.list(1)[0].sections.early, vec![1]);
        let _ = std::fs::remove_dir_all(dir);

        assert!(f.remove(5, 1));
        assert!(!f.remove(5, 1));
        assert!(f.remove(5, 2));
        assert!(f.heroes.is_empty());
    }

    #[test]
    fn there_is_a_limit_per_hero() {
        let mut f = MyBuildsFile::default();
        for _ in 0..MAX_BUILDS {
            f.upsert(1, MyBuild::default()).unwrap();
        }
        assert_eq!(f.upsert(1, MyBuild::default()), Err(FULL));
        // Editar uma que existe continua valendo.
        assert_eq!(f.upsert(1, MyBuild { id: 3, ..mine() }), Ok(3));
        assert!(f.upsert(2, MyBuild::default()).is_ok());
    }
}
