//! Cliente do deadlock-api (<https://api.deadlock-api.com>, MIT, sem chave, CORS aberto).
//!
//! Regras (ver CLAUDE.md):
//! - cache em disco por URL, com validade por tipo (assets 24 h, estatística 3 h, jogador 10 min);
//!   as faixas de tempo vão arredondadas ao dia, para acertar o cache deles (Cloudflare, 1 h) também;
//! - uma requisição por vez, com folga entre elas (`MIN_GAP`); `429`/`503` respeitam `Retry-After`;
//! - **nunca** `force_refetch` e nunca build por id inventado (dez erros numa hora = 24 h de bloqueio);
//! - só vai o que a consulta precisa: herói, filtros e o account id do próprio jogador (e, nos
//!   "Jogadores do topo" de `top_builds.rs`, os ids que o próprio leaderboard deles deu).
//!   Jogador protegido (opt-out em deadlock-api.com/data-privacy) responde 403: vira `None`.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};
use tokio::sync::Mutex;

pub const BASE: &str = "https://api.deadlock-api.com";
pub const USER_AGENT: &str = concat!(
    "deadlock-companion/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/nickmaglowsch/deadlock-companion)"
);

/// Folga mínima entre duas requisições (o limite deles é bem maior; isto é educação).
const MIN_GAP: Duration = Duration::from_millis(250);
/// Tentativas em `429`/`503`/erro de rede.
const TRIES: u32 = 3;
/// Resposta maior que isto é recusada (nenhuma consulta do app chega perto).
const MAX_BODY: usize = 16 * 1024 * 1024;

/// Idade mínima da cópia para o "Atualizar" buscar de novo (o histórico dos amigos dos bots do
/// deadlock-api vem da Steam na hora e tem limite de 10 por hora).
pub const REFRESH_GAP: Duration = Duration::from_secs(60);

/// Validade do cache por tipo de dado.
#[derive(Clone, Copy)]
pub enum Ttl {
    /// Heróis, itens, elos: mudam com patch.
    Assets,
    /// Estatística agregada (WR por herói, por item…).
    Stats,
    /// Elo e histórico do jogador.
    Player,
}

impl Ttl {
    fn duration(self) -> Duration {
        match self {
            Ttl::Assets => Duration::from_secs(24 * 3600),
            Ttl::Stats => Duration::from_secs(3 * 3600),
            Ttl::Player => Duration::from_secs(10 * 60),
        }
    }
}

pub struct Dapi {
    http: reqwest::Client,
    cache_dir: PathBuf,
    /// Hora da última requisição (uma por vez: a trava também serializa).
    last: Mutex<Option<Instant>>,
}

#[derive(Debug)]
pub enum Error {
    /// 403/404: jogador protegido ou inexistente, build que não existe.
    NotFound,
    Http(u16),
    Net(String),
    Parse(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotFound => write!(f, "não encontrado"),
            Error::Http(s) => write!(f, "HTTP {s}"),
            Error::Net(e) => write!(f, "rede: {e}"),
            Error::Parse(e) => write!(f, "resposta inválida: {e}"),
        }
    }
}

