//! Settings (`~/.config/ricecalc/config.toml`) and rice/skin selection.
use serde::{Deserialize, Serialize};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    /// Follow the active RiceBowl rice.
    #[default]
    System,
    Windows10,
    Luna,
    Macos,
    /// Original noir-comic look (hard contours, square corners, red accent).
    Phantom,
}

impl Theme {
    pub const OFFERED: [Self; 5] = [
        Self::System,
        Self::Windows10,
        Self::Luna,
        Self::Macos,
        Self::Phantom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System (follow rice)",
            Self::Windows10 => "Windows 10",
            Self::Luna => "Luna",
            Self::Macos => "Mac",
            Self::Phantom => "Phantom",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name
            .trim()
            .to_ascii_lowercase()
            .replace(['_', ' '], "-")
            .as_str()
        {
            "system" | "default" => Some(Self::System),
            "windows10" | "windows-10" | "win10" | "10" | "cobalt" => Some(Self::Windows10),
            "xp" | "xp-luna" | "windows-xp" | "windowsxp" | "luna" => Some(Self::Luna),
            "macos" | "mac-os" | "mac" | "macrice" | "meridian" => Some(Self::Macos),
            "phantom" | "noir" | "noir-comic" => Some(Self::Phantom),
            _ => None,
        }
    }

    pub fn resolve(self, detected: Option<Self>) -> Self {
        match self {
            Self::System => detected
                .filter(|t| *t != Self::System)
                .unwrap_or(Self::Windows10),
            concrete => concrete,
        }
    }
}

/// Detect the active RiceBowl rice:
/// 1. Explicit overrides `RICEBOWL_RICE` / `RICEBOWL_THEME`.
/// 2. Live selection file `ricebowl/recipes/.active-recipe` (rewritten on every switch).
/// 3. Live `base_theme` from `RICEBOWL_RICEFIELD_THEME_FILE`.
/// 4. Fallback `RICEBOWL_DE_RECIPE` (may be stale after runtime switch).
pub fn detect_rice() -> Option<Theme> {
    for key in ["RICEBOWL_RICE", "RICEBOWL_THEME"] {
        if let Ok(val) = env::var(key)
            && let Some(theme) = Theme::parse(&val).filter(|t| *t != Theme::System)
        {
            return Some(theme);
        }
    }
    if let Some(active) = crate::active_theme::load()
        && let Some(theme) = Theme::parse(&active.base_theme).filter(|t| *t != Theme::System)
    {
        return Some(theme);
    }
    detect_rice_from(
        |key| env::var(key).ok(),
        |path| fs::read_to_string(path).ok(),
        || active_recipe_path().and_then(|path| read_active_recipe_file(&path)),
    )
}

pub fn detect_rice_from(
    var: impl Fn(&str) -> Option<String>,
    read: impl Fn(&str) -> Option<String>,
    active_recipe: impl Fn() -> Option<String>,
) -> Option<Theme> {
    for key in ["RICEBOWL_RICE", "RICEBOWL_THEME"] {
        if let Some(theme) = var(key)
            .and_then(|v| Theme::parse(&v))
            .filter(|t| *t != Theme::System)
        {
            return Some(theme);
        }
    }
    if let Some(theme) = active_recipe()
        .and_then(|source| parse_active_recipe(&source))
        .and_then(|id| theme_for_recipe_id(&id))
    {
        return Some(theme);
    }
    if let Some(theme) = var("RICEBOWL_RICEFIELD_THEME_FILE")
        .and_then(|file| read(&file))
        .and_then(|source| {
            source.lines().find_map(|line| {
                let (key, value) = line.split_once('=')?;
                (key.trim() == "base_theme")
                    .then(|| Theme::parse(value.trim().trim_matches('"')))
                    .flatten()
                    .filter(|t| *t != Theme::System)
            })
        })
    {
        return Some(theme);
    }
    var("RICEBOWL_DE_RECIPE")
        .and_then(|v| Theme::parse(&v))
        .filter(|t| *t != Theme::System)
}

