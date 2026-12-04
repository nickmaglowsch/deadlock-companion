//! Estado da partida pelo console do jogo, **só leitura** de um arquivo de texto.
//!
//! Com a opção de inicialização `-condebug` (Steam → Deadlock → Propriedades → Opções de
//! inicialização), o Deadlock grava o console em `<pasta do jogo>/game/citadel/console.log`. O app
//! nunca liga essa opção sozinho (não mexe na configuração da Steam): só ensina e confere se o
//! arquivo está sendo escrito. Nada no processo do jogo.
//!
//! Linhas usadas (formatos conferidos em logs reais publicados no GitHub: `hideouthq/hideout`,
//! `deadlock-mod-manager`, `lulzsun/RePlays`, `Jelloge/Deadlock-Rich-Presence`):
//! ```text
//! 11/29 01:19:33 [Server] Created physics for dl_hideout
//! 11/29 01:19:33 [HostStateManager] Host activate: Loading (dl_hideout)
//! 11/29 01:19:33 ChangeGameState: HeroSelection (3)          ← servidor local (base, bots)
//! 10/28 04:34:43 OnGameStateChanged: GameInProgress (7)      ← cliente na partida
//! 11/29 01:19:34 [Server] Loaded hero 298/hero_inferno
//! … VMDL Camera Pose Success! … models/heroes/<herói>/…
//! [Client] CL:  Connected to '<endereço>'
//! [Client] Disconnecting from server: <motivo>
//! [Client] Map: "<mapa>"
//! Lobby <id> for Match <id> created|destroyed
//! ```
//! A base (`dl_hideout`) passa por todas as fases sozinha ao carregar: lá elas não contam.

use crate::app::Shared;
use serde::Serialize;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};
use tauri::{AppHandle, Emitter, Manager};

/// Evento para as janelas (`GameState`).
pub const EVENT: &str = "game-state";
/// Leitura do console com o jogo aberto.
const POLL: Duration = Duration::from_secs(1);
/// Com o overlay na tela: a janela do jogo é conferida mais vezes (posição e foco).
const POLL_OVERLAY: Duration = Duration::from_millis(500);
/// Jogo fechado: só confere se o arquivo existe (para a dica nas configurações).
const POLL_IDLE: Duration = Duration::from_secs(3);
/// Ao abrir o arquivo, só o fim é lido (uma partida escreve vários MB).
const RESYNC: u64 = 8 * 1024 * 1024;
/// Maior pedaço lido de uma vez.
const MAX_CHUNK: u64 = 4 * 1024 * 1024;
/// Jogo aberto há menos que isto e sem console: ainda esperando (não é falta do `-condebug`).
const GRACE: Duration = Duration::from_secs(60);
/// Console escrito há menos que isto, com o jogo aberto: `-condebug` ativo.
const RECENT: Duration = Duration::from_secs(30 * 60);

/// Mapas da base (fora de partida).
const HIDEOUT_MAPS: [&str; 1] = ["dl_hideout"];

/// Caminho do console dentro da pasta do jogo.
pub fn log_path(game_dir: &Path) -> PathBuf {
    game_dir.join("game").join("citadel").join("console.log")
}

/// Fase da partida (nomes do jogo agrupados).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    /// Menu, jogo fechado ou nada lido.
    #[default]
    Idle,
    /// Na base (`dl_hideout`).
    Hideout,
    /// Partida montada, esperando jogadores ou o mapa.
    Loading,
    HeroSelection,
    MatchIntro,
    InProgress,
    PostGame,
}

impl Phase {
    /// Nome do jogo (`GameInProgress`) → fase. Nomes desconhecidos são ignorados.
    fn from_state(name: &str) -> Option<Phase> {
        Some(match name.to_ascii_lowercase().as_str() {
            "init" | "waitingforplayerstojoin" | "waitformaptoload" | "pregamewait" => {
                Phase::Loading
            }
            "heroselection" => Phase::HeroSelection,
            "matchintro" => Phase::MatchIntro,
            "gameinprogress" | "inprogress" => Phase::InProgress,
            "postgame" | "end" | "gameover" => Phase::PostGame,
            _ => return None,
        })
    }

