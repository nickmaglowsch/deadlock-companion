//! Timers manuais do overlay (F5 do PLAN.md): o jogador aperta uma tecla quando a urna aparece,
//! quando limpa um acampamento ou quando o Mid Boss morre, e o overlay conta até a volta. Igual ao
//! timer de feitiço do lobby-companion. **Desligado por padrão** (`overlay.timers.enabled`).
//!
//! - O app não descobre nada sozinho: a contagem começa no aperto da tecla, com os tempos de
//!   [`Kind::seconds`].
//! - A tecla é lida com `GetAsyncKeyState` (só o estado do teclado, nada no processo do jogo; nunca
//!   mandamos tecla nem registramos atalho global). O jogo recebe a tecla normalmente: por isso o
//!   padrão é F8–F11, sem uso no jogo. Só conta com o jogo em primeiro plano, numa partida, com o
//!   overlay ligado.
//! - Apertar a mesma tecla de novo em até [`UNDO_MS`] desfaz a contagem (tecla apertada sem querer).
//!
//! Tempos conferidos na deadlock.wiki em 2026-12-03 (páginas `Soul_Urn`, `Neutral_Creeps` e
//! `Mid-Boss`; os acampamentos com o patch de 29/11/2026).

use crate::overlay::LABEL;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

/// Evento para a janela do overlay: as contagens de agora (`Vec<Timer>`).
pub const EVENT: &str = "overlay-timers";
/// Segundo aperto da mesma tecla dentro deste intervalo desfaz a contagem.
pub const UNDO_MS: u64 = 3_000;
/// Depois de zerar, a contagem fica na tela como "pronto" por este tempo.
pub const READY_MS: u64 = 15_000;
/// Leitura do teclado (só com a partida e os timers ligados).
const KEY_POLL: Duration = Duration::from_millis(20);

/// O que está voltando.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// Urna de almas: volta 5 min depois de aparecer (se alguém ainda a carrega, só depois da entrega).
    Urn,
    /// Acampamentos ("Haunts"): voltam um tempo depois do último monstro morrer.
    SmallCamp,
    MediumCamp,
    LargeCamp,
    /// Mid Boss: 7 min depois da 1ª morte, 6 depois da 2ª e 5 depois das outras.
    MidBoss,
}

impl Kind {
    pub const ALL: [Kind; 5] = [
        Kind::Urn,
        Kind::SmallCamp,
        Kind::MediumCamp,
        Kind::LargeCamp,
        Kind::MidBoss,
    ];

    /// Segundos até a volta. `kill` = qual morte do Mid Boss nesta partida (1 = a primeira).
    pub fn seconds(self, kill: u32) -> u64 {
        match self {
            // deadlock.wiki/Soul_Urn: "respawns in 5-minute intervals".
            Kind::Urn => 300,
            // deadlock.wiki/Neutral_Creeps: pequeno 1:25, médio 4:40 (280 s) e grande 5:20 (320 s)
            // "after being fully cleared" (médio e grande no patch de 29/11/2026).
            Kind::SmallCamp => 85,
            Kind::MediumCamp => 280,
            Kind::LargeCamp => 320,
            // deadlock.wiki/Mid-Boss: 7, 6 e depois 5 minutos.
            Kind::MidBoss => match kill {
                0 | 1 => 420,
                2 => 360,
                _ => 300,
            },
        }
    }

    /// Contagens do mesmo tipo ao mesmo tempo (acampamentos: vários pelo mapa).
    fn max(self) -> usize {
        match self {
            Kind::Urn | Kind::MidBoss => 1,
            _ => 4,
        }
    }
}

/// Tecla de cada timer: código virtual do Windows (0x77 = F8), 0 = sem tecla.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct TimerKeys {
    pub urn: u32,
    pub small_camp: u32,
    pub medium_camp: u32,
    pub large_camp: u32,
    pub mid_boss: u32,
}

impl Default for TimerKeys {
    /// F8–F11: o Deadlock usa F1–F5 (ver os companheiros) e F7 (console) por padrão.
    fn default() -> Self {
        Self {
            urn: 0x77,
            small_camp: 0,
            medium_camp: 0x78,
            large_camp: 0x79,
            mid_boss: 0x7A,
        }
    }
}

