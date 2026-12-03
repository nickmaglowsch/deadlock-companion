//! Steam e Deadlock no computador do jogador, **só leitura** do registro do Windows e de arquivos da
//! Steam: nada de login, nada no processo do jogo.
//!
//! - Pasta da Steam: `HKCU\Software\Valve\Steam\SteamPath`.
//! - Conta ativa: `HKCU\Software\Valve\Steam\ActiveProcess\ActiveUser` (DWORD com o account id, o
//!   SteamID3 de 32 bits que o deadlock-api usa). Zero = ninguém logado. Reserva: `config/loginusers.vdf`,
//!   a conta com `MostRecent "1"` (SteamID64 − [`STEAM64_BASE`]).
//! - Jogo aberto: `HKCU\Software\Valve\Steam\Apps\1422450\Running` (DWORD 1).
//! - Idioma da Steam: `HKCU\Software\Valve\Steam\Language` ("brazilian", "english"…), o "idioma do
//!   cliente" do app (como o locale do cliente do League no lobby-companion).

use serde::Serialize;
use std::path::{Path, PathBuf};

/// AppID do Deadlock na Steam.
pub const APP_ID: u32 = 1422450;
/// SteamID64 da conta 0 (account id = SteamID64 − isto).
pub const STEAM64_BASE: u64 = 76_561_197_960_265_728;

/// O que o app sabe da Steam agora.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SteamState {
    /// A Steam está instalada (achou a pasta).
    pub installed: bool,
    /// Account id da conta logada (SteamID3). `None` sem ninguém logado.
    pub account_id: Option<u32>,
    /// O Deadlock está aberto.
    pub game_running: bool,
    /// Idioma da Steam ("brazilian"), se der para ler.
    #[serde(skip)]
    pub language: Option<String>,
    /// Pasta do jogo (`.../steamapps/common/Deadlock`), se achou.
    #[serde(skip)]
    pub game_dir: Option<PathBuf>,
}

/// Lê tudo de uma vez (barato: algumas chaves do registro e, sem conta ativa, um arquivo pequeno).
pub fn read() -> SteamState {
    let steam = steam_path();
    let account_id = active_user().or_else(|| steam.as_deref().and_then(most_recent_user));
    let game_dir = steam.as_deref().and_then(game_dir);
    SteamState {
        installed: steam.is_some(),
        account_id,
        game_running: game_running(),
        language: reg_string("Software\\Valve\\Steam", "Language"),
        game_dir,
    }
}

#[cfg(windows)]
fn reg_string(path: &str, name: &str) -> Option<String> {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    let v: String = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(path)
        .ok()?
        .get_value(name)
        .ok()?;
    (!v.trim().is_empty()).then_some(v)
}

#[cfg(windows)]
fn reg_u32(path: &str, name: &str) -> Option<u32> {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(path)
        .ok()?
        .get_value::<u32, _>(name)
        .ok()
}

#[cfg(not(windows))]
fn reg_string(_: &str, _: &str) -> Option<String> {
    None
}

#[cfg(not(windows))]
fn reg_u32(_: &str, _: &str) -> Option<u32> {
    None
}

fn steam_path() -> Option<PathBuf> {
    let p = PathBuf::from(reg_string("Software\\Valve\\Steam", "SteamPath")?);
    p.is_dir().then_some(p)
}

fn active_user() -> Option<u32> {
    reg_u32("Software\\Valve\\Steam\\ActiveProcess", "ActiveUser").filter(|&id| id != 0)
}

fn game_running() -> bool {
    reg_u32(
        &format!("Software\\Valve\\Steam\\Apps\\{APP_ID}"),
        "Running",
    ) == Some(1)
}

/// Conta usada por último em `config/loginusers.vdf` (Steam fechada ou registro sem conta ativa).
fn most_recent_user(steam: &Path) -> Option<u32> {
    let text = std::fs::read_to_string(steam.join("config").join("loginusers.vdf")).ok()?;
    parse_most_recent(&text)
}

/// `"7656119…" { … "MostRecent" "1" … }` → account id. Formato KeyValues em texto, simples o bastante
/// para ler por linha: um id de 17 dígitos abre o bloco de uma conta.
fn parse_most_recent(text: &str) -> Option<u32> {
    let mut current: Option<u64> = None;
    for line in text.lines() {
        let parts: Vec<&str> = line.split('"').filter(|s| !s.trim().is_empty()).collect();
        match parts.as_slice() {
            [id] if id.len() == 17 && id.bytes().all(|b| b.is_ascii_digit()) => {
                current = id.parse().ok();
            }
            [k, v] if k.eq_ignore_ascii_case("MostRecent") && *v == "1" => {
                return current.and_then(account_from_steam64);
            }
            _ => {}
        }
    }
    None
}

