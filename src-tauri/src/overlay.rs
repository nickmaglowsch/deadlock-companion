//! Overlay na partida: uma janela **nossa**, transparente, sempre por cima e que deixa o clique
//! passar, posta sobre a área do jogo. Nada é desenhado dentro do jogo nem lido do processo: a
//! posição vem da janela do Deadlock (`FindWindowW`, `GetClientRect`, `ClientToScreen`), e a fase
//! e o herói, do console (`gamelog.rs`). Exige o modo "Janela sem bordas" no jogo (em tela cheia
//! exclusiva nenhuma janela fica por cima).
//!
//! Desligado por padrão (`overlay.enabled`). A janela nasce quando a partida começa e some quando
//! ela acaba; com o jogo fora de foco (Alt+Tab) ela fica, mas vazia (`overlay-visible`), porque
//! mostrar e esconder uma janela no Windows pode roubar o foco do jogo.

use crate::app::Shared;
use crate::dapi::{self, Badge, Dapi, Ttl};
use crate::gamelog::GameState;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

pub const LABEL: &str = "overlay";
/// Evento para a janela do overlay: o jogo está em foco (mostrar) ou não (esconder o conteúdo).
pub const VISIBLE_EVENT: &str = "overlay-visible";

/// Configurações do overlay (`Settings.overlay`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct OverlaySettings {
    /// Liga o overlay na partida. Desligado até ser testado no jogo.
    pub enabled: bool,
    /// Timers manuais (urna, acampamentos, Mid Boss), marcados por tecla (`timers.rs`).
    pub timers: crate::timers::TimerSettings,
}

/// Área de desenho da janela do jogo, em pixels físicos da tela.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameRect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub foreground: bool,
}

#[cfg(windows)]
mod win {
    use super::GameRect;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{
        CloseHandle, HWND, INVALID_HANDLE_VALUE, LPARAM, POINT, RECT,
    };
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, FindWindowW, GW_OWNER, GetClientRect, GetForegroundWindow, GetWindow,
        GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible,
    };

    /// Texto ASCII terminado em zero para UTF-16, na compilação.
    const fn wide<const N: usize>(s: &[u8; N]) -> [u16; N] {
        let mut out = [0u16; N];
        let mut i = 0;
        while i < N {
            out[i] = s[i] as u16;
            i += 1;
        }
        out
    }
    /// Janela do Source 2 (SDL), título "Deadlock".
    static CLASS: [u16; 8] = wide(b"SDL_app\0");
    static TITLE: [u16; 9] = wide(b"Deadlock\0");
    /// Executável do jogo (procura de reserva, pela lista de processos: nada é aberto).
    const EXE: &str = "deadlock.exe";
    /// A procura de reserva (lista de processos e janelas) roda no máximo uma vez nesse intervalo.
    const FALLBACK_EVERY: Duration = Duration::from_secs(5);

    /// Última janela achada (como número: `HWND` não é `Send`) e a hora da última procura de reserva.
    static CACHE: Mutex<(usize, Option<Instant>)> = Mutex::new((0, None));

    /// Id do processo `deadlock.exe` pela foto da lista de processos (só nomes e ids).
    fn game_pid() -> Option<u32> {
        // SAFETY: a foto é fechada no fim; a estrutura tem o tamanho preenchido antes do uso.
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE {
                return None;
            }
            let mut e: PROCESSENTRY32W = std::mem::zeroed();
            e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut found = None;
            let mut ok = Process32FirstW(snap, &mut e) != 0;
            while ok {
                let len = e
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(e.szExeFile.len());
                if String::from_utf16_lossy(&e.szExeFile[..len]).eq_ignore_ascii_case(EXE) {
                    found = Some(e.th32ProcessID);
                    break;
                }
                ok = Process32NextW(snap, &mut e) != 0;
            }
            CloseHandle(snap);
            found
        }
    }

    /// Janela principal (visível, sem dono) do processo `pid`.
    fn window_of(pid: u32) -> HWND {
        struct Find {
            pid: u32,
            found: HWND,
        }
        unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> i32 {
            // SAFETY: `data` é o `Find` de `window_of`, vivo durante o `EnumWindows`.
            let find = unsafe { &mut *(data as *mut Find) };
            let mut pid = 0u32;
            // SAFETY: só leitura de dados da janela.
            unsafe {
                GetWindowThreadProcessId(hwnd, &mut pid);
                if pid == find.pid
                    && IsWindowVisible(hwnd) != 0
                    && GetWindow(hwnd, GW_OWNER).is_null()
                {
                    find.found = hwnd;
                    return 0;
                }
            }
            1
        }
        let mut find = Find {
            pid,
            found: std::ptr::null_mut(),
        };
        // SAFETY: o ponteiro para `find` vale até o fim da chamada.
        unsafe { EnumWindows(Some(each), &mut find as *mut Find as LPARAM) };
        find.found
    }

    fn find() -> HWND {
        let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        let cached = cache.0 as HWND;
        // SAFETY: só confere se a janela ainda existe.
        if !cached.is_null() && unsafe { IsWindow(cached) } != 0 {
            return cached;
        }
        // SAFETY: procura pelo nome da classe e pelo título (textos terminados em zero, estáticos).
        let mut hwnd = unsafe { FindWindowW(CLASS.as_ptr(), TITLE.as_ptr()) };
        if hwnd.is_null() && cache.1.is_none_or(|t| t.elapsed() >= FALLBACK_EVERY) {
            cache.1 = Some(Instant::now());
            hwnd = game_pid().map_or(std::ptr::null_mut(), window_of);
        }
        cache.0 = hwnd as usize;
        hwnd
    }

    /// O jogo está em primeiro plano.
    pub fn foreground() -> bool {
        let hwnd = find();
        // SAFETY: só compara a janela em primeiro plano com a do jogo.
        !hwnd.is_null() && unsafe { GetForegroundWindow() } == hwnd
    }

    /// Área de desenho da janela do jogo.
    pub fn game_rect() -> Option<GameRect> {
        let hwnd = find();
        // SAFETY: chamadas Win32 só de leitura, com buffers válidos durante a chamada.
        unsafe {
            if hwnd.is_null() || IsIconic(hwnd) != 0 {
                return None;
            }
            let mut r = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if GetClientRect(hwnd, &mut r) == 0 {
                return None;
            }
            let mut p = POINT { x: 0, y: 0 };
            if ClientToScreen(hwnd, &mut p) == 0 {
                return None;
            }
            let (w, h) = ((r.right - r.left).max(0), (r.bottom - r.top).max(0));
            // Fora do jogo em tela cheia a janela pode ficar minúscula: conta como escondida.
            if w < 100 || h < 100 {
                return None;
            }
            Some(GameRect {
                x: p.x,
                y: p.y,
                w: w.unsigned_abs(),
                h: h.unsigned_abs(),
                foreground: GetForegroundWindow() == hwnd,
            })
        }
    }
}