impl TimerKeys {
    pub fn get(&self, kind: Kind) -> u32 {
        match kind {
            Kind::Urn => self.urn,
            Kind::SmallCamp => self.small_camp,
            Kind::MediumCamp => self.medium_camp,
            Kind::LargeCamp => self.large_camp,
            Kind::MidBoss => self.mid_boss,
        }
    }

    fn pairs(&self) -> [(Kind, u32); 5] {
        Kind::ALL.map(|k| (k, self.get(k)))
    }

    /// Códigos fora de 1–254 (arquivo editado à mão) viram "sem tecla".
    pub fn clamp(&mut self) {
        for k in [
            &mut self.urn,
            &mut self.small_camp,
            &mut self.medium_camp,
            &mut self.large_camp,
            &mut self.mid_boss,
        ] {
            if !(1..=254).contains(k) {
                *k = 0;
            }
        }
    }
}

/// Configurações dos timers (`OverlaySettings.timers`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct TimerSettings {
    /// Liga os timers (precisa do overlay ligado). Desligado por padrão.
    pub enabled: bool,
    pub keys: TimerKeys,
}

/// Uma contagem.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Timer {
    pub id: u64,
    pub kind: Kind,
    /// Aperto da tecla e volta, em ms Unix.
    pub started: u64,
    pub ends: u64,
    /// Qual morte do Mid Boss (1 = a primeira); 0 nos outros.
    pub kill: u32,
    /// Esta contagem somou uma morte do Mid Boss (desfazer tira).
    #[serde(skip)]
    new_kill: bool,
}

/// Contagens da partida.
#[derive(Debug, Default)]
pub struct Board {
    timers: Vec<Timer>,
    next_id: u64,
    mid_boss_kills: u32,
}

impl Board {
    pub fn timers(&self) -> &[Timer] {
        &self.timers
    }

    /// Tecla do timer `kind` apertada em `now` (ms Unix): começa uma contagem, ou desfaz a última
    /// desse tipo se ela começou há menos de [`UNDO_MS`].
    pub fn press(&mut self, kind: Kind, now: u64) {
        self.prune(now);
        if let Some(i) = self.timers.iter().rposition(|t| t.kind == kind)
            && now.saturating_sub(self.timers[i].started) < UNDO_MS
        {
            let t = self.timers.remove(i);
            if t.new_kill {
                self.mid_boss_kills = self.mid_boss_kills.saturating_sub(1);
            }
            return;
        }
        let (kill, new_kill) = match kind {
            // Com uma contagem do Mid Boss andando, ele não pode ter morrido de novo: é correção.
            Kind::MidBoss => match self.timers.iter().find(|t| t.kind == kind) {
                Some(t) => (t.kill, false),
                None => {
                    self.mid_boss_kills += 1;
                    (self.mid_boss_kills, true)
                }
            },
            _ => (0, false),
        };
        // No limite do tipo, sai a mais antiga.
        while self.timers.iter().filter(|t| t.kind == kind).count() >= kind.max() {
            let Some(i) = self.timers.iter().position(|t| t.kind == kind) else {
                break;
            };
            self.timers.remove(i);
        }
        self.next_id += 1;
        self.timers.push(Timer {
            id: self.next_id,
            kind,
            started: now,
            ends: now + kind.seconds(kill) * 1000,
            kill,
            new_kill,
        });
        self.timers.sort_by_key(|t| t.ends);
    }

    /// Tira as que já mostraram o "pronto". `true` = mudou algo.
    pub fn prune(&mut self, now: u64) -> bool {
        let before = self.timers.len();
        self.timers.retain(|t| t.ends + READY_MS > now);
        self.timers.len() != before
    }
}

// ---------------------------------------------------------------------------------------------
// Laço