/// Recipe id (from `.active-recipe`) to skin; unknown recipes give no answer.
pub fn theme_for_recipe_id(id: &str) -> Option<Theme> {
    match id {
        "win10" => Some(Theme::Windows10),
        "xp-luna-columns" | "xp-luna" => Some(Theme::Luna),
        "meridian" => Some(Theme::Macos),
        "phantom" => Some(Theme::Phantom),
        _ => None,
    }
}

/// `$XDG_CONFIG_HOME/ricebowl/recipes/.active-recipe` (XDG only if set and absolute).
pub fn active_recipe_path() -> Option<PathBuf> {
    let base = match env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        Some(xdg) if PathBuf::from(&xdg).is_absolute() => PathBuf::from(xdg),
        _ => PathBuf::from(env::var_os("HOME").filter(|v| !v.is_empty())?).join(".config"),
    };
    Some(base.join("ricebowl/recipes/.active-recipe"))
}

const ACTIVE_RECIPE_MAX_BYTES: u64 = 2048;

/// Read the selection file only if it is a plain, private file owned by us.
pub fn read_active_recipe_file(path: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let meta = fs::symlink_metadata(path).ok()?;
    // SAFETY: geteuid has no preconditions and cannot fail.
    let euid = unsafe { libc::geteuid() };
    if !meta.file_type().is_file()
        || meta.uid() != euid
        || meta.mode() & 0o077 != 0
        || meta.len() > ACTIVE_RECIPE_MAX_BYTES
    {
        return None;
    }
    fs::read_to_string(path).ok()
}

