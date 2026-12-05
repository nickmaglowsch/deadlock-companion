//! Configurações do usuário (JSON na pasta de configuração do app).

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Elo mínimo das estatísticas: tier 0–11 do Deadlock (média do lobby, `dapi::Badge::from_tier`).
    pub rank_tier: u8,
    /// Período das estatísticas, em dias.
    pub days: u32,
    /// Abre a janela na análise quando a partida termina.
    pub post_game: bool,
    /// Procura versão nova no GitHub Releases ao abrir e a cada 6 h (só avisa; instalar é no clique).
    pub check_updates: bool,
    /// Idioma: "" = automático (o da Steam); senão um locale do app ("pt_BR").
    pub language: String,
    /// Último idioma lido da Steam, já como locale do app: o app abre sem a Steam e precisa lembrar.
    pub client_locale: String,
    /// Tema (`themes.rs`): o id de um que vem com o app ou de um arquivo do usuário.
    pub theme: String,
    /// Tamanho da janela que o tema pede.
    pub theme_size: Option<(f64, f64)>,
    /// Overlay na partida (`overlay.rs`); arquivos antigos não têm: desligado.
    #[serde(default)]
    pub overlay: crate::overlay::OverlaySettings,
    /// Modo das estatísticas (Heróis, Confrontos, Builds): normal ou Street Brawl.
    pub game_mode: crate::dapi::GameMode,
    /// Fila das suas partidas no Início e no Perfil (todas, ranqueadas, casuais ou Street Brawl).
    pub queue: crate::dapi::Queue,
    /// Referência do Resumo da partida: a última vitória com o herói ou a média das últimas.
    pub match_reference: crate::postgame::Reference,
    /// Fonte do cartão "Builds do alto elo": a estatística do elo alto ou os jogadores do topo.
    pub top_source: crate::top_builds::TopSource,
    /// Região do leaderboard na fonte dos jogadores do topo.
    pub top_region: crate::top_builds::Region,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            rank_tier: 6,
            days: 14,
            post_game: true,
            check_updates: true,
            language: String::new(),
            client_locale: String::new(),
            theme: crate::themes::DEFAULT.into(),
            theme_size: None,
            overlay: Default::default(),
            game_mode: Default::default(),
            queue: Default::default(),
            match_reference: Default::default(),
            top_source: Default::default(),
            top_region: Default::default(),
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        crate::util::write_atomic(path, &serde_json::to_vec_pretty(self).unwrap_or_default())
    }

    /// Valores fora do intervalo (arquivo editado à mão) voltam para dentro.
    pub fn clamp(&mut self) {
        self.rank_tier = self.rank_tier.min(11);
        self.days = self.days.clamp(1, 90);
        self.overlay.timers.keys.clamp();
    }

    /// Tamanho da janela: (largura, altura, largura mínima, altura mínima).
    pub fn window_size(&self) -> (f64, f64, f64, f64) {
        Self::window_size_for(self.theme_size)
    }

    pub fn window_size_for(theme: Option<(f64, f64)>) -> (f64, f64, f64, f64) {
        let (w, h) = theme.map_or((960.0, 680.0), Self::clamp_size);
        (w, h, 720.0, 560.0)
    }

    /// Limites do tamanho pedido por um tema (os mesmos da janela, `SPEC.app.window`).
    pub fn clamp_size((w, h): (f64, f64)) -> (f64, f64) {
        let fit = |v: f64, min: f64, max: f64| {
            if v.is_finite() {
                v.clamp(min, max)
            } else {
                min
            }
        };
        (fit(w, 720.0, 1600.0), fit(h, 560.0, 1000.0))
    }

    /// Idioma em uso: a configuração, senão o da Steam, senão o do sistema, senão inglês.
    pub fn locale(&self, system: Option<&str>) -> &'static str {
        crate::i18n::resolve(&self.language, &self.client_locale, system)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_json_uses_defaults() {
        let s: Settings = serde_json::from_str(r#"{"rankTier": 9}"#).unwrap();
        assert_eq!(s.rank_tier, 9);
        assert_eq!(s.days, 14);
        assert!(s.check_updates && s.post_game);
        assert_eq!((s.theme.as_str(), s.theme_size), ("noir", None));
        assert_eq!(s.language, "");
        assert_eq!(s.game_mode, crate::dapi::GameMode::Normal);
        let s: Settings = serde_json::from_str(r#"{"gameMode": "street_brawl"}"#).unwrap();
        assert_eq!(s.game_mode, crate::dapi::GameMode::StreetBrawl);
        assert_eq!(s.queue, crate::dapi::Queue::All);
        let s: Settings = serde_json::from_str(r#"{"queue": "ranked"}"#).unwrap();
        assert_eq!(s.queue, crate::dapi::Queue::Ranked);
        assert_eq!(s.match_reference, crate::postgame::Reference::LastWin);
        let s: Settings = serde_json::from_str(r#"{"matchReference": "recent_wins"}"#).unwrap();
        assert_eq!(s.match_reference, crate::postgame::Reference::RecentWins);
        assert_eq!(s.top_source, crate::top_builds::TopSource::Stats);
        let s: Settings =
            serde_json::from_str(r#"{"topSource": "leaders", "topRegion": "south_america"}"#)
                .unwrap();
        assert_eq!(s.top_source, crate::top_builds::TopSource::Leaders);
        assert_eq!(s.top_region, crate::top_builds::Region::SouthAmerica);
    }

    #[test]
    fn clamp_fixes_hand_edits() {
        let mut s = Settings {
            rank_tier: 40,
            days: 0,
            ..Default::default()
        };
        s.clamp();
        assert_eq!((s.rank_tier, s.days), (11, 1));
    }

    #[test]
    fn theme_size_is_limited() {
        let mut s = Settings {
            theme_size: Some((960.0, 9000.0)),
            ..Default::default()
        };
        assert_eq!(s.window_size(), (960.0, 1000.0, 720.0, 560.0));
        s.theme_size = Some((1.0, f64::NAN));
        assert_eq!(s.window_size(), (720.0, 560.0, 720.0, 560.0));
    }

    #[test]
    fn locale_comes_from_setting_then_steam() {
        let mut s = Settings {
            client_locale: "ko_KR".into(),
            ..Default::default()
        };
        assert_eq!(s.locale(Some("pt-BR")), "ko_KR");
        s.language = "ar_AE".into();
        assert_eq!(s.locale(Some("pt-BR")), "ar_AE");
        s.language.clear();
        s.client_locale.clear();
        assert_eq!(s.locale(Some("pt-BR")), "pt_BR");
        assert_eq!(s.locale(None), "en_US");
    }
}