#[cfg(not(windows))]
mod win {
    /// Fora do Windows não há jogo.
    pub fn game_rect() -> Option<super::GameRect> {
        None
    }
    pub fn foreground() -> bool {
        false
    }
}

/// O jogo está em primeiro plano (as teclas dos timers só contam assim).
pub fn game_in_foreground() -> bool {
    win::foreground()
}

/// Onde a janela está e o que a página mostra.
#[derive(Default)]
struct Placed {
    rect: Option<GameRect>,
    visible: bool,
}

static PLACED: Mutex<Placed> = Mutex::new(Placed {
    rect: None,
    visible: false,
});

fn placed() -> std::sync::MutexGuard<'static, Placed> {
    PLACED.lock().unwrap_or_else(|e| e.into_inner())
}

/// A janela do overlay sobre `r` (criada na primeira vez). Só na thread principal.
fn show_window(app: &AppHandle, r: GameRect) {
    let win = match app.get_webview_window(LABEL) {
        Some(w) => w,
        None => {
            // Só o hash: `index.html#overlay` virava a rota `/index.html`, que o SvelteKit não conhece.
            let built = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("#overlay".into()))
                .title("Deadlock Companion Overlay")
                // `transparent` liga o foco: o `focused(false)` tem que vir depois.
                .transparent(true)
                .decorations(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .shadow(false)
                .resizable(false)
                .focused(false)
                .focusable(false)
                .build();
            match built {
                Ok(w) => w,
                Err(e) => {
                    eprintln!("[overlay] erro ao criar a janela: {e}");
                    return;
                }
            }
        }
    };
    let _ = win.set_position(tauri::PhysicalPosition::new(r.x, r.y));
    let _ = win.set_size(tauri::PhysicalSize::new(r.w, r.h));
    // Clique-através (`WS_EX_TRANSPARENT | WS_EX_LAYERED`) e sem roubar o foco.
    let _ = win.set_ignore_cursor_events(true);
    let _ = win.set_focusable(false);
}

fn close_window(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(w) = handle.get_webview_window(LABEL) {
            let _ = w.destroy();
        }
    });
}