/// Strict extraction of the `"active":"<id>"` member; anything odd gives `None`.
pub fn parse_active_recipe(source: &str) -> Option<String> {
    let source = source.trim();
    if source.len() > ACTIVE_RECIPE_MAX_BYTES as usize
        || !source.starts_with('{')
        || !source.ends_with('}')
    {
        return None;
    }
    let mut rest = source;
    while let Some(pos) = rest.find("\"active\"") {
        rest = &rest[pos + "\"active\"".len()..];
        let Some(value) = rest
            .trim_start()
            .strip_prefix(':')
            .map(str::trim_start)
            .and_then(|v| v.strip_prefix('"'))
        else {
            continue;
        };
        let id = &value[..value.find('"')?];
        let mut chars = id.chars();
        let valid = (2..=32).contains(&id.len())
            && chars.next().is_some_and(|c| c.is_ascii_lowercase())
            && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        return valid.then(|| id.to_owned());
    }
    None
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Language {
    #[default]
    Auto,
    English,
    German,
    Romanian,
    French,
    Spanish,
    Italian,
    Portuguese,
    Dutch,
    Polish,
}

impl Language {
    pub const ALL: [Self; 10] = [
        Self::Auto,
        Self::English,
        Self::German,
        Self::Romanian,
        Self::French,
        Self::Spanish,
        Self::Italian,
        Self::Portuguese,
        Self::Dutch,
        Self::Polish,
    ];

    pub const fn native_label(self) -> &'static str {
        match self {
            Self::Auto => "Automatic",
            Self::English => "English",
            Self::German => "Deutsch",
            Self::Romanian => "Română",
            Self::French => "Français",
            Self::Spanish => "Español",
            Self::Italian => "Italiano",
            Self::Portuguese => "Português",
            Self::Dutch => "Nederlands",
            Self::Polish => "Polski",
        }
    }

    pub const fn is_partial(self) -> bool {
        matches!(
            self,
            Self::French
                | Self::Spanish
                | Self::Italian
                | Self::Portuguese
                | Self::Dutch
                | Self::Polish
        )
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Appearance {
    #[default]
    Auto,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CalcMode {
    #[default]
    Standard,
    Scientific,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AngleUnit {
    #[default]
    Deg,
    Rad,
}

pub fn resolve_dark(
    appearance: Appearance,
    system: Option<bool>,
    fallback: impl FnOnce() -> bool,
) -> bool {
    match appearance {
        Appearance::Light => false,
        Appearance::Dark => true,
        Appearance::Auto => system.unwrap_or_else(fallback),
    }
}

pub fn env_prefers_dark(var: impl Fn(&str) -> Option<String>) -> Option<bool> {
    if let Some(scheme) = var("RICEBOWL_COLOR_SCHEME").filter(|v| !v.trim().is_empty()) {
        let scheme = scheme.trim().to_ascii_lowercase();
        return Some(scheme == "prefer-dark" || scheme == "dark");
    }
    var("GTK_THEME")
        .filter(|v| !v.is_empty())
        .map(|v| {
            v.to_ascii_lowercase().ends_with(":dark") || v.to_ascii_lowercase().ends_with("-dark")
        })
        .filter(|dark| *dark)
}

pub const CONFIG_VERSION: u32 = 1;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Settings {
    pub config_version: u32,
    pub theme: Theme,
    pub language: Language,
    pub appearance: Appearance,
    pub mode: CalcMode,
    pub angle: AngleUnit,
    pub show_history: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            config_version: CONFIG_VERSION,
            theme: Theme::System,
            language: Language::Auto,
            appearance: Appearance::Auto,
            mode: CalcMode::Standard,
            angle: AngleUnit::Deg,
            show_history: false,
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        let Ok(path) = config_file() else {
            return Self::default();
        };
        fs::read_to_string(path)
            .ok()
            .and_then(|text| Self::parse(&text))
            .unwrap_or_default()
    }

    pub fn parse(text: &str) -> Option<Self> {
        let table: toml::Table = toml::from_str(text).ok()?;
        let mut settings: Self = table.try_into().ok()?;
        settings.config_version = CONFIG_VERSION;
        Some(settings)
    }

    pub fn save(&self) -> io::Result<()> {
        let path = config_file()?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let text = toml::to_string_pretty(self).map_err(io::Error::other)?;
        fs::write(path, text)
    }
}

pub fn config_file() -> io::Result<PathBuf> {
    if let Some(base) = env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        let base = PathBuf::from(base);
        if base.is_absolute() {
            return Ok(base.join("ricecalc/config.toml"));
        }
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "XDG_CONFIG_HOME must be absolute",
        ));
    }
    let home = env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?;
    Ok(PathBuf::from(home).join(".config/ricecalc/config.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_profile_beats_stale_de_recipe_and_explicit_beats_both() {
        let live_and_stale = |k: &str| match k {
            "RICEBOWL_RICEFIELD_THEME_FILE" => Some("/run/rf.toml".to_owned()),
            "RICEBOWL_DE_RECIPE" => Some("meridian".to_owned()),
            _ => None,
        };
        assert_eq!(
            detect_rice_from(
                live_and_stale,
                |_| Some("base_theme = \"xp-luna\"\n".to_owned()),
                || None
            ),
            Some(Theme::Luna)
        );
        let explicit = |k: &str| match k {
            "RICEBOWL_RICE" => Some("cobalt".to_owned()),
            "RICEBOWL_RICEFIELD_THEME_FILE" => Some("/run/rf.toml".to_owned()),
            _ => None,
        };
        assert_eq!(
            detect_rice_from(
                explicit,
                |_| Some("base_theme = \"xp-luna\"\n".to_owned()),
                || None
            ),
            Some(Theme::Windows10)
        );
    }

    fn no_env(_: &str) -> Option<String> {
        None
    }

    fn active(id: &str) -> impl Fn() -> Option<String> {
        let json = format!(
            "{{\"schema_version\":2,\"active\":\"{id}\",\"previous\":\"phantom\",\"active_sha256\":\"ab\"}}"
        );
        move || Some(json.clone())
    }

    #[test]
    fn phantom_is_parsed_offered_and_round_trips() {
        for name in ["phantom", "Noir", "noir_comic", "noir comic"] {
            assert_eq!(Theme::parse(name), Some(Theme::Phantom), "{name}");
        }
        assert!(Theme::OFFERED.contains(&Theme::Phantom));
        assert_eq!(Theme::Phantom.label(), "Phantom");
        let s = Settings {
            theme: Theme::Phantom,
            ..Settings::default()
        };
        let text = toml::to_string_pretty(&s).unwrap();
        assert!(text.contains("theme = \"phantom\""));
        assert_eq!(Settings::parse(&text).unwrap(), s);
    }

    #[test]
    fn active_recipe_maps_to_skins() {
        for (id, theme) in [
            ("win10", Theme::Windows10),
            ("xp-luna-columns", Theme::Luna),
            ("xp-luna", Theme::Luna),
            ("meridian", Theme::Macos),
            ("phantom", Theme::Phantom),
        ] {
            assert_eq!(
                detect_rice_from(no_env, |_| None, active(id)),
                Some(theme),
                "{id}"
            );
        }
        assert_eq!(detect_rice_from(no_env, |_| None, active("other")), None);
    }

    #[test]
    fn active_recipe_precedence() {
        let var = |k: &str| match k {
            "RICEBOWL_RICEFIELD_THEME_FILE" => Some("/run/rf.toml".to_owned()),
            "RICEBOWL_DE_RECIPE" => Some("meridian".to_owned()),
            _ => None,
        };
        let win7 = |_: &str| Some("base_theme = \"win7\"\n".to_owned());
        assert_eq!(
            detect_rice_from(var, win7, active("phantom")),
            Some(Theme::Phantom),
            "file beats profile and stale recipe"
        );
        let env_set = |k: &str| (k == "RICEBOWL_RICE").then(|| "luna".to_owned());
        assert_eq!(
            detect_rice_from(env_set, win7, active("phantom")),
            Some(Theme::Luna),
            "env beats file"
        );
        assert_eq!(
            detect_rice_from(var, |_| None, || None),
            Some(Theme::Macos),
            "DE recipe is the last fallback"
        );
        let phantom_de = |k: &str| (k == "RICEBOWL_DE_RECIPE").then(|| "phantom".to_owned());
        assert_eq!(
            detect_rice_from(phantom_de, |_| None, || None),
            Some(Theme::Phantom)
        );
    }

    #[test]
    fn malformed_active_recipe_is_ignored() {
        for bad in [
            "",
            "phantom",
            "{\"active\":\"Phantom\"}",
            "{\"active\":\"p\"}",
            "{\"active\":\"phantom\"",
            "{\"active\":phantom}",
            "{\"previous\":\"phantom\",\"active_sha256\":\"phantom\"}",
            "{\"active\":\"../x\"}",
        ] {
            assert_eq!(parse_active_recipe(bad), None, "{bad}");
        }
        assert_eq!(
            parse_active_recipe("{ \"previous\" : \"win10\", \"active\" : \"phantom\" }"),
            Some("phantom".to_owned())
        );
        let huge = format!("{{\"active\":\"phantom\",\"x\":\"{}\"}}", "a".repeat(3000));
        assert_eq!(parse_active_recipe(&huge), None);
    }

    #[test]
    fn active_recipe_file_checks() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let dir = env::temp_dir().join(format!("ricecalc-active-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let body = "{\"schema_version\":1,\"active\":\"phantom\",\"previous\":\"win10\"}";
        let file = dir.join("ok");
        fs::write(&file, body).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(read_active_recipe_file(&file).as_deref(), Some(body));

        let open = dir.join("open");
        fs::write(&open, body).unwrap();
        fs::set_permissions(&open, fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(read_active_recipe_file(&open), None, "group/world readable");

        let link = dir.join("link");
        symlink(&file, &link).unwrap();
        assert_eq!(read_active_recipe_file(&link), None, "symlink");

        let big = dir.join("big");
        fs::write(&big, "x".repeat(4096)).unwrap();
        fs::set_permissions(&big, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(read_active_recipe_file(&big), None, "oversized");
        assert_eq!(read_active_recipe_file(&dir.join("missing")), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_round_trip() {
        let s = Settings {
            theme: Theme::Macos,
            mode: CalcMode::Scientific,
            angle: AngleUnit::Rad,
            show_history: true,
            ..Settings::default()
        };
        let toml_text = toml::to_string_pretty(&s).unwrap();
        assert_eq!(Settings::parse(&toml_text).unwrap(), s);
        assert_eq!(Settings::parse("= broken"), None);
    }

    #[test]
    fn explicit_appearance_beats_system() {
        assert!(!resolve_dark(Appearance::Light, Some(true), || true));
        assert!(resolve_dark(Appearance::Dark, Some(false), || false));
        assert!(resolve_dark(Appearance::Auto, Some(true), || false));
    }
}
