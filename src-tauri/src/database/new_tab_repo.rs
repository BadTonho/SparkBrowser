//! Device-local customization. Deliberately absent from backup serialization.
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct City {
    pub name: String,
    pub region: String,
    pub country: String,
    pub latitude: f64,
    pub longitude: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub audio_background: AudioBackground,
    pub weather_enabled: bool,
    pub gmail_enabled: bool,
    pub spotify_enabled: bool,
    /// Show the Spotify now-playing card at the bottom of the vertical-tabs sidebar.
    pub spotify_sidebar: bool,
    pub spotify_client_id: String,
    pub youtube_enabled: bool,
    /// Also show the now-playing card at the bottom of the vertical-tabs sidebar.
    pub youtube_sidebar: bool,
    /// Show the now-playing card on the new tab page (can be off while the sidebar card is on).
    pub youtube_new_tab: bool,
    /// The Discord card on the new tab page. Either place turned on keeps the Discord panel connected.
    pub discord_new_tab: bool,
    /// The Discord card at the bottom of the vertical-tabs sidebar.
    pub discord_sidebar: bool,
    pub automatic_location: bool,
    pub fahrenheit: bool,
    pub city: Option<City>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            audio_background: AudioBackground::default(),
            weather_enabled: false,
            gmail_enabled: false,
            spotify_enabled: false,
            spotify_sidebar: false,
            spotify_client_id: String::new(),
            youtube_enabled: false,
            youtube_sidebar: true,
            youtube_new_tab: true,
            discord_new_tab: false,
            discord_sidebar: false,
            automatic_location: false,
            fahrenheit: false,
            city: None,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct AudioBackground {
    pub enabled: bool,
    pub color: String,
    pub intensity: f64,
    /// How visible the whole effect is: 1.0 opaque, lower is more transparent.
    pub opacity: f64,
    pub style: String,
    /// The user's own background music; the equalizer follows it when one is chosen.
    pub music: Music,
}
/// Background music for the new tab: where it comes from and when it plays.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Music {
    /// `none`, `file` (a file kept by the page), `tab` (a page in a tab) or `video` (the background video).
    pub source: String,
    /// `new_tab`: only while a new tab is visible. `continuous`: keeps playing once started.
    pub playback: String,
    /// 0–100.
    pub volume: u8,
    /// The page that plays the music for `tab`: pasted by the user or taken from the chosen tab.
    pub link: Option<String>,
    /// The tab that plays it during this session.
    pub tab_id: Option<String>,
}
pub const MUSIC_SOURCES: [&str; 4] = ["none", "file", "tab", "video"];
pub const MUSIC_PLAYBACK: [&str; 2] = ["new_tab", "continuous"];
pub const MUSIC_LINK_MAX: usize = 2048;
impl Default for Music {
    fn default() -> Self {
        Self {
            source: "none".into(),
            playback: "new_tab".into(),
            volume: 70,
            link: None,
            tab_id: None,
        }
    }
}
impl Music {
    pub fn validate(&self) -> Result<(), String> {
        let link_ok = self.link.as_deref().is_none_or(|link| {
            link.len() <= MUSIC_LINK_MAX
                && tauri::Url::parse(link).is_ok_and(|u| matches!(u.scheme(), "http" | "https"))
        });
        let tab_ok = self
            .tab_id
            .as_deref()
            .is_none_or(|id| !id.is_empty() && id.len() <= 128);
        if !MUSIC_SOURCES.contains(&self.source.as_str())
            || !MUSIC_PLAYBACK.contains(&self.playback.as_str())
            || self.volume > 100
            || !link_ok
            || !tab_ok
        {
            return Err("invalid_settings".into());
        }
        Ok(())
    }
    /// The music comes from a tab that the visualizer should follow alone.
    pub fn followed_tab(&self) -> Option<&str> {
        (self.source == "tab")
            .then_some(self.tab_id.as_deref())
            .flatten()
    }
}
/// Visual styles the new-tab canvas knows how to draw (see `public/new-tab/audio-styles.js`).
pub const AUDIO_STYLES: [&str; 20] = [
    "bars",
    "wave",
    "area",
    "lines",
    "pulse",
    "radial",
    "ring",
    "concentric",
    "spiral",
    "vinyl",
    "dots",
    "particles",
    "bubbles",
    "fireflies",
    "glow",
    "orbs",
    "spectrogram",
    "aurora",
    "polygon",
    "terrain",
];
impl Default for AudioBackground {
    fn default() -> Self {
        Self {
            enabled: false,
            color: "#1db954".into(),
            intensity: 1.0,
            opacity: 1.0,
            style: "bars".into(),
            music: Music::default(),
        }
    }
}
impl AudioBackground {
    pub fn validate(&self) -> Result<(), String> {
        if self.color.len() != 7
            || !self.color.starts_with('#')
            || !self.color.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
            || !self.intensity.is_finite()
            || !(0.25..=4.0).contains(&self.intensity)
            || !self.opacity.is_finite()
            || !(0.1..=1.0).contains(&self.opacity)
            || !AUDIO_STYLES.contains(&self.style.as_str())
        {
            return Err("invalid_settings".into());
        }
        self.music.validate()
    }
}
impl Settings {
    pub fn validate(&self) -> Result<(), String> {
        self.audio_background.validate()?;
        if !self.spotify_client_id.is_empty()
            && (self.spotify_client_id.len() != 32
                || !self
                    .spotify_client_id
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit()))
        {
            return Err("invalid_settings".into());
        }
        if let Some(city) = &self.city {
            if city.name.trim().is_empty()
                || [&city.name, &city.region, &city.country]
                    .iter()
                    .any(|s| s.len() > 200)
                || !city.latitude.is_finite()
                || !city.longitude.is_finite()
                || !(-90.0..=90.0).contains(&city.latitude)
                || !(-180.0..=180.0).contains(&city.longitude)
            {
                return Err("invalid_settings".into());
            }
        }
        Ok(())
    }
}
pub fn migrate(conn: &Connection) -> Result<(), String> {
    super::migrations::apply(conn, "new-tab-widgets-v1", |conn| {
        conn.execute_batch("CREATE TABLE IF NOT EXISTS new_tab_settings (id INTEGER PRIMARY KEY CHECK(id=1), value TEXT NOT NULL)").map_err(|_| "settings_unavailable".into())
    })?;
    super::migrations::apply(conn, "new-tab-spotify-account-v1", |conn| {
        conn.execute_batch("CREATE TABLE IF NOT EXISTS new_tab_spotify_account (id INTEGER PRIMARY KEY CHECK(id=1), disconnected INTEGER NOT NULL)").map_err(|_| "settings_unavailable".into())
    })?;
    super::migrations::apply(conn, "new-tab-account-revocation-v1", |conn| {
        conn.execute_batch("CREATE TABLE IF NOT EXISTS new_tab_account_state (id INTEGER PRIMARY KEY CHECK(id=1), disconnected INTEGER NOT NULL)").map_err(|_|"settings_unavailable".into())
    })
}
pub fn spotify_disconnected(conn: &Connection) -> Result<bool, String> {
    conn.query_row(
        "SELECT disconnected FROM new_tab_spotify_account WHERE id=1",
        [],
        |r| r.get(0),
    )
    .optional()
    .map(|v| v.unwrap_or(true))
    .map_err(|_| "settings_unavailable".into())
}
pub fn set_spotify_disconnected(conn: &Connection, value: bool) -> Result<(), String> {
    conn.execute("INSERT INTO new_tab_spotify_account(id,disconnected) VALUES(1,?1) ON CONFLICT(id) DO UPDATE SET disconnected=excluded.disconnected", [value])
        .map(|_| ()).map_err(|_| "settings_unavailable".into())
}
pub fn account_disconnected(conn: &Connection) -> Result<bool, String> {
    conn.query_row(
        "SELECT disconnected FROM new_tab_account_state WHERE id=1",
        [],
        |r| r.get(0),
    )
    .optional()
    .map(|v| v.unwrap_or(false))
    .map_err(|_| "settings_unavailable".into())
}
pub fn set_account_disconnected(conn: &Connection, disconnected: bool) -> Result<(), String> {
    conn.execute("INSERT INTO new_tab_account_state(id,disconnected) VALUES(1,?1) ON CONFLICT(id) DO UPDATE SET disconnected=excluded.disconnected",[disconnected]).map(|_|()).map_err(|_|"settings_unavailable".into())
}
pub fn load(conn: &Connection) -> Result<Settings, String> {
    let raw: Option<String> = conn
        .query_row("SELECT value FROM new_tab_settings WHERE id=1", [], |r| {
            r.get(0)
        })
        .optional()
        .map_err(|_| "settings_unavailable")?;
    let settings: Settings = raw
        .map(|v| serde_json::from_str(&v))
        .transpose()
        .map_err(|_| "settings_unavailable")?
        .unwrap_or_default();
    settings.validate()?;
    Ok(settings)
}
pub fn save(conn: &Connection, settings: &Settings) -> Result<(), String> {
    settings.validate()?;
    conn.execute("INSERT INTO new_tab_settings(id,value) VALUES(1,?1) ON CONFLICT(id) DO UPDATE SET value=excluded.value", [serde_json::to_string(settings).map_err(|_| "invalid_settings")?]).map_err(|_| "settings_unavailable")?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn audio_preferences_are_bounded_and_old_settings_keep_the_effect_disabled() {
        let mut s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.audio_background, AudioBackground::default());
        s.audio_background.enabled = true;
        for color in ["red", "#12345", "#1234567", "#gggggg"] {
            s.audio_background.color = color.into();
            assert!(s.validate().is_err());
        }
        s.audio_background.color = "#Ab12ef".into();
        for intensity in [f64::NAN, f64::INFINITY, 0.0, 0.2, 4.1] {
            s.audio_background.intensity = intensity;
            assert!(s.validate().is_err());
        }
        for intensity in [0.25, 3.0, 4.0] {
            s.audio_background.intensity = intensity;
            assert!(s.validate().is_ok());
        }
        for opacity in [f64::NAN, 0.0, 0.05, 1.1] {
            s.audio_background.opacity = opacity;
            assert!(s.validate().is_err());
        }
        for opacity in [0.1, 0.5, 1.0] {
            s.audio_background.opacity = opacity;
            assert!(s.validate().is_ok());
        }
        s.audio_background.intensity = 1.5;
        for style in ["", "Bars", "unknown", "wave "] {
            s.audio_background.style = style.into();
            assert!(s.validate().is_err());
        }
        for style in AUDIO_STYLES {
            s.audio_background.style = style.into();
            assert!(s.validate().is_ok());
        }
        s.audio_background.style = "radial".into();
        let db = Connection::open_in_memory().unwrap();
        migrate(&db).unwrap();
        save(&db, &s).unwrap();
        assert_eq!(load(&db).unwrap(), s);
    }
    #[test]
    fn music_is_off_by_default_bounded_and_old_settings_still_load() {
        let old: Settings =
            serde_json::from_str(r##"{"audio_background":{"enabled":true,"color":"#112233","intensity":1,"opacity":1,"style":"bars"}}"##)
                .unwrap();
        assert_eq!(old.audio_background.music, Music::default());
        assert_eq!(old.audio_background.music.source, "none");
        assert!(old.audio_background.music.followed_tab().is_none());
        let mut s = old.clone();
        for source in ["", "File", "spotify"] {
            s.audio_background.music.source = source.into();
            assert!(s.validate().is_err());
        }
        for source in MUSIC_SOURCES {
            s.audio_background.music.source = source.into();
            assert!(s.validate().is_ok());
        }
        s.audio_background.music.playback = "always".into();
        assert!(s.validate().is_err());
        s.audio_background.music.playback = "continuous".into();
        s.audio_background.music.volume = 101;
        assert!(s.validate().is_err());
        s.audio_background.music.volume = 100;
        for link in [
            "javascript:alert(1)",
            "file:///C:/music.mp3",
            "not a link",
            &format!("https://a.b/{}", "x".repeat(MUSIC_LINK_MAX)),
        ] {
            s.audio_background.music.link = Some(link.into());
            assert!(s.validate().is_err(), "{link}");
        }
        s.audio_background.music.link = Some("https://music.example/radio".into());
        s.audio_background.music.tab_id = Some(String::new());
        assert!(s.validate().is_err());
        s.audio_background.music.tab_id = Some("tab-1".into());
        s.audio_background.music.source = "tab".into();
        assert!(s.validate().is_ok());
        assert_eq!(s.audio_background.music.followed_tab(), Some("tab-1"));
        s.audio_background.music.source = "file".into();
        assert!(s.audio_background.music.followed_tab().is_none());
        let db = Connection::open_in_memory().unwrap();
        migrate(&db).unwrap();
        save(&db, &s).unwrap();
        assert_eq!(load(&db).unwrap(), s);
    }
    #[test]
    fn the_discord_widget_is_off_until_chosen() {
        let fresh = Settings::default();
        assert!(!fresh.discord_new_tab && !fresh.discord_sidebar);
        let old: Settings = serde_json::from_str(r#"{"youtube_enabled":true}"#).unwrap();
        assert!(!old.discord_new_tab && !old.discord_sidebar);
    }

    #[test]
    fn youtube_widget_is_off_by_default_and_old_settings_show_it_in_the_sidebar_once_enabled() {
        let fresh = Settings::default();
        assert!(!fresh.youtube_enabled);
        assert!(fresh.youtube_sidebar);
        let old: Settings = serde_json::from_str(r#"{"weather_enabled":true}"#).unwrap();
        assert!(!old.youtube_enabled);
        assert!(old.youtube_sidebar, "missing field keeps the default");
        let hidden: Settings =
            serde_json::from_str(r#"{"youtube_enabled":true,"youtube_sidebar":false}"#).unwrap();
        assert!(hidden.youtube_enabled && !hidden.youtube_sidebar);
        assert!(serde_json::from_str::<Settings>(r#"{"youtube_sidebar":"yes"}"#).is_err());
        let db = Connection::open_in_memory().unwrap();
        migrate(&db).unwrap();
        save(&db, &hidden).unwrap();
        assert_eq!(load(&db).unwrap(), hidden);
    }
    #[test]
    fn spotify_defaults_client_validation_and_disconnection_are_independent() {
        let mut s: Settings = serde_json::from_str(r#"{"weather_enabled":true}"#).unwrap();
        assert!(!s.spotify_enabled);
        assert!(s.spotify_client_id.is_empty());
        s.spotify_client_id = "a".repeat(32);
        assert!(s.validate().is_ok());
        s.spotify_client_id = "g".repeat(32);
        assert!(s.validate().is_err());
        let db = Connection::open_in_memory().unwrap();
        migrate(&db).unwrap();
        assert!(spotify_disconnected(&db).unwrap());
        set_spotify_disconnected(&db, false).unwrap();
        assert!(!spotify_disconnected(&db).unwrap());
        set_account_disconnected(&db, true).unwrap();
        assert!(!spotify_disconnected(&db).unwrap());
        set_spotify_disconnected(&db, true).unwrap();
        assert!(spotify_disconnected(&db).unwrap());
    }
    #[test]
    fn migration_defaults_roundtrip_and_validation() {
        let db = Connection::open_in_memory().unwrap();
        migrate(&db).unwrap();
        migrate(&db).unwrap();
        assert_eq!(load(&db).unwrap(), Settings::default());
        let mut s = Settings {
            weather_enabled: true,
            city: Some(City {
                name: "São Paulo".into(),
                region: "SP".into(),
                country: "BR".into(),
                latitude: -23.5,
                longitude: -46.6,
            }),
            ..Default::default()
        };
        save(&db, &s).unwrap();
        assert_eq!(load(&db).unwrap(), s);
        s.city.as_mut().unwrap().latitude = 91.0;
        assert!(save(&db, &s).is_err());
        assert_ne!(load(&db).unwrap(), s);
    }
    #[test]
    fn local_customization_never_enters_backup_data() {
        let db = Connection::open_in_memory().unwrap();
        crate::database::connection::initialize_schema(&db).unwrap();
        save(
            &db,
            &Settings {
                weather_enabled: true,
                spotify_enabled: true,
                spotify_client_id: "0123456789abcdef".repeat(2),
                city: Some(City {
                    name: "private city marker".into(),
                    region: "region".into(),
                    country: "country".into(),
                    latitude: 12.345,
                    longitude: 67.89,
                }),
                ..Default::default()
            },
        )
        .unwrap();
        let exported =
            serde_json::to_string(&crate::database::backup_repo::collect(&db).unwrap()).unwrap();
        assert!(!exported.contains("private city marker"));
        assert!(!exported.contains("weather_enabled"));
        assert!(!exported.contains("spotify_"));
        assert!(!exported.contains("audio_background"));
        assert!(!exported.contains(&"0123456789abcdef".repeat(2)));
    }
}