    /// Dentro de uma partida (antes do fim).
    pub fn in_match(self) -> bool {
        matches!(
            self,
            Phase::Loading | Phase::HeroSelection | Phase::MatchIntro | Phase::InProgress
        )
    }
}

/// O que se sabe do `-condebug`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LogStatus {
    /// Pasta do jogo não encontrada.
    #[default]
    NoDir,
    /// Jogo fechado e nenhum console: não dá para saber.
    Off,
    /// Jogo fechado, mas o console existe (o `-condebug` já foi usado).
    Found,
    /// Jogo recém-aberto, console ainda não escrito.
    Waiting,
    /// Jogo aberto e o console sendo escrito.
    Active,
    /// Jogo aberto e nada de console: falta o `-condebug`.
    Missing,
}

/// Estado mandado às janelas (evento `game-state` e comando `get_game_state`).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameState {
    pub phase: Phase,
    /// Herói do jogador (id do deadlock-api), se reconhecido.
    pub hero_id: Option<u32>,
    /// Nome interno do herói como apareceu no console (`hero_inferno`).
    pub hero_key: Option<String>,
    pub in_match: bool,
    /// Início da fase atual, em ms Unix (estimado pelo horário das linhas).
    pub since: Option<u64>,
    pub map: Option<String>,
    pub log: LogStatus,
}

// ---------------------------------------------------------------------------------------------
// Leitura das linhas

/// Uma linha do console que interessa.
#[derive(Debug, PartialEq)]
enum Line<'a> {
    State(&'a str),
    /// `camera`: veio do modelo carregado pelo cliente (mais confiável que o `Loaded hero`).
    Hero {
        key: &'a str,
        camera: bool,
    },
    Connected(&'a str),
    Disconnected(&'a str),
    Map(&'a str),
    Lobby {
        match_id: Option<u64>,
        created: bool,
    },
    Menu,
    Shutdown,
}

/// Texto depois de `pat`, se houver.
fn after<'a>(line: &'a str, pat: &str) -> Option<&'a str> {
    line.split_once(pat).map(|(_, rest)| rest)
}

/// Começo de `s` com letras, dígitos e `_`.
fn word(s: &str) -> &str {
    let end = s
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(s.len());
    &s[..end]
}

fn classify(line: &str) -> Option<Line<'_>> {
    // Barato primeiro: a maior parte do console é ruído do motor.
    if let Some(rest) =
        after(line, "OnGameStateChanged:").or_else(|| after(line, "ChangeGameState:"))
    {
        let name = word(rest.trim_start());
        return (!name.is_empty()).then_some(Line::State(name));
    }
    if let Some(rest) = after(line, "Loaded hero ") {
        let key = word(after(rest, "/")?);
        return key
            .starts_with("hero_")
            .then_some(Line::Hero { key, camera: false });
    }
    if line.contains("VMDL Camera Pose Success!") {
        let rest = after(line, "models/heroes")?;
        // `heroes_wip/`, `heroes_staging/`.
        let rest = &rest[rest.find('/')? + 1..];
        let key = word(rest);
        return (!key.is_empty()).then_some(Line::Hero { key, camera: true });
    }
    if let Some(rest) = after(line, "Connected to '") {
        return Some(Line::Connected(rest.split('\'').next()?));
    }
    if let Some(rest) = after(line, "Disconnecting from server:") {
        return Some(Line::Disconnected(
            rest.split_whitespace().next().unwrap_or_default(),
        ));
    }
    if let Some(rest) = after(line, "[Client] Map:") {
        return Some(Line::Map(rest.trim().trim_matches('"')));
    }
    if let Some(rest) = after(line, "Created physics for ") {
        return Some(Line::Map(rest.split_whitespace().next()?));
    }
    if let Some(rest) = after(line, "Host activate:") {
        let inner = &rest[rest.rfind('(')? + 1..];
        return Some(Line::Map(inner.split(')').next()?.trim()));
    }
    if let Some(rest) = after(line, "Lobby ")
        && let Some(rest) = after(rest, " for Match ")
    {
        let mut parts = rest.split_whitespace();
        let match_id = parts.next().and_then(|m| m.parse().ok());
        return match parts.next() {
            Some("created") => Some(Line::Lobby {
                match_id,
                created: true,
            }),
            Some("destroyed") => Some(Line::Lobby {
                match_id,
                created: false,
            }),
            _ => None,
        };
    }
    if let Some(rest) = after(line, "LoopMode:") {
        return (rest.trim_start().starts_with("menu")).then_some(Line::Menu);
    }
    if line.contains("Dispatching EventAppShutdown_t") || line.contains("Source2Shutdown") {
        return Some(Line::Shutdown);
    }
    None
}