/// Uma volta do laço do `gamelog`: abre, move, esvazia ou fecha a janela. `true` = overlay ativo
/// (o laço confere a janela do jogo mais vezes).
pub async fn tick(app: &AppHandle, settings: &OverlaySettings, state: &GameState) -> bool {
    let enabled = settings.enabled;
    crate::timers::tick(
        app,
        &settings.timers,
        enabled && state.in_match && settings.timers.enabled,
    );
    if !(enabled && state.in_match) {
        let had = std::mem::take(&mut *placed()).rect.is_some();
        if had || app.get_webview_window(LABEL).is_some() {
            close_window(app);
        }
        return false;
    }
    let rect = tauri::async_runtime::spawn_blocking(win::game_rect)
        .await
        .ok()
        .flatten();
    let visible = rect.is_some_and(|r| r.foreground);
    let mut p = placed();
    if let Some(r) = rect {
        let geometry = GameRect {
            foreground: false,
            ..r
        };
        if p.rect != Some(geometry) || app.get_webview_window(LABEL).is_none() {
            p.rect = Some(geometry);
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || show_window(&handle, r));
        }
    }
    if p.visible != visible {
        p.visible = visible;
        let _ = app.emit_to(LABEL, VISIBLE_EVENT, visible);
    }
    true
}

/// A janela do overlay pergunta ao carregar se deve mostrar o conteúdo.
#[tauri::command]
pub fn overlay_visible() -> bool {
    placed().visible
}

// ---------------------------------------------------------------------------------------------
// Checklist da build