/// SteamID64 → account id (SteamID3).
pub fn account_from_steam64(id: u64) -> Option<u32> {
    id.checked_sub(STEAM64_BASE)
        .and_then(|a| u32::try_from(a).ok())
}

/// Pasta do Deadlock: a biblioteca da Steam que tem `appmanifest_1422450.acf`
/// (`steamapps/libraryfolders.vdf` lista as bibliotecas; a da própria Steam vem primeiro).
fn game_dir(steam: &Path) -> Option<PathBuf> {
    let mut libraries = vec![steam.to_path_buf()];
    if let Ok(text) = std::fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")) {
        for line in text.lines() {
            let parts: Vec<&str> = line.split('"').filter(|s| !s.trim().is_empty()).collect();
            if let [k, v] = parts.as_slice()
                && k.eq_ignore_ascii_case("path")
            {
                libraries.push(PathBuf::from(v.replace("\\\\", "\\")));
            }
        }
    }
    libraries.into_iter().find_map(|lib| {
        let apps = lib.join("steamapps");
        apps.join(format!("appmanifest_{APP_ID}.acf"))
            .is_file()
            .then(|| apps.join("common").join("Deadlock"))
            .filter(|d| d.is_dir())
    })
}

/// Idioma da Steam → locale do app (`i18n::LOCALES`). Nomes da Steam:
/// <https://partner.steamgames.com/doc/store/localization/languages> (coluna "API language code").
pub fn locale_of(steam_language: &str) -> Option<&'static str> {
    Some(match steam_language.to_ascii_lowercase().as_str() {
        "english" => "en_US",
        "brazilian" | "portuguese" => "pt_BR",
        "spanish" => "es_ES",
        "latam" => "es_MX",
        "french" => "fr_FR",
        "german" => "de_DE",
        "italian" => "it_IT",
        "polish" => "pl_PL",
        "romanian" => "ro_RO",
        "greek" => "el_GR",
        "hungarian" => "hu_HU",
        "czech" => "cs_CZ",
        "russian" | "ukrainian" => "ru_RU",
        "turkish" => "tr_TR",
        "japanese" => "ja_JP",
        "koreana" | "korean" => "ko_KR",
        "schinese" => "zh_CN",
        "tchinese" => "zh_TW",
        "thai" => "th_TH",
        "vietnamese" => "vi_VN",
        "indonesian" => "id_ID",
        "arabic" => "ar_AE",
        _ => return None,
    })
}

/// Locale do app → idioma dos assets do deadlock-api (`/v1/assets/*?language=`), que usa os nomes da
/// Steam. Sem tradução do jogo (árabe), inglês.
pub fn assets_language(locale: &str) -> &'static str {
    match locale.split('_').next().unwrap_or_default() {
        "pt" => "brazilian",
        "es" if locale == "es_ES" => "spanish",
        "es" => "latam",
        "fr" => "french",
        "de" => "german",
        "it" => "italian",
        "pl" => "polish",
        "ro" => "romanian",
        "el" => "greek",
        "hu" => "hungarian",
        "cs" => "czech",
        "ru" => "russian",
        "tr" => "turkish",
        "ja" => "japanese",
        "ko" => "koreana",
        "zh" if locale == "zh_TW" => "tchinese",
        "zh" => "schinese",
        "th" => "thai",
        "vi" => "vietnamese",
        "id" => "indonesian",
        _ => "english",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steam64_to_account() {
        assert_eq!(
            account_from_steam64(76_561_198_000_000_000),
            Some(39_734_272)
        );
        assert_eq!(account_from_steam64(5), None);
    }

    #[test]
    fn most_recent_from_loginusers() {
        let vdf = r#""users"
{
	"76561198000000001"
	{
		"AccountName"		"a"
		"MostRecent"		"0"
	}
	"76561198000000002"
	{
		"AccountName"		"b"
		"MostRecent"		"1"
	}
}"#;
        assert_eq!(parse_most_recent(vdf), Some(39_734_274));
        assert_eq!(parse_most_recent("\"users\" {}"), None);
    }

    #[test]
    fn languages_round_trip() {
        for l in crate::i18n::LOCALES {
            let lang = assets_language(l);
            if lang != "english" {
                assert_eq!(locale_of(lang).map(|x| &x[..2]), Some(&l[..2]), "{l}");
            }
        }
        assert_eq!(locale_of("brazilian"), Some("pt_BR"));
        assert_eq!(assets_language("en_GB"), "english");
    }
}