/// Horário no começo da linha (`MM/DD HH:MM:SS` ou só `HH:MM:SS`), em segundos. Só serve para
/// diferenças entre linhas do mesmo arquivo (sem ano nem fuso: os dois lados têm o mesmo).
fn line_clock(line: &str) -> Option<u64> {
    let b = line.as_bytes();
    let num = |i: usize| -> Option<u64> {
        let (a, c) = (*b.get(i)?, *b.get(i + 1)?);
        (a.is_ascii_digit() && c.is_ascii_digit()).then(|| u64::from((a - b'0') * 10 + c - b'0'))
    };
    let time = |i: usize| -> Option<u64> {
        (b.get(i + 2) == Some(&b':') && b.get(i + 5) == Some(&b':'))
            .then_some(())
            .and_then(|()| Some(num(i)? * 3600 + num(i + 3)? * 60 + num(i + 6)?))
    };
    if b.get(2) == Some(&b'/') {
        // Dias até o começo de cada mês (ano sem 29/2: só a virada de fevereiro sai torta).
        const DAYS: [u64; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
        let (month, day) = (num(0)?, num(3)?);
        let start = *DAYS.get(usize::try_from(month.checked_sub(1)?).ok()?)?;
        return Some((start + day) * 86_400 + time(6)?);
    }
    time(0)
}

/// Estado montado linha a linha.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Parser {
    pub phase: Phase,
    /// Início da fase, em ms Unix.
    pub since: Option<u64>,
    pub hero: Option<String>,
    hero_from_camera: bool,
    pub map: Option<String>,
    pub match_id: Option<u64>,
}

impl Parser {
    fn in_hideout(&self) -> bool {
        self.map
            .as_deref()
            .is_some_and(|m| HIDEOUT_MAPS.contains(&m))
    }

    fn set_phase(&mut self, phase: Phase, wall: u64) {
        if self.phase != phase {
            self.phase = phase;
            self.since = Some(wall);
        }
    }

    /// Fim da partida por desconexão ou volta ao menu.
    fn leave(&mut self, wall: u64) {
        match self.phase {
            Phase::InProgress => self.set_phase(Phase::PostGame, wall),
            p if p.in_match() => self.set_phase(Phase::Idle, wall),
            _ => {}
        }
    }

    fn new_match(&mut self) {
        self.hero = None;
        self.hero_from_camera = false;
        if self.in_hideout() {
            self.map = None;
        }
    }