/// Fases da compra (`bought_at_s`): início, meio e fim da partida.
pub const PHASES: [(&str, u32, Option<u32>); 3] = [
    ("early", 0, Some(600)),
    ("mid", 600, Some(1500)),
    ("late", 1500, None),
];
/// Itens por fase na checklist.
const PER_PHASE: usize = 6;
/// Amostra mínima de um item (fração das compras do item mais comprado da fase).
const MIN_SHARE: f64 = 0.03;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildItem {
    pub id: u32,
    pub name: String,
    pub image: Option<String>,
    pub cost: u32,
    pub slot: Option<String>,
    pub wins: u64,
    pub matches: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildPhase {
    pub key: &'static str,
    pub from_s: u32,
    pub to_s: Option<u32>,
    pub items: Vec<BuildItem>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayBuild {
    pub hero_id: u32,
    /// Elo mínimo (tier 0–11, média do lobby) e período usados.
    pub rank_tier: u8,
    pub days: u32,
    pub phases: Vec<BuildPhase>,
}

/// Linha de `/v1/analytics/item-stats` (só os campos usados).
#[derive(Debug, Clone, Deserialize)]
pub struct ItemStatRow {
    pub item_id: u32,
    pub wins: u64,
    pub matches: u64,
}

/// Item da loja (`/v1/assets/items/by-type/upgrade`), só o que o overlay usa.
#[derive(Debug, Clone)]
struct ShopItem {
    name: String,
    image: Option<String>,
    cost: u32,
    slot: Option<String>,
}

impl ShopItem {
    fn from_asset(v: &Value) -> Option<(u32, ShopItem)> {
        if v["shopable"].as_bool() != Some(true) || v["disabled"].as_bool() == Some(true) {
            return None;
        }
        let img = |k: &str| v[k].as_str().map(String::from);
        Some((
            u32::try_from(v["id"].as_u64()?).ok()?,
            ShopItem {
                name: v["name"].as_str()?.to_string(),
                image: img("shop_image_small_webp")
                    .or_else(|| img("shop_image_webp"))
                    .or_else(|| img("shop_image"))
                    .or_else(|| img("image_webp")),
                cost: v["cost"]
                    .as_u64()
                    .and_then(|c| u32::try_from(c).ok())
                    .unwrap_or(0),
                slot: v["item_slot_type"].as_str().map(String::from),
            },
        ))
    }
}

/// Chamadas do overlay ao deadlock-api (nomes próprios para não cruzar com as de outras telas).
impl Dapi {
    /// Itens da loja no idioma pedido.
    async fn overlay_shop(&self, language: &str) -> Result<HashMap<u32, ShopItem>, dapi::Error> {
        let raw: Vec<Value> = self
            .get(
                &dapi::query(
                    "/v1/assets/items/by-type/upgrade",
                    &[("language", language)],
                ),
                Ttl::Assets,
            )
            .await?;
        Ok(raw.iter().filter_map(ShopItem::from_asset).collect())
    }

    /// Compras do herói numa faixa de tempo da partida, na faixa de elo (média do lobby).
    pub async fn overlay_item_stats(
        &self,
        hero_id: u32,
        badge: Badge,
        days: u32,
        from_s: u32,
        to_s: Option<u32>,
    ) -> Result<Vec<ItemStatRow>, dapi::Error> {
        let hero = hero_id.to_string();
        let since = day_floor_ago(days).to_string();
        let min = badge.min.to_string();
        let from = from_s.to_string();
        let to = to_s.map(|t| t.to_string());
        let mut params = vec![
            ("hero_id", hero.as_str()),
            ("min_bought_at_s", from.as_str()),
        ];
        if let Some(to) = to.as_deref() {
            params.push(("max_bought_at_s", to));
        }
        params.push(("min_average_badge", &min));
        params.push(("min_unix_timestamp", &since));
        self.get(
            &dapi::query("/v1/analytics/item-stats", &params),
            Ttl::Stats,
        )
        .await
    }
}

/// Início do dia (UTC) de `days` dias atrás: a mesma URL o dia todo (igual a `dapi.rs`).
fn day_floor_ago(days: u32) -> u64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    (now / 86_400).saturating_sub(u64::from(days)) * 86_400
}

/// Os mais comprados de cada fase, sem repetir um item já listado numa fase anterior.
fn pick_items(phases: Vec<Vec<ItemStatRow>>, shop: &HashMap<u32, ShopItem>) -> Vec<Vec<BuildItem>> {
    let mut seen = HashSet::new();
    phases
        .into_iter()
        .map(|mut rows| {
            rows.retain(|r| shop.contains_key(&r.item_id));
            let top = rows.iter().map(|r| r.matches).max().unwrap_or(0);
            let floor = ((top as f64) * MIN_SHARE).ceil() as u64;
            rows.retain(|r| r.matches >= floor.max(1));
            rows.sort_by_key(|r| std::cmp::Reverse(r.matches));
            rows.into_iter()
                .filter(|r| seen.insert(r.item_id))
                .take(PER_PHASE)
                .filter_map(|r| {
                    let s = shop.get(&r.item_id)?;
                    Some(BuildItem {
                        id: r.item_id,
                        name: s.name.clone(),
                        image: s.image.clone(),
                        cost: s.cost,
                        slot: s.slot.clone(),
                        wins: r.wins,
                        matches: r.matches,
                    })
                })
                .collect()
        })
        .collect()
}

/// Checklist da build do herói, no elo e período das configurações.
#[tauri::command]
pub async fn overlay_build(
    shared: State<'_, Arc<Shared>>,
    hero_id: u32,
) -> Result<OverlayBuild, String> {
    let (tier, days) = {
        let s = shared.settings.lock().await;
        (s.rank_tier, s.days)
    };
    let badge = Badge::from_tier(tier);
    let shop = shared
        .dapi
        .overlay_shop(shared.assets_language())
        .await
        .map_err(|e| e.to_string())?;
    let mut rows = Vec::new();
    for (_, from, to) in PHASES {
        rows.push(
            shared
                .dapi
                .overlay_item_stats(hero_id, badge, days, from, to)
                .await
                .map_err(|e| e.to_string())?,
        );
    }
    let phases = PHASES
        .iter()
        .zip(pick_items(rows, &shop))
        .map(|(&(key, from_s, to_s), items)| BuildPhase {
            key,
            from_s,
            to_s,
            items,
        })
        .collect();
    Ok(OverlayBuild {
        hero_id,
        rank_tier: tier,
        days,
        phases,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(item_id: u32, matches: u64) -> ItemStatRow {
        ItemStatRow {
            item_id,
            wins: matches / 2,
            matches,
        }
    }

    #[test]
    fn picks_popular_items_once() {
        let shop: HashMap<u32, ShopItem> = (1..=9)
            .map(|id| {
                (
                    id,
                    ShopItem {
                        name: format!("i{id}"),
                        image: None,
                        cost: 800,
                        slot: None,
                    },
                )
            })
            .collect();
        let early = vec![row(1, 1000), row(2, 500), row(3, 10), row(99, 5000)];
        let mid = vec![row(1, 800), row(4, 700)];
        let picked = pick_items(vec![early, mid], &shop);
        let ids = |v: &Vec<BuildItem>| v.iter().map(|i| i.id).collect::<Vec<_>>();
        // 99 não é da loja; 3 tem amostra pequena demais; 1 já saiu no início.
        assert_eq!(ids(&picked[0]), vec![1, 2]);
        assert_eq!(ids(&picked[1]), vec![4]);
    }

    #[test]
    fn shop_item_needs_shopable() {
        let v = serde_json::json!({"id": 1548066885u64, "name": "Extended Magazine", "shopable": true,
            "cost": 800, "item_slot_type": "weapon", "shop_image_webp": "x.webp"});
        let (id, item) = ShopItem::from_asset(&v).unwrap();
        assert_eq!(
            (id, item.cost, item.image.as_deref()),
            (1548066885, 800, Some("x.webp"))
        );
        let hidden = serde_json::json!({"id": 2, "name": "X", "shopable": false});
        assert!(ShopItem::from_asset(&hidden).is_none());
    }

    #[test]
    fn old_settings_have_overlay_off() {
        let s: crate::settings::Settings = serde_json::from_str(r#"{"rankTier": 9}"#).unwrap();
        assert!(!s.overlay.enabled);
        let on: crate::settings::Settings =
            serde_json::from_str(r#"{"overlay": {"enabled": true}}"#).unwrap();
        assert!(on.overlay.enabled);
    }
}