impl Dapi {
    pub fn new(cache_dir: PathBuf) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(20))
            .gzip(true)
            .build()
            .expect("cliente HTTP");
        Self {
            http,
            cache_dir,
            last: Mutex::new(None),
        }
    }

    /// GET em `BASE + path_and_query`, com cache. `path_and_query` já vem montado por [`query`].
    pub async fn get<T: DeserializeOwned>(
        &self,
        path_and_query: &str,
        ttl: Ttl,
    ) -> Result<T, Error> {
        let bytes = self.get_bytes(path_and_query, ttl).await?;
        serde_json::from_slice(&bytes).map_err(|e| Error::Parse(e.to_string()))
    }

    /// Como [`Dapi::get`], mas só aceita a cópia do cache com menos de [`REFRESH_GAP`]: o botão
    /// "Atualizar" pede de novo sem esperar a validade, e cliques seguidos não viram rajada.
    pub async fn get_refreshed<T: DeserializeOwned>(
        &self,
        path_and_query: &str,
    ) -> Result<T, Error> {
        let bytes = self.get_bytes_within(path_and_query, REFRESH_GAP).await?;
        serde_json::from_slice(&bytes).map_err(|e| Error::Parse(e.to_string()))
    }

    async fn get_bytes(&self, path_and_query: &str, ttl: Ttl) -> Result<Vec<u8>, Error> {
        self.get_bytes_within(path_and_query, ttl.duration()).await
    }

    async fn get_bytes_within(
        &self,
        path_and_query: &str,
        max_age: Duration,
    ) -> Result<Vec<u8>, Error> {
        let file = self.cache_file(path_and_query);
        if let Some(bytes) = read_fresh(&file, max_age) {
            return Ok(bytes);
        }
        match self.fetch(path_and_query).await {
            Ok(bytes) => {
                let _ = crate::util::write_atomic(&file, &bytes);
                Ok(bytes)
            }
            // Sem rede ou API fora: a cópia vencida ainda serve.
            Err(e @ (Error::Net(_) | Error::Http(_))) => std::fs::read(&file).map_err(|_| e),
            Err(e) => Err(e),
        }
    }

    /// GET sem o cache em disco (mesmo ritmo e `Retry-After`): para quem guarda a própria cópia
    /// reduzida (`postgame.rs`) ou precisa do dado de agora.
    pub(crate) async fn fetch(&self, path_and_query: &str) -> Result<Vec<u8>, Error> {
        let mut last = self.last.lock().await;
        let url = format!("{BASE}{path_and_query}");
        let mut err = Error::Net("sem tentativa".into());
        for attempt in 0..TRIES {
            if let Some(t) = *last {
                let wait = MIN_GAP.saturating_sub(t.elapsed());
                if !wait.is_zero() {
                    tokio::time::sleep(wait).await;
                }
            }
            *last = Some(Instant::now());
            let resp = match self.http.get(&url).send().await {
                Ok(r) => r,
                Err(e) => {
                    err = Error::Net(e.to_string());
                    tokio::time::sleep(Duration::from_secs(1 << attempt)).await;
                    continue;
                }
            };
            let status = resp.status().as_u16();
            match status {
                200 => {
                    let bytes = resp.bytes().await.map_err(|e| Error::Net(e.to_string()))?;
                    if bytes.len() > MAX_BODY {
                        return Err(Error::Parse("resposta grande demais".into()));
                    }
                    return Ok(bytes.to_vec());
                }
                403 | 404 => return Err(Error::NotFound),
                429 | 503 => {
                    let after = resp
                        .headers()
                        .get("retry-after")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|v| v.parse::<u64>().ok())
                        .unwrap_or(2)
                        .min(30);
                    err = Error::Http(status);
                    tokio::time::sleep(Duration::from_secs(after)).await;
                }
                _ => return Err(Error::Http(status)),
            }
        }
        Err(err)
    }

    /// Como [`Dapi::get`], mas o cache em disco guarda só o que `reduce` tira da resposta: o resto
    /// (por exemplo, os nomes dos jogadores do leaderboard) nunca vai para o disco. Mesma validade,
    /// mesmo ritmo; sem rede, a cópia reduzida vencida ainda serve.
    pub(crate) async fn get_reduced<T, F>(
        &self,
        path_and_query: &str,
        ttl: Ttl,
        reduce: F,
    ) -> Result<T, Error>
    where
        T: Serialize + DeserializeOwned,
        F: FnOnce(Value) -> T,
    {
        // Outra chave que a do cache por URL: nunca se mistura com uma resposta inteira.
        let file = self.cache_file(&format!("{path_and_query}#reduzido"));
        let parse = |b: Vec<u8>| serde_json::from_slice::<T>(&b).ok();
        if let Some(t) = read_fresh(&file, ttl.duration()).and_then(parse) {
            return Ok(t);
        }
        match self.fetch(path_and_query).await {
            Ok(bytes) => {
                let raw: Value =
                    serde_json::from_slice(&bytes).map_err(|e| Error::Parse(e.to_string()))?;
                let t = reduce(raw);
                if let Ok(b) = serde_json::to_vec(&t) {
                    let _ = crate::util::write_atomic(&file, &b);
                }
                Ok(t)
            }
            Err(e @ (Error::Net(_) | Error::Http(_))) => {
                std::fs::read(&file).ok().and_then(parse).ok_or(e)
            }
            Err(e) => Err(e),
        }
    }

    /// Guarda no cache por URL uma resposta buscada com [`Dapi::fetch`] (quem buscou o dado de agora
    /// deixa a cópia para as telas).
    pub(crate) fn store(&self, path_and_query: &str, bytes: &[u8]) {
        let _ = crate::util::write_atomic(&self.cache_file(path_and_query), bytes);
    }

    fn cache_file(&self, path_and_query: &str) -> PathBuf {
        let mut h = DefaultHasher::new();
        path_and_query.hash(&mut h);
        self.cache_dir.join(format!("{:016x}.json", h.finish()))
    }

    // ---- Assets ----

    /// Heróis jogáveis, com o nome no idioma pedido (`steam::assets_language`).
    pub async fn heroes(&self, language: &str) -> Result<Vec<Hero>, Error> {
        let raw: Vec<Value> = self
            .get(
                &query(
                    "/v1/assets/heroes",
                    &[("language", language), ("only_active", "true")],
                ),
                Ttl::Assets,
            )
            .await?;
        let mut heroes: Vec<Hero> = raw.iter().filter_map(Hero::from_asset).collect();
        heroes.sort_by_key(|h| h.name.to_lowercase());
        Ok(heroes)
    }

    /// Elos (tiers 0–11) com nome, cor e imagem.
    pub async fn ranks(&self, language: &str) -> Result<Value, Error> {
        self.get(
            &query("/v1/assets/ranks", &[("language", language)]),
            Ttl::Assets,
        )
        .await
    }

    // ---- Estatística ----

    /// WR, partidas e médias de cada herói nos últimos `days` dias, na faixa de elo (média do lobby).
    pub async fn hero_stats(&self, badge: Badge, days: u32) -> Result<Vec<HeroStat>, Error> {
        self.hero_stats_in(Scope::normal(badge), days).await
    }

    /// [`Dapi::hero_stats`] no filtro `scope` (elo ou Street Brawl).
    pub async fn hero_stats_in(&self, scope: Scope, days: u32) -> Result<Vec<HeroStat>, Error> {
        self.get(
            &stats_query(
                "/v1/analytics/hero-stats",
                &[],
                day_floor_ago(days),
                scope,
                &[],
            ),
            Ttl::Stats,
        )
        .await
    }

    // ---- Jogador ----

    /// Dado do jogador: do cache (10 min) ou, com `refresh`, de novo ([`Dapi::get_refreshed`]).
    async fn player_get<T: DeserializeOwned>(&self, path: &str, refresh: bool) -> Result<T, Error> {
        if refresh {
            self.get_refreshed(path).await
        } else {
            self.get(path, Ttl::Player).await
        }
    }

    /// Elo atual (da última ranqueada). `None` para jogador protegido ou sem ranqueada.
    pub async fn player_rank(&self, account_id: u32) -> Result<Option<Value>, Error> {
        self.player_rank_in(account_id, false).await
    }

    /// [`Dapi::player_rank`]; com `refresh`, sem esperar a validade do cache.
    pub async fn player_rank_in(
        &self,
        account_id: u32,
        refresh: bool,
    ) -> Result<Option<Value>, Error> {
        match self
            .player_get(&format!("/v1/players/{account_id}/rank"), refresh)
            .await
        {
            Ok(v) => Ok(Some(v)),
            Err(Error::NotFound) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Histórico de partidas (o que o deadlock-api já tem; sem `force_refetch`).
    pub async fn match_history(&self, account_id: u32) -> Result<Vec<Value>, Error> {
        self.match_history_in(account_id, false).await
    }

    /// [`Dapi::match_history`]; com `refresh`, sem esperar a validade do cache. Para quem não é amigo
    /// de um bot do deadlock-api, partida nova só aparece quando eles a coletam (alguns minutos).
    pub async fn match_history_in(
        &self,
        account_id: u32,
        refresh: bool,
    ) -> Result<Vec<Value>, Error> {
        match self
            .player_get(&format!("/v1/players/{account_id}/match-history"), refresh)
            .await
        {
            Ok(v) => Ok(v),
            Err(Error::NotFound) => Ok(Vec::new()),
            Err(e) => Err(e),
        }
    }
}

/// Faixa de elo pela média do lobby (`average_badge`: dezena = tier 0–11, unidade = divisão 1–6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct Badge {
    pub min: u8,
    pub max: u8,
}