    /// Uma linha, com a hora (ms Unix) em que ela foi escrita. `true` = algo mudou.
    pub fn feed(&mut self, line: &str, wall: u64) -> bool {
        let Some(ev) = classify(line) else {
            return false;
        };
        let before = self.clone();
        match ev {
            Line::State(name) => {
                if !self.in_hideout()
                    && let Some(p) = Phase::from_state(name)
                {
                    self.set_phase(p, wall);
                }
            }
            Line::Hero { key, camera } => {
                if !self.in_hideout() && (camera || (!self.hero_from_camera && self.hero.is_none()))
                {
                    self.hero = Some(key.to_ascii_lowercase());
                    self.hero_from_camera |= camera;
                }
            }
            Line::Connected(addr) => {
                if !addr.to_ascii_lowercase().contains("loopback") && !self.phase.in_match() {
                    self.new_match();
                    self.set_phase(Phase::Loading, wall);
                }
            }
            Line::Disconnected(reason) => {
                let reason = reason.to_ascii_uppercase();
                if reason.contains("EXITING") {
                    *self = Parser::default();
                } else if !reason.contains("LOOPDEACTIVATE") {
                    self.leave(wall);
                }
            }
            Line::Map(name) => {
                let name = name.trim().to_ascii_lowercase();
                if !name.is_empty() && name != "<empty>" {
                    if HIDEOUT_MAPS.contains(&name.as_str()) {
                        self.hero = None;
                        self.hero_from_camera = false;
                        self.set_phase(Phase::Hideout, wall);
                    }
                    self.map = Some(name);
                }
            }
            Line::Lobby { match_id, created } => {
                if created {
                    if match_id != self.match_id || !self.phase.in_match() {
                        self.new_match();
                    }
                    self.match_id = match_id;
                    if !self.phase.in_match() {
                        self.set_phase(Phase::Loading, wall);
                    }
                } else {
                    self.match_id = None;
                    self.leave(wall);
                }
            }
            Line::Menu => self.leave(wall),
            Line::Shutdown => *self = Parser::default(),
        }
        *self != before
    }

    /// Um pedaço do console. As horas das linhas são acertadas pela última: ela foi escrita em
    /// `written` (ms Unix, a data de modificação do arquivo). Assim, ao abrir no meio da partida,
    /// o relógio sai do horário da linha `GameInProgress`, não da hora da leitura.
    pub fn feed_chunk(&mut self, text: &str, written: u64) -> bool {
        let last = text.lines().rev().find_map(line_clock);
        let mut changed = false;
        for line in text.lines() {
            let wall = match (line_clock(line), last) {
                (Some(c), Some(l)) => written.saturating_sub(l.saturating_sub(c) * 1000),
                _ => written,
            };
            changed |= self.feed(line, wall);
        }
        changed
    }
}

// ---------------------------------------------------------------------------------------------
// Arquivo

/// Leitura do fim do arquivo, como `tail -f`.
#[derive(Default)]
struct Tail {
    path: Option<PathBuf>,
    created: Option<SystemTime>,
    offset: u64,
    /// Começo de uma linha ainda sem `\n`.
    carry: Vec<u8>,
}

/// Leitura nova: o texto (só linhas completas), se o arquivo recomeçou e quando foi escrito.
struct Chunk {
    text: String,
    reset: bool,
    written: u64,
    len: u64,
}