static BOARD: Mutex<Board> = Mutex::new(Board {
    timers: Vec::new(),
    next_id: 0,
    mid_boss_kills: 0,
});
/// Teclas em uso (copiadas das configurações a cada volta do laço do overlay).
static KEYS: Mutex<[(Kind, u32); 5]> = Mutex::new([
    (Kind::Urn, 0),
    (Kind::SmallCamp, 0),
    (Kind::MediumCamp, 0),
    (Kind::LargeCamp, 0),
    (Kind::MidBoss, 0),
]);
/// A thread do teclado deve continuar (partida, overlay e timers ligados).
static ACTIVE: AtomicBool = AtomicBool::new(false);
/// A thread do teclado está rodando.
static RUNNING: AtomicBool = AtomicBool::new(false);

fn board() -> std::sync::MutexGuard<'static, Board> {
    BOARD.lock().unwrap_or_else(|e| e.into_inner())
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn emit(app: &AppHandle, timers: Vec<Timer>) {
    let _ = app.emit_to(LABEL, EVENT, timers);
}

/// Uma volta do laço do overlay (`overlay::tick`). `on` = partida em andamento com o overlay e os
/// timers ligados. Fora disso as contagens somem (a próxima partida começa do zero).
pub fn tick(app: &AppHandle, settings: &TimerSettings, on: bool) {
    *KEYS.lock().unwrap_or_else(|e| e.into_inner()) = settings.keys.pairs();
    ACTIVE.store(on, Ordering::SeqCst);
    let mut b = board();
    if !on {
        if !b.timers.is_empty() || b.mid_boss_kills > 0 {
            *b = Board::default();
            emit(app, Vec::new());
        }
        return;
    }
    if b.prune(now_ms()) {
        emit(app, b.timers.clone());
    }
    drop(b);
    if !RUNNING.swap(true, Ordering::SeqCst) {
        let handle = app.clone();
        let spawned = std::thread::Builder::new()
            .name("overlay-timers".into())
            .spawn(move || listen(&handle));
        if let Err(e) = spawned {
            RUNNING.store(false, Ordering::SeqCst);
            eprintln!("[timers] a thread do teclado não abriu: {e}");
        }
    }
}

/// Lê as teclas dos timers enquanto [`ACTIVE`]. Só a borda de descida conta, e só com o jogo em
/// primeiro plano (a tecla apertada em outro programa não marca nada).
fn listen(app: &AppHandle) {
    let mut was = [false; 5];
    while ACTIVE.load(Ordering::SeqCst) {
        let keys = *KEYS.lock().unwrap_or_else(|e| e.into_inner());
        for (i, (kind, vk)) in keys.into_iter().enumerate() {
            let down = vk != 0 && key_down(vk);
            if down && !was[i] && crate::overlay::game_in_foreground() {
                let mut b = board();
                b.press(kind, now_ms());
                emit(app, b.timers.clone());
            }
            was[i] = down;
        }
        std::thread::sleep(KEY_POLL);
    }
    RUNNING.store(false, Ordering::SeqCst);
}

/// Tecla segurada agora (só leitura do estado do teclado).
#[cfg(windows)]
fn key_down(vk: u32) -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    let Ok(vk) = i32::try_from(vk) else {
        return false;
    };
    // SAFETY: só lê o estado da tecla. Bit mais alto ligado (valor negativo) = segurada.
    unsafe { GetAsyncKeyState(vk) < 0 }
}

#[cfg(not(windows))]
fn key_down(_vk: u32) -> bool {
    false
}