impl Badge {
    pub const ALL: Badge = Badge { min: 0, max: 116 };

    /// Do tier `tier` (0–11) para cima.
    pub fn from_tier(tier: u8) -> Badge {
        Badge {
            min: tier.min(11) * 10,
            max: 116,
        }
    }
}

/// Modo de jogo das estatísticas (`game_mode` do deadlock-api; `normal` é o padrão deles).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameMode {
    #[default]
    Normal,
    /// Street Brawl: 4 × 4, partidas de ~15 min (Σ`matches` do `hero-stats` / `total_matches` do
    /// `game-stats` ≈ 8 em 2026-12-03).
    StreetBrawl,
}

/// Fila das partidas do próprio jogador (Início e Perfil): todas, só ranqueadas, só casuais (sem
/// ranque) ou Street Brawl. No histórico: `game_mode` 1 = normal, 4 = Street Brawl; `match_mode`
/// 1 = sem ranque, 4 = ranqueada (2 = lobby privado, que só entra em "todas").
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Queue {
    #[default]
    All,
    Ranked,
    Casual,
    StreetBrawl,
}

impl Queue {
    /// Parâmetros de `/v1/players/hero-stats`. "Todas" não leva nada: o padrão deles (ranqueada e sem
    /// ranque do modo normal), a mesma URL de antes.
    pub fn params(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Queue::All => &[],
            Queue::Ranked => &[("match_mode", "ranked")],
            Queue::Casual => &[("match_mode", "unranked")],
            Queue::StreetBrawl => &[("game_mode", "street_brawl")],
        }
    }

    /// A fila de uma partida do histórico pelo `game_mode` e `match_mode` dela. `None`: lobby
    /// privado, bots… (só entram em "todas"). O mesmo que `queueOf` de `src/lib/queue/queue.ts`.
    pub fn of(game_mode: i64, match_mode: i64) -> Option<Queue> {
        match (game_mode, match_mode) {
            (4, _) => Some(Queue::StreetBrawl),
            (1, 4) => Some(Queue::Ranked),
            (1, 1) => Some(Queue::Casual),
            _ => None,
        }
    }
}