fn unix_ms(t: SystemTime) -> u64 {
    t.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

impl Tail {
    /// O que foi escrito desde a última leitura. `None` = sem arquivo.
    fn read(&mut self, path: &Path) -> Option<Chunk> {
        let meta = std::fs::metadata(path).ok()?;
        let len = meta.len();
        let created = meta.created().ok();
        let written = meta.modified().map_or(0, unix_ms);
        // Outro arquivo, recriado (o jogo começa um novo a cada abertura) ou truncado.
        let reset =
            self.path.as_deref() != Some(path) || self.created != created || len < self.offset;
        let mut skip_partial = false;
        if reset {
            self.path = Some(path.to_path_buf());
            self.created = created;
            self.offset = len.saturating_sub(RESYNC);
            self.carry.clear();
            skip_partial = self.offset > 0;
        }
        let mut text = String::new();
        if len > self.offset {
            // O `File::open` do Rust divide leitura e escrita: o jogo continua escrevendo.
            let mut f = std::fs::File::open(path).ok()?;
            f.seek(SeekFrom::Start(self.offset)).ok()?;
            let mut buf = Vec::new();
            f.take((len - self.offset).min(MAX_CHUNK))
                .read_to_end(&mut buf)
                .ok()?;
            self.offset += buf.len() as u64;
            self.carry.extend_from_slice(&buf);
            if skip_partial {
                // Começou no meio de uma linha.
                let cut = self
                    .carry
                    .iter()
                    .position(|&b| b == b'\n')
                    .map_or(0, |i| i + 1);
                self.carry.drain(..cut);
            }
            if let Some(end) = self.carry.iter().rposition(|&b| b == b'\n') {
                let full: Vec<u8> = self.carry.drain(..=end).collect();
                text = String::from_utf8_lossy(&full).into_owned();
            }
        }
        Some(Chunk {
            text,
            reset,
            written,
            len,
        })
    }
}

// ---------------------------------------------------------------------------------------------
// Laço

/// Último estado (para o comando e para a janela do overlay que acabou de abrir).
static CURRENT: Mutex<Option<GameState>> = Mutex::new(None);

pub fn current() -> GameState {
    CURRENT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_default()
}

#[tauri::command]
pub fn get_game_state() -> GameState {
    current()
}

/// Nome interno (`hero_inferno`, ou a pasta do modelo, `inferno`) → id do herói.
fn hero_id(key: &str, by_class: &HashMap<String, u32>) -> Option<u32> {
    let key = key.to_ascii_lowercase();
    let bare = key.strip_prefix("hero_").unwrap_or(&key);
    let mut tries = vec![format!("hero_{bare}")];
    // Variantes da pasta do modelo (`mirage_v2`).
    if let Some((head, _)) = bare.rsplit_once('_') {
        tries.push(format!("hero_{head}"));
    }
    tries.into_iter().find_map(|k| by_class.get(&k).copied())
}

/// Tudo o que o laço guarda entre uma volta e outra.
#[derive(Default)]
struct Watch {
    tail: Tail,
    parser: Parser,
    /// Quando o app viu o jogo abrir (ou o app abriu com ele aberto).
    running_since: Option<(Instant, SystemTime)>,
    /// O arquivo cresceu enquanto o jogo estava aberto.
    grew: bool,
    last_len: Option<u64>,
}

impl Watch {
    /// Uma volta: lê o console (com o jogo aberto) e devolve o estado.
    fn step(&mut self, running: bool, dir: Option<&Path>) -> GameState {
        let Some(dir) = dir else {
            *self = Watch::default();
            return GameState::default();
        };
        let path = log_path(dir);
        if !running {
            *self = Watch::default();
            let log = if path.is_file() {
                LogStatus::Found
            } else {
                LogStatus::Off
            };
            return GameState {
                log,
                ..Default::default()
            };
        }
        let (started, started_wall) = *self
            .running_since
            .get_or_insert_with(|| (Instant::now(), SystemTime::now()));
        let mut written = None;
        if let Some(chunk) = self.tail.read(&path) {
            if chunk.reset {
                self.parser = Parser::default();
            } else if self.last_len.is_some_and(|l| chunk.len > l) {
                self.grew = true;
            }
            self.last_len = Some(chunk.len);
            self.parser.feed_chunk(&chunk.text, chunk.written);
            written = Some(chunk.written);
        }
        let start_ms = unix_ms(started_wall);
        let now_ms = unix_ms(SystemTime::now());
        let log = match written {
            Some(w)
                if self.grew
                    || w + 120_000 >= start_ms
                    || now_ms.saturating_sub(w) < RECENT.as_millis() as u64 =>
            {
                LogStatus::Active
            }
            _ if started.elapsed() < GRACE => LogStatus::Waiting,
            _ => LogStatus::Missing,
        };
        let p = &self.parser;
        GameState {
            phase: p.phase,
            hero_id: None,
            hero_key: p.hero.clone(),
            in_match: p.phase.in_match() && log == LogStatus::Active,
            since: p.since,
            map: p.map.clone(),
            log,
        }
    }
}

/// Laço do console e do overlay. Lê o console a cada segundo só com o jogo aberto.
pub async fn watcher(app: AppHandle) {
    let shared = app.state::<Arc<Shared>>().inner().clone();
    let watch = Arc::new(Mutex::new(Watch::default()));
    let mut heroes: HashMap<String, u32> = HashMap::new();
    let mut last: Option<GameState> = None;
    loop {
        let (running, dir) = {
            let st = shared.status.lock().await;
            (st.steam.game_running, st.steam.game_dir.clone())
        };
        let w = watch.clone();
        let mut state = tauri::async_runtime::spawn_blocking(move || {
            w.lock()
                .unwrap_or_else(|e| e.into_inner())
                .step(running, dir.as_deref())
        })
        .await
        .unwrap_or_default();
        if let Some(key) = state.hero_key.as_deref() {
            if hero_id(key, &heroes).is_none() && heroes.is_empty() {
                let lang = shared.assets_language();
                if let Ok(list) = shared.dapi.heroes(lang).await {
                    heroes = list.into_iter().map(|h| (h.class_name, h.id)).collect();
                }
            }
            state.hero_id = hero_id(key, &heroes);
        }
        if last.as_ref() != Some(&state) {
            *CURRENT.lock().unwrap_or_else(|e| e.into_inner()) = Some(state.clone());
            let _ = app.emit(EVENT, &state);
            last = Some(state.clone());
        }
        let settings = shared.settings.lock().await.overlay.clone();
        let overlay = crate::overlay::tick(&app, &settings, &state).await;
        tokio::time::sleep(if overlay {
            POLL_OVERLAY
        } else if running {
            POLL
        } else {
            POLL_IDLE
        })
        .await;
    }
}

// ---------------------------------------------------------------------------------------------
// Diagnóstico (`cargo run -- --gamelog [caminho]`)

/// Lê um `console.log` inteiro e mostra cada mudança de estado. Sem caminho, o da pasta do jogo.
pub fn cli(path: Option<&str>) {
    let path = match path {
        Some(p) => PathBuf::from(p),
        None => match crate::steam::read().game_dir {
            Some(d) => log_path(&d),
            None => {
                println!(
                    "Pasta do Deadlock não encontrada; passe o caminho: --gamelog <console.log>"
                );
                return;
            }
        },
    };
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) => {
            println!("{}: {e}", path.display());
            println!(
                "Sem console.log: ponha -condebug nas opções de inicialização do Deadlock \
                 (Steam → Deadlock → Propriedades) e jogue uma partida."
            );
            return;
        }
    };
    let text = String::from_utf8_lossy(&bytes);
    println!("{} ({} KB)", path.display(), bytes.len() / 1024);
    let mut p = Parser::default();
    let mut changes = 0;
    for line in text.lines() {
        if p.feed(line, 0) {
            changes += 1;
            let clock = line.get(..14).filter(|_| line_clock(line).is_some());
            println!(
                "{:<14}  fase={:?}  partida={}  herói={}  mapa={}  match={}",
                clock.unwrap_or("?"),
                p.phase,
                p.phase.in_match(),
                p.hero.as_deref().unwrap_or("—"),
                p.map.as_deref().unwrap_or("—"),
                p.match_id.map_or("—".into(), |m| m.to_string()),
            );
        }
    }
    println!("{changes} mudanças de estado.");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Trecho real (base, `hideouthq/hideout`) seguido de uma partida no formato do cliente.
    const LOG: &str = "\
11/29 01:19:33 [Server] Created physics for dl_hideout
11/29 01:19:33 [HostStateManager] Host activate: Loading (dl_hideout)
11/29 01:19:33 ChangeGameState: WaitingForPlayersToJoin (2)
11/29 01:19:33 ChangeGameState: HeroSelection (3)
11/29 01:19:33 ChangeGameState: GameInProgress (7)
11/29 01:19:33 [Client] Created physics for dl_hideout
11/29 01:19:33 OnGameStateChanged: GameInProgress (7)
11/29 01:19:34 [Server] Loaded hero 298/hero_inferno
11/29 01:25:00 [GCClient] Send msg 9010 (k_EMsgClientToGCStartMatchmaking), 263 bytes
11/29 01:26:06 Lobby 102014987589037612 for Match 97003070 created
11/29 01:26:10 [Client] CL:  Connected to '=[A:1:123:4567]:0'
11/29 01:26:12 [Client] Map: \"street_test\"
11/29 01:26:30 OnGameStateChanged: HeroSelection (3)
11/29 01:27:00 OnGameStateChanged: MatchIntro (4)
11/29 01:27:01 VMDL Camera Pose Success! models/heroes_staging/haze/haze.vmdl
11/29 01:27:40 OnGameStateChanged: GameInProgress (7)
";

    #[test]
    fn classifies_real_lines() {
        assert_eq!(
            classify("10/28 04:34:43 OnGameStateChanged: GameInProgress (7)"),
            Some(Line::State("GameInProgress"))
        );
        assert_eq!(
            classify("11/29 01:19:33 ChangeGameState: HeroSelection (3)"),
            Some(Line::State("HeroSelection"))
        );
        assert_eq!(
            classify("11/29 01:19:34 [Server] Loaded hero 298/hero_inferno"),
            Some(Line::Hero {
                key: "hero_inferno",
                camera: false
            })
        );
        assert_eq!(
            classify("x VMDL Camera Pose Success! models/heroes_wip/mirage_v2/mirage.vmdl"),
            Some(Line::Hero {
                key: "mirage_v2",
                camera: true
            })
        );
        assert_eq!(
            classify("[Client] CL:  Connected to 'loopback:0'"),
            Some(Line::Connected("loopback:0"))
        );
        assert_eq!(
            classify("[Client] Disconnecting from server: NETWORK_DISCONNECT_EXITING"),
            Some(Line::Disconnected("NETWORK_DISCONNECT_EXITING"))
        );
        assert_eq!(
            classify("[HostStateManager] Host activate: Loading (dl_hideout)"),
            Some(Line::Map("dl_hideout"))
        );
        assert_eq!(
            classify("[Client] Map: \"street_test\""),
            Some(Line::Map("street_test"))
        );
        assert_eq!(
            classify("Lobby 1 for Match 97003070 destroyed"),
            Some(Line::Lobby {
                match_id: Some(97_003_070),
                created: false
            })
        );
        assert_eq!(
            classify("PREDMAP: C_CitadelPlayerPawn has inert DEFINE_PRED_OVERRIDE_RECURSIVE"),
            None
        );
    }

    #[test]
    fn hideout_states_do_not_count() {
        let mut p = Parser::default();
        let hideout: String = LOG.lines().take(8).map(|l| format!("{l}\n")).collect();
        p.feed_chunk(&hideout, 1_000_000);
        assert_eq!(p.phase, Phase::Hideout);
        assert!(!p.phase.in_match());
        assert_eq!(p.hero, None);
    }

    #[test]
    fn follows_a_match() {
        let mut p = Parser::default();
        // Escrito há pouco: a última linha (01:27:40) vale `written`.
        let written = 10_000_000;
        p.feed_chunk(LOG, written);
        assert_eq!(p.phase, Phase::InProgress);
        assert!(p.phase.in_match());
        assert_eq!(p.hero.as_deref(), Some("haze"));
        assert_eq!(p.map.as_deref(), Some("street_test"));
        assert_eq!(p.match_id, Some(97_003_070));
        assert_eq!(p.since, Some(written));

        // 30 s de partida antes da última linha.
        let mut q = Parser::default();
        q.feed_chunk(
            &format!("{LOG}11/29 01:28:10 [Client] something else\n"),
            written,
        );
        assert_eq!(q.since, Some(written - 30_000));

        // Fim: `PostGame`, depois a base.
        p.feed("11/29 02:00:00 OnGameStateChanged: PostGame (8)", 1);
        assert_eq!(p.phase, Phase::PostGame);
        p.feed(
            "11/29 02:01:00 [Client] Disconnecting from server: NETWORK_DISCONNECT_DISCONNECT_BY_USER",
            2,
        );
        assert_eq!(p.phase, Phase::PostGame);
        p.feed("11/29 02:01:05 [Server] Created physics for dl_hideout", 3);
        assert_eq!(p.phase, Phase::Hideout);
    }

    #[test]
    fn loaded_hero_only_without_camera() {
        let mut p = Parser::default();
        p.feed("[Client] CL:  Connected to '1.2.3.4:27015'", 0);
        p.feed("[Server] Loaded hero 1/hero_atlas", 0);
        p.feed("[Server] Loaded hero 2/hero_bebop", 0);
        assert_eq!(p.hero.as_deref(), Some("hero_atlas"));
        p.feed(
            "VMDL Camera Pose Success! models/heroes/wraith/wraith.vmdl",
            0,
        );
        assert_eq!(p.hero.as_deref(), Some("wraith"));
    }

    #[test]
    fn leaving_early_and_closing() {
        let mut p = Parser::default();
        p.feed("Lobby 5 for Match 6 created", 0);
        assert_eq!(p.phase, Phase::Loading);
        p.feed("OnGameStateChanged: HeroSelection (3)", 0);
        p.feed("Lobby 5 for Match 6 destroyed", 0);
        assert_eq!(p.phase, Phase::Idle);
        p.feed("OnGameStateChanged: GameInProgress (7)", 0);
        p.feed("Dispatching EventAppShutdown_t", 0);
        assert_eq!(p, Parser::default());
    }

    #[test]
    fn clocks() {
        assert_eq!(line_clock("01/01 00:00:10 x"), Some(86_400 + 10));
        assert_eq!(
            line_clock("12/01 00:00:00 x").unwrap() - line_clock("11/30 23:59:59 x").unwrap(),
            1
        );
        assert_eq!(
            line_clock("04:25:53 ChangeGameState"),
            Some(4 * 3600 + 25 * 60 + 53)
        );
        assert_eq!(line_clock("PREDMAP"), None);
        assert_eq!(line_clock("13/01 00:00:00"), None);
    }

    #[test]
    fn maps_hero_keys() {
        let by_class: HashMap<String, u32> =
            [("hero_inferno".to_string(), 1), ("hero_mirage".into(), 2)]
                .into_iter()
                .collect();
        assert_eq!(hero_id("hero_inferno", &by_class), Some(1));
        assert_eq!(hero_id("inferno", &by_class), Some(1));
        assert_eq!(hero_id("mirage_v2", &by_class), Some(2));
        assert_eq!(hero_id("nobody", &by_class), None);
    }

    #[test]
    fn tail_reads_new_lines_and_restarts() {
        let dir = std::env::temp_dir().join(format!("dc-gamelog-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("console.log");
        std::fs::write(&path, "a\nb\npartial").unwrap();
        let mut t = Tail::default();
        let c = t.read(&path).unwrap();
        assert!(c.reset);
        assert_eq!(c.text, "a\nb\n");
        {
            use std::io::Write;
            let mut f = std::fs::OpenOptions::new()
                .append(true)
                .open(&path)
                .unwrap();
            f.write_all(b" line\nc\n").unwrap();
        }
        let c = t.read(&path).unwrap();
        assert!(!c.reset);
        assert_eq!(c.text, "partial line\nc\n");
        // Truncado (jogo aberto de novo).
        std::fs::write(&path, "x\n").unwrap();
        let c = t.read(&path).unwrap();
        assert!(c.reset);
        assert_eq!(c.text, "x\n");
        assert!(t.read(&dir.join("nada.log")).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn watch_reports_condebug() {
        let mut w = Watch::default();
        assert_eq!(w.step(false, None).log, LogStatus::NoDir);
        let dir = std::env::temp_dir().join(format!("dc-watch-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("game").join("citadel")).unwrap();
        assert_eq!(w.step(false, Some(&dir)).log, LogStatus::Off);
        assert_eq!(w.step(true, Some(&dir)).log, LogStatus::Waiting);
        std::fs::write(log_path(&dir), LOG).unwrap();
        let s = w.step(true, Some(&dir));
        assert_eq!(s.log, LogStatus::Active);
        assert!(s.in_match);
        assert_eq!(s.phase, Phase::InProgress);
        assert_eq!(w.step(false, Some(&dir)).log, LogStatus::Found);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
