//! Deadlock Companion: builds com win rate por item, estatísticas e perfil para o Deadlock, com dados
//! do deadlock-api.com. Fica na bandeja; a janela abre pelo ícone. Nunca toca no processo do jogo.

pub mod app;
pub mod build_code;
pub mod builds;
pub mod dapi;
pub mod gamelog;
pub mod i18n;
pub mod main_window;
pub mod meta;
pub mod my_builds;
pub mod overlay;
pub mod postgame;
pub mod profile;
pub mod settings;
pub mod steam;
pub mod store;
pub mod themes;
pub mod timers;
pub mod top_builds;
pub mod update;
pub mod util;

use app::{Shared, Status};
use serde::Serialize;
use serde_json::Value;
use settings::Settings;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, State};

use main_window::MAIN;

/// Nome do app (bandeja, títulos).
pub const APP_NAME: &str = "Deadlock Companion";

/// Tamanho da janela pelo tema. Lê a cópia síncrona: com `try_lock` nas configurações, a janela
/// abria no tamanho padrão quando outra tarefa as estava lendo.
fn window_size(app: &AppHandle) -> (f64, f64, f64, f64) {
    let theme = app
        .try_state::<Arc<Shared>>()
        .and_then(|s| *s.theme_size.lock().unwrap_or_else(|e| e.into_inner()));
    Settings::window_size_for(theme)
}

/// Troca o tamanho da janela aberta quando o tema pede outro.
fn apply_window_size(app: &AppHandle, size: (f64, f64, f64, f64)) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(w) = handle.get_webview_window(MAIN) {
            let (width, height, min_w, min_h) = size;
            let _ = w.set_min_size(Some(tauri::LogicalSize::new(min_w, min_h)));
            let _ = w.set_size(tauri::LogicalSize::new(width, height));
        }
    });
}

/// Abre (ou traz para frente) a janela (`main_window.rs`: cria só na primeira vez, depois só mostra).
pub fn show_main(app: &AppHandle) {
    main_window::show(app, window_size(app));
}