/// Filtro das estatísticas: elo (média do lobby) e modo de jogo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scope {
    pub badge: Badge,
    pub mode: GameMode,
}

impl Scope {
    pub fn normal(badge: Badge) -> Scope {
        Scope {
            badge,
            mode: GameMode::Normal,
        }
    }

    /// Do tier `tier` (0–11, configurações) para cima, no modo `mode`.
    pub fn new(tier: u8, mode: GameMode) -> Scope {
        Scope {
            badge: Badge::from_tier(tier),
            mode,
        }
    }

    /// Parâmetros do filtro. No modo normal, a faixa de elo, sem `game_mode` (é o padrão: as URLs e o
    /// cache continuam os de antes). No Street Brawl, só `game_mode=street_brawl`: o deadlock-api não
    /// guarda `average_badge` desse modo e responde 400 a qualquer filtro de elo.
    pub fn params(&self) -> Vec<(&'static str, String)> {
        match self.mode {
            GameMode::Normal => vec![
                ("min_average_badge", self.badge.min.to_string()),
                ("max_average_badge", self.badge.max.to_string()),
            ],
            GameMode::StreetBrawl => vec![("game_mode", "street_brawl".into())],
        }
    }
}

/// `path` com `head`, `min_unix_timestamp=since`, o filtro de [`Scope::params`] e `tail`, nessa ordem.
pub fn stats_query(
    path: &str,
    head: &[(&str, &str)],
    since: u64,
    scope: Scope,
    tail: &[(&str, &str)],
) -> String {
    let since = since.to_string();
    let filter = scope.params();
    let mut params: Vec<(&str, &str)> = head.to_vec();
    params.push(("min_unix_timestamp", &since));
    params.extend(filter.iter().map(|(k, v)| (*k, v.as_str())));
    params.extend_from_slice(tail);
    query(path, &params)
}

/// Herói, só o que a janela usa.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hero {
    pub id: u32,
    pub name: String,
    pub class_name: String,
    pub hero_type: Option<String>,
    pub icon: Option<String>,
    pub card: Option<String>,
}

impl Hero {
    fn from_asset(v: &Value) -> Option<Hero> {
        if v["disabled"].as_bool() == Some(true) || v["player_selectable"].as_bool() == Some(false)
        {
            return None;
        }
        let img = |k: &str| v["images"][k].as_str().map(String::from);
        Some(Hero {
            id: u32::try_from(v["id"].as_u64()?).ok()?,
            name: v["name"].as_str()?.to_string(),
            class_name: v["class_name"].as_str().unwrap_or_default().to_string(),
            hero_type: v["hero_type"].as_str().map(String::from),
            icon: img("icon_image_small_webp").or_else(|| img("icon_image_small")),
            card: img("icon_hero_card_webp").or_else(|| img("icon_hero_card")),
        })
    }
}

