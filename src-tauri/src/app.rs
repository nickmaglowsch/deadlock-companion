//! Estado do app e o laço principal: de tempos em tempos lê a Steam (`steam.rs`) e avisa a janela
//! quando algo muda (Steam aberta, conta, Deadlock aberto, idioma).

use crate::dapi::Dapi;
use crate::i18n::{self, Lang};
use crate::settings::Settings;
use crate::steam::{self, SteamState};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Mutex;

/// Intervalo da leitura da Steam (registro: barato).
const POLL: Duration = Duration::from_secs(3);

/// O que a janela mostra do estado de agora.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    #[serde(flatten)]
    pub steam: SteamState,
    /// Idioma em uso pelo app.
    pub locale: String,
}

pub struct Shared {
    pub status: Mutex<Status>,
    pub settings: Mutex<Settings>,
    pub settings_path: PathBuf,
    /// Cópia do tamanho que o tema pede, para abrir a janela sem esperar a trava das configurações.
    pub theme_size: std::sync::Mutex<Option<(f64, f64)>>,
    pub dapi: Dapi,
    /// Loja de temas.
    pub store: crate::store::Store,
    /// Idioma do sistema operacional (último recurso do idioma automático).
    system_locale: Option<String>,
}

impl Shared {
    pub fn new(settings_path: PathBuf, cache_dir: PathBuf) -> Self {
        let mut settings = Settings::load(&settings_path);
        settings.clamp();
        let system_locale = i18n::system_locale();
        let locale = settings.locale(system_locale.as_deref());
        i18n::set_current(locale);
        Self {
            status: Mutex::new(Status {
                locale: locale.into(),
                ..Default::default()
            }),
            theme_size: std::sync::Mutex::new(settings.theme_size),
            settings: Mutex::new(settings),
            settings_path,
            dapi: Dapi::new(cache_dir.join("dapi")),
            store: crate::store::Store::new(cache_dir.join("store")),
            system_locale,
        }
    }

    /// Idioma dos assets do deadlock-api para o idioma em uso.
    pub fn assets_language(&self) -> &'static str {
        steam::assets_language(Lang::current().locale)
    }

    pub fn store_window(&self, s: &Settings) {
        *self.theme_size.lock().unwrap_or_else(|e| e.into_inner()) = s.theme_size;
    }
}

/// Laço principal: lê a Steam e, se mudou, guarda o idioma dela e avisa a janela.
pub async fn worker(app: AppHandle) {
    let shared = app.state::<Arc<Shared>>().inner().clone();
    loop {
        let steam = tauri::async_runtime::spawn_blocking(steam::read)
            .await
            .unwrap_or_default();
        if let Some(locale) = steam.language.as_deref().and_then(steam::locale_of) {
            let mut s = shared.settings.lock().await;
            if s.client_locale != locale {
                s.client_locale = locale.into();
                let _ = s.save(&shared.settings_path);
                drop(s);
                apply_locale(&app, &shared).await;
            }
        }
        let changed = {
            let mut st = shared.status.lock().await;
            let next = Status {
                steam,
                locale: Lang::current().locale.into(),
            };
            let changed = *st != next;
            *st = next;
            changed
        };
        if changed {
            emit_status(&app, &shared).await;
        }
        tokio::time::sleep(POLL).await;
    }
}

pub async fn emit_status(app: &AppHandle, shared: &Arc<Shared>) {
    let st = shared.status.lock().await.clone();
    let _ = app.emit("status", st);
}

/// Recalcula o idioma pelas configurações; se mudou, avisa a janela (que recarrega os textos) e
/// troca o menu da bandeja.
pub async fn apply_locale(app: &AppHandle, shared: &Arc<Shared>) {
    let changed = {
        let s = shared.settings.lock().await;
        i18n::set_current(s.locale(shared.system_locale.as_deref()))
    };
    if !changed {
        return;
    }
    shared.status.lock().await.locale = Lang::current().locale.into();
    emit_status(app, shared).await;
    crate::refresh_tray(app).await;
}