/// Menu da bandeja; com versão nova, o primeiro item avisa (e abre a janela, onde fica o botão).
fn tray_menu(app: &AppHandle, update: Option<&str>) -> tauri::Result<Menu<tauri::Wry>> {
    let open = MenuItem::with_id(app, "open", t!("tray.open"), true, None::<&str>)?;
    let studio = MenuItem::with_id(app, "studio", t!("tray.studio"), true, None::<&str>)?;
    let reset = MenuItem::with_id(
        app,
        "theme_reset",
        t!("tray.themeReset"),
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", t!("tray.quit"), true, None::<&str>)?;
    match update {
        Some(v) => {
            let label = t!("tray.update", version = v.trim_start_matches('v'));
            let up = MenuItem::with_id(app, "update", label, true, None::<&str>)?;
            Menu::with_items(app, &[&up, &open, &studio, &reset, &quit])
        }
        None => Menu::with_items(app, &[&open, &studio, &reset, &quit]),
    }
}

/// Mostra (ou tira) o aviso de versão nova no menu e na dica da bandeja.
pub fn set_tray_update(app: &AppHandle, version: Option<&str>) {
    let Some(tray) = app.tray_by_id("tray") else {
        return;
    };
    if let Ok(menu) = tray_menu(app, version) {
        let _ = tray.set_menu(Some(menu));
    }
    let tip = match version {
        Some(v) => t!("tray.tipUpdate", version = v.trim_start_matches('v')),
        None => APP_NAME.into(),
    };
    let _ = tray.set_tooltip(Some(tip));
}

/// Menu e dica da bandeja no idioma atual (depois de trocar o idioma).
pub async fn refresh_tray(app: &AppHandle) {
    let version = update::pending(app).await.map(|u| u.version);
    set_tray_update(app, version.as_deref());
}

fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = tray_menu(app, None)?;
    let mut tray = TrayIconBuilder::with_id("tray")
        .tooltip(APP_NAME)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| match ev.id().as_ref() {
            "open" | "update" => show_main(app),
            "studio" => themes::show_studio(app),
            "theme_reset" => themes::reset(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = ev
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// A janela principal desenhou: aparece (ela nasce escondida para não piscar vazia).
#[tauri::command]
fn main_ready(app: AppHandle) {
    main_window::reveal(&app);
}

#[tauri::command]
async fn get_status(shared: State<'_, Arc<Shared>>) -> Result<Status, String> {
    Ok(shared.status.lock().await.clone())
}

#[tauri::command]
async fn get_settings(shared: State<'_, Arc<Shared>>) -> Result<Settings, String> {
    Ok(shared.settings.lock().await.clone())
}

#[tauri::command]
async fn save_settings(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    settings: Settings,
) -> Result<Settings, String> {
    let mut next = settings;
    next.clamp();
    {
        let mut s = shared.settings.lock().await;
        // A janela não muda o que o app lê sozinho nem o tema (`themes::choose`).
        next.client_locale = s.client_locale.clone();
        next.theme = s.theme.clone();
        next.theme_size = s.theme_size;
        *s = next.clone();
        s.save(&shared.settings_path).map_err(|e| e.to_string())?;
    }
    app::apply_locale(&app, shared.inner()).await;
    Ok(next)
}

#[tauri::command]
async fn get_heroes(shared: State<'_, Arc<Shared>>) -> Result<Vec<dapi::Hero>, String> {
    let lang = shared.assets_language();
    shared.dapi.heroes(lang).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_hero_stats(shared: State<'_, Arc<Shared>>) -> Result<Vec<dapi::HeroStat>, String> {
    let (scope, days) = {
        let s = shared.settings.lock().await;
        (dapi::Scope::new(s.rank_tier, s.game_mode), s.days)
    };
    shared
        .dapi
        .hero_stats_in(scope, days)
        .await
        .map_err(|e| e.to_string())
}

/// Elo e histórico do jogador da Steam aberta (ou do último visto).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Player {
    account_id: u32,
    rank: Option<Value>,
    matches: Vec<Value>,
}

/// Partidas do histórico que vão para a janela: o Início filtra por fila (ranqueada, casual…) e
/// mostra as 50 primeiras do filtro.
const PLAYER_MATCHES: usize = 300;

/// `refresh`: o botão "Atualizar" (pede de novo sem esperar a validade do cache).
#[tauri::command]
async fn get_player(
    shared: State<'_, Arc<Shared>>,
    refresh: Option<bool>,
) -> Result<Option<Player>, String> {
    let Some(account_id) = shared.status.lock().await.steam.account_id else {
        return Ok(None);
    };
    let refresh = refresh.unwrap_or(false);
    let rank = shared
        .dapi
        .player_rank_in(account_id, refresh)
        .await
        .map_err(|e| e.to_string())?;
    let mut matches = shared
        .dapi
        .match_history_in(account_id, refresh)
        .await
        .map_err(|e| e.to_string())?;
    matches.truncate(PLAYER_MATCHES);
    Ok(Some(Player {
        account_id,
        rank,
        matches,
    }))
}

#[tauri::command]
async fn get_ranks(shared: State<'_, Arc<Shared>>) -> Result<Value, String> {
    let lang = shared.assets_language();
    shared.dapi.ranks(lang).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_update(app: AppHandle) -> Result<Option<update::UpdateInfo>, String> {
    Ok(update::pending(&app).await)
}

#[tauri::command]
async fn check_update(app: AppHandle) -> Result<Option<update::UpdateInfo>, String> {
    update::check(&app).await
}

#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    update::install(&app).await
}

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(update::Pending::default())
        .on_window_event(main_window::hide_on_close)
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            let cache_dir = app.path().app_cache_dir()?;
            let shared = Arc::new(Shared::new(config_dir.join("settings.json"), cache_dir));
            app.manage(shared);
            create_tray(app.handle())?;
            show_main(app.handle());
            tauri::async_runtime::spawn(app::worker(app.handle().clone()));
            tauri::async_runtime::spawn(update::watcher(app.handle().clone()));
            tauri::async_runtime::spawn(gamelog::watcher(app.handle().clone()));
            tauri::async_runtime::spawn(postgame::watcher(app.handle().clone()));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            main_ready,
            get_status,
            get_settings,
            save_settings,
            get_heroes,
            get_hero_stats,
            get_player,
            get_ranks,
            meta::meta_tier_list,
            meta::meta_trends,
            meta::meta_matchups,
            gamelog::get_game_state,
            overlay::overlay_visible,
            overlay::overlay_build,
            timers::overlay_timers,
            profile::get_profile,
            profile::get_profile_heroes,
            profile::get_profile_vs_next,
            postgame::get_match,
            postgame::get_match_compare,
            postgame::get_match_items,
            postgame::get_match_last_win,
            postgame::take_pending_match,
            builds::get_shop_items,
            builds::get_hero_builds,
            top_builds::get_top_builds,
            my_builds::my_builds_list,
            my_builds::my_builds_save,
            my_builds::my_builds_import,
            my_builds::my_builds_delete,
            store::store_items,
            store::official_themes,
            store::store_theme,
            store::store_image,
            themes::active_theme,
            themes::list_themes,
            themes::save_theme,
            themes::delete_theme,
            themes::choose_theme,
            themes::open_studio,
            themes::open_themes_folder,
            themes::save_download,
            get_update,
            check_update,
            install_update
        ])
        .build(tauri::generate_context!())
        .expect("erro ao iniciar o Deadlock Companion");
    app.run(|_app, event| {
        // Fechar a janela não encerra o app (fica na bandeja); "Sair" no menu encerra.
        if let tauri::RunEvent::ExitRequested { api, code, .. } = event
            && code.is_none()
        {
            api.prevent_exit();
        }
    });
}