/// A janela do overlay pergunta ao carregar quais contagens estão andando.
#[tauri::command]
pub fn overlay_timers() -> Vec<Timer> {
    let mut b = board();
    b.prune(now_ms());
    b.timers.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: u64 = 1_800_000_000_000;

    fn kinds(b: &Board) -> Vec<(Kind, u64)> {
        b.timers()
            .iter()
            .map(|t| (t.kind, t.ends - t.started))
            .collect()
    }

    #[test]
    fn press_counts_with_wiki_times() {
        let mut b = Board::default();
        b.press(Kind::Urn, T0);
        b.press(Kind::MediumCamp, T0 + 10_000);
        b.press(Kind::LargeCamp, T0 + 20_000);
        b.press(Kind::SmallCamp, T0 + 30_000);
        // Ordem de volta: pequeno (85 s), médio (280 s), urna (300 s), grande (320 s).
        assert_eq!(
            kinds(&b),
            vec![
                (Kind::SmallCamp, 85_000),
                (Kind::MediumCamp, 280_000),
                (Kind::Urn, 300_000),
                (Kind::LargeCamp, 320_000)
            ]
        );
    }

    #[test]
    fn second_press_soon_undoes() {
        let mut b = Board::default();
        b.press(Kind::MediumCamp, T0);
        b.press(Kind::MediumCamp, T0 + 1_000);
        assert!(b.timers().is_empty());
        // Depois do intervalo, é outro acampamento médio.
        b.press(Kind::MediumCamp, T0 + 10_000);
        b.press(Kind::MediumCamp, T0 + 20_000);
        assert_eq!(b.timers().len(), 2);
    }

    #[test]
    fn camps_stack_up_to_the_limit_and_urn_restarts() {
        let mut b = Board::default();
        for i in 0..6 {
            b.press(Kind::LargeCamp, T0 + i * 10_000);
        }
        assert_eq!(b.timers().len(), 4);
        assert_eq!(b.timers()[0].started, T0 + 20_000);
        b.press(Kind::Urn, T0 + 100_000);
        b.press(Kind::Urn, T0 + 200_000);
        let urns: Vec<_> = b.timers().iter().filter(|t| t.kind == Kind::Urn).collect();
        assert_eq!(urns.len(), 1);
        assert_eq!(urns[0].started, T0 + 200_000);
    }

    #[test]
    fn mid_boss_respawn_shortens_with_each_kill() {
        let mut b = Board::default();
        let mut at = T0;
        let mut seconds = Vec::new();
        for _ in 0..4 {
            b.press(Kind::MidBoss, at);
            let t = b.timers().iter().find(|t| t.kind == Kind::MidBoss).unwrap();
            seconds.push((t.kill, (t.ends - t.started) / 1000));
            at = t.ends + READY_MS + 60_000;
        }
        assert_eq!(seconds, vec![(1, 420), (2, 360), (3, 300), (4, 300)]);
    }

    #[test]
    fn mid_boss_correction_keeps_the_kill_and_undo_gives_it_back() {
        let mut b = Board::default();
        b.press(Kind::MidBoss, T0);
        // Apertou de novo um minuto depois (corrigindo a hora): ainda é a 1ª morte.
        b.press(Kind::MidBoss, T0 + 60_000);
        let t = &b.timers()[0];
        assert_eq!((t.kill, t.ends - t.started), (1, 420_000));
        // Aperto sem querer depois que ele voltou, desfeito logo: a próxima morte ainda é a 2ª.
        let back = t.ends + READY_MS;
        b.press(Kind::MidBoss, back);
        b.press(Kind::MidBoss, back + 500);
        b.press(Kind::MidBoss, back + 600_000);
        assert_eq!(b.timers()[0].kill, 2);
    }

    #[test]
    fn ready_timers_leave_after_a_while() {
        let mut b = Board::default();
        b.press(Kind::SmallCamp, T0);
        assert!(!b.prune(T0 + 85_000 + READY_MS - 1));
        assert!(b.prune(T0 + 85_000 + READY_MS));
        assert!(b.timers().is_empty());
    }

    #[test]
    fn settings_default_off_with_f_keys() {
        let s: crate::settings::Settings =
            serde_json::from_str(r#"{"overlay": {"enabled": true}}"#).unwrap();
        assert!(!s.overlay.timers.enabled);
        assert_eq!(s.overlay.timers.keys.get(Kind::Urn), 0x77);
        assert_eq!(s.overlay.timers.keys.get(Kind::SmallCamp), 0);
        let mut keys: TimerKeys = serde_json::from_str(r#"{"urn": 999, "midBoss": 66}"#).unwrap();
        keys.clamp();
        assert_eq!((keys.urn, keys.mid_boss, keys.large_camp), (0, 66, 0x79));
    }
}