/// Linha de `/v1/analytics/hero-stats` (só os campos usados).
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct HeroStat {
    pub hero_id: u32,
    pub wins: u64,
    pub losses: u64,
    pub matches: u64,
    #[serde(default)]
    pub total_kills: u64,
    #[serde(default)]
    pub total_deaths: u64,
    #[serde(default)]
    pub total_assists: u64,
    #[serde(default)]
    pub total_net_worth: u64,
}

/// Monta `path?k=v&…` (valores codificados).
pub fn query(path: &str, params: &[(&str, &str)]) -> String {
    let mut out = path.to_string();
    for (i, (k, v)) in params.iter().enumerate() {
        out.push(if i == 0 { '?' } else { '&' });
        out.push_str(k);
        out.push('=');
        out.push_str(&encode(v));
    }
    out
}

fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b',') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Início do dia (UTC) de `days` dias atrás: a mesma URL o dia todo, então o cache acerta.
fn day_floor_ago(days: u32) -> u64 {
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let day = 86_400;
    (now / day).saturating_sub(u64::from(days)) * day
}

fn read_fresh(file: &std::path::Path, ttl: Duration) -> Option<Vec<u8>> {
    let age = std::fs::metadata(file)
        .ok()?
        .modified()
        .ok()?
        .elapsed()
        .ok()?;
    (age < ttl).then(|| std::fs::read(file).ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_queries() {
        assert_eq!(
            query("/v1/x", &[("a", "1"), ("b", "c d")]),
            "/v1/x?a=1&b=c%20d"
        );
        assert_eq!(query("/v1/x", &[]), "/v1/x");
    }

    #[test]
    fn day_floor_is_stable() {
        let a = day_floor_ago(30);
        assert_eq!(a % 86_400, 0);
        assert_eq!(a, day_floor_ago(30));
    }

    #[test]
    fn badge_from_tier() {
        assert_eq!(Badge::from_tier(7), Badge { min: 70, max: 116 });
        assert_eq!(Badge::from_tier(99).min, 110);
    }

    #[test]
    fn scope_filters_badge_or_mode() {
        // Modo normal: a mesma URL de antes (sem `game_mode`).
        assert_eq!(
            stats_query(
                "/v1/x",
                &[("hero_id", "1")],
                86_400,
                Scope::new(6, GameMode::Normal),
                &[("bucket", "b")]
            ),
            "/v1/x?hero_id=1&min_unix_timestamp=86400&min_average_badge=60&max_average_badge=116&bucket=b"
        );
        // Street Brawl: sem filtro de elo (o deadlock-api recusa).
        assert_eq!(
            stats_query("/v1/x", &[], 0, Scope::new(6, GameMode::StreetBrawl), &[]),
            "/v1/x?min_unix_timestamp=0&game_mode=street_brawl"
        );
        assert_eq!(
            serde_json::to_string(&GameMode::StreetBrawl).unwrap(),
            "\"street_brawl\""
        );
    }

    #[test]
    fn queue_params() {
        assert!(Queue::All.params().is_empty());
        assert_eq!(Queue::Casual.params(), &[("match_mode", "unranked")]);
        assert_eq!(
            serde_json::from_str::<Queue>("\"street_brawl\"").unwrap(),
            Queue::StreetBrawl
        );
    }

    #[test]
    fn queue_of_history_row() {
        assert_eq!(Queue::of(1, 4), Some(Queue::Ranked));
        assert_eq!(Queue::of(1, 1), Some(Queue::Casual));
        assert_eq!(Queue::of(4, 1), Some(Queue::StreetBrawl));
        assert_eq!(Queue::of(1, 2), None); // lobby privado
        assert_eq!(Queue::of(0, 0), None);
    }

    #[test]
    fn hero_from_asset_skips_disabled() {
        let v: Value = serde_json::json!({"id": 1, "name": "Infernus", "class_name": "hero_inferno",
            "images": {"icon_image_small_webp": "x.webp"}, "player_selectable": true, "disabled": false});
        let h = Hero::from_asset(&v).unwrap();
        assert_eq!(h.icon.as_deref(), Some("x.webp"));
        let off: Value = serde_json::json!({"id": 2, "name": "X", "disabled": true});
        assert!(Hero::from_asset(&off).is_none());
    }
}