/// Diagnóstico pelo terminal, sem abrir janela (`cargo run -- --diag`, `--gamelog [console.log]`,
/// `--build-code <herói>`, `--top-builds <herói> [topo] [região]`).
/// Devolve `true` se tratou os argumentos (e o app não deve abrir).
pub fn cli(args: &[String]) -> bool {
    match args.first().map(String::as_str) {
        Some("--diag") => {
            tauri::async_runtime::block_on(diag());
            true
        }
        Some("--gamelog") => {
            gamelog::cli(args.get(1).map(String::as_str));
            true
        }
        Some("--build-code") => {
            tauri::async_runtime::block_on(builds::cli(&args[1..]));
            true
        }
        Some("--top-builds") => {
            tauri::async_runtime::block_on(top_builds::cli(&args[1..]));
            true
        }
        _ => false,
    }
}

async fn diag() {
    let st = steam::read();
    println!("Steam instalada: {}", st.installed);
    println!("Conta ativa (account id): {:?}", st.account_id);
    println!("Deadlock aberto: {}", st.game_running);
    println!("Idioma da Steam: {:?}", st.language);
    println!("Pasta do jogo: {:?}", st.game_dir);
    let lang = st
        .language
        .as_deref()
        .and_then(steam::locale_of)
        .map_or("english", steam::assets_language);
    let cache = std::env::temp_dir().join("deadlock-companion-diag");
    let api = dapi::Dapi::new(cache);
    match api.heroes(lang).await {
        Ok(h) => println!(
            "Heróis ({lang}): {} — {}",
            h.len(),
            h.iter()
                .take(6)
                .map(|h| h.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Err(e) => println!("Heróis: erro {e}"),
    }
    match api.hero_stats(dapi::Badge::from_tier(6), 14).await {
        Ok(rows) => {
            let total: u64 = rows.iter().map(|r| r.matches).sum();
            println!(
                "Estatística (Emissário+, 14 dias): {} heróis, {total} participações",
                rows.len()
            );
        }
        Err(e) => println!("Estatística: erro {e}"),
    }
    let brawl = dapi::Scope::new(0, dapi::GameMode::StreetBrawl);
    match api.hero_stats_in(brawl, 14).await {
        Ok(rows) => {
            let total: u64 = rows.iter().map(|r| r.matches).sum();
            println!(
                "Street Brawl (sem elo, 14 dias): {} heróis, {total} participações (~{} partidas de 8)",
                rows.len(),
                total / 8
            );
        }
        Err(e) => println!("Street Brawl: erro {e}"),
    }
    if let Some(id) = st.account_id {
        match api.player_rank(id).await {
            Ok(r) => println!("Elo: {}", r.map_or("—".into(), |v| v.to_string())),
            Err(e) => println!("Elo: erro {e}"),
        }
        match api.match_history(id).await {
            Ok(m) => println!("Partidas no deadlock-api: {}", m.len()),
            Err(e) => println!("Histórico: erro {e}"),
        }
    }
}
