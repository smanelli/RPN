//! Gestione delle preferenze dell'applicazione su file INI per Windows.
//!
//! Le preferenze sono memorizzate in formato INI semplice:
//! - `$RPN_CONFIG_DIR/prefs.ini` se `RPN_CONFIG_DIR` è impostata;
//! - altrimenti `%APPDATA%\RPN\prefs.ini`;
//! - altrimenti `%USERPROFILE%\.config\rpn\prefs.ini` (fallback su `.config/rpn/prefs.ini`).
//!
//! Nessuna operazione va mai in panico: valori mancanti o sconosciuti ripiegano
//! silenziosamente sui valori predefiniti.

use std::path::{Path, PathBuf};

use rpn_core::{AngleMode, Base, DisplayFormat, DisplayStyle};
use rpn_layout::ViewMode;

pub const PREF_KEY_VIEW_MODE: &str = "view_mode";
pub const PREF_KEY_ANGLE_MODE: &str = "angle_mode";
pub const PREF_KEY_PROGRAMMER_BASE: &str = "programmer_base";
pub const PREF_KEY_APPEARANCE: &str = "appearance";
pub const PREF_KEY_DISPLAY_FORMAT: &str = "display_format";
pub const PREF_KEY_DISPLAY_DECIMALS: &str = "display_decimals";

/// Insieme delle preferenze persistite dell'applicazione.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preferences {
    pub view_mode: ViewMode,
    pub angle_mode: AngleMode,
    pub programmer_base: Base,
    pub appearance: Option<String>,
    pub display_style: DisplayStyle,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            view_mode: ViewMode::Standard,
            angle_mode: AngleMode::Deg,
            programmer_base: Base::Dec,
            appearance: None,
            display_style: DisplayStyle::default(),
        }
    }
}

#[must_use]
pub const fn display_format_as_str(format: DisplayFormat) -> &'static str {
    match format {
        DisplayFormat::Norm => "norm",
        DisplayFormat::Fix => "fix",
        DisplayFormat::Sci => "sci",
        DisplayFormat::Eng => "eng",
    }
}

#[must_use]
pub fn display_format_from_str_lossy(s: &str) -> DisplayFormat {
    match s.trim().to_ascii_lowercase().as_str() {
        "fix" => DisplayFormat::Fix,
        "sci" => DisplayFormat::Sci,
        "eng" => DisplayFormat::Eng,
        _ => DisplayFormat::Norm,
    }
}

/// Determina la directory di configurazione da utilizzare per Windows.
#[must_use]
pub fn config_dir_path() -> PathBuf {
    if let Ok(dir) = std::env::var("RPN_CONFIG_DIR")
        && !dir.trim().is_empty()
    {
        return PathBuf::from(dir.trim());
    }
    if let Ok(appdata) = std::env::var("APPDATA")
        && !appdata.trim().is_empty()
    {
        return PathBuf::from(appdata.trim()).join("RPN");
    }
    if let Ok(userprofile) = std::env::var("USERPROFILE")
        && !userprofile.trim().is_empty()
    {
        return PathBuf::from(userprofile.trim())
            .join(".config")
            .join("rpn");
    }
    if let Ok(home) = std::env::var("HOME")
        && !home.trim().is_empty()
    {
        return PathBuf::from(home.trim()).join(".config").join("rpn");
    }
    PathBuf::from(".config").join("rpn")
}

/// Determina il percorso assoluto del file `prefs.ini`.
#[must_use]
pub fn config_file_path() -> PathBuf {
    config_dir_path().join("prefs.ini")
}

/// Esegue il parsing di una stringa in formato INI estraendo le preferenze note.
///
/// Qualsiasi linea non valida, commento o valore sconosciuto viene ignorato
/// senza generare errori o panico.
#[must_use]
pub fn parse_ini(content: &str) -> Preferences {
    let mut prefs = Preferences::default();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            continue;
        }

        let Some((key, val)) = trimmed.split_once('=') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let val = val.trim();

        match key.as_str() {
            PREF_KEY_VIEW_MODE => {
                prefs.view_mode = ViewMode::from_str_lossy(val);
            }
            PREF_KEY_ANGLE_MODE => {
                prefs.angle_mode = rpn_layout::angle_mode_from_str_lossy(val);
            }
            PREF_KEY_PROGRAMMER_BASE => {
                prefs.programmer_base = rpn_layout::base_from_str_lossy(val);
            }
            PREF_KEY_APPEARANCE => {
                let lower = val.to_ascii_lowercase();
                if matches!(lower.as_str(), "light" | "dark" | "system") {
                    prefs.appearance = Some(lower);
                }
            }
            PREF_KEY_DISPLAY_FORMAT => {
                let parts: Vec<&str> = val.split_whitespace().collect();
                if parts.len() >= 2 {
                    let fmt = display_format_from_str_lossy(parts[0]);
                    let dec = parts[1]
                        .parse::<u8>()
                        .unwrap_or(prefs.display_style.decimals);
                    prefs.display_style = DisplayStyle {
                        format: fmt,
                        decimals: dec.min(9),
                    };
                } else if !parts.is_empty() {
                    let fmt = display_format_from_str_lossy(parts[0]);
                    prefs.display_style.format = fmt;
                }
            }
            PREF_KEY_DISPLAY_DECIMALS => {
                if let Ok(dec) = val.parse::<u8>() {
                    prefs.display_style.decimals = dec.min(9);
                }
            }
            _ => {}
        }
    }
    prefs
}

/// Formatta la struttura `Preferences` come file INI.
#[must_use]
pub fn format_ini(prefs: &Preferences) -> String {
    let mut out = String::from("[preferences]\n");
    out.push_str(&format!(
        "{PREF_KEY_VIEW_MODE} = {}\n",
        prefs.view_mode.as_str()
    ));
    out.push_str(&format!(
        "{PREF_KEY_ANGLE_MODE} = {}\n",
        rpn_layout::angle_mode_as_str(prefs.angle_mode)
    ));
    out.push_str(&format!(
        "{PREF_KEY_PROGRAMMER_BASE} = {}\n",
        rpn_layout::base_as_str(prefs.programmer_base)
    ));
    if let Some(ref app) = prefs.appearance {
        out.push_str(&format!("{PREF_KEY_APPEARANCE} = {app}\n"));
    }
    out.push_str(&format!(
        "{PREF_KEY_DISPLAY_FORMAT} = {}\n",
        display_format_as_str(prefs.display_style.format)
    ));
    out.push_str(&format!(
        "{PREF_KEY_DISPLAY_DECIMALS} = {}\n",
        prefs.display_style.decimals
    ));
    out
}

/// Carica le preferenze dal file `prefs.ini` o restituisce il default.
#[must_use]
pub fn load_preferences() -> Preferences {
    load_from_path(&config_file_path())
}

/// Carica le preferenze da un percorso specificato.
#[must_use]
pub fn load_from_path(path: &Path) -> Preferences {
    let Ok(content) = std::fs::read_to_string(path) else {
        return Preferences::default();
    };
    parse_ini(&content)
}

/// Salva le preferenze nel percorso standard `prefs.ini`.
pub fn save_preferences(prefs: &Preferences) -> Result<(), String> {
    save_to_path(&config_file_path(), prefs)
}

/// Salva le preferenze in un percorso specifico creando le cartelle mancanti.
pub fn save_to_path(path: &Path, prefs: &Preferences) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let content = format_ini(prefs);
    std::fs::write(path, content).map_err(|e| e.to_string())
}

/// Salva la modalità di visualizzazione nelle preferenze.
#[allow(dead_code)]
pub fn save_pref_view_mode(mode: ViewMode) {
    let mut prefs = load_preferences();
    prefs.view_mode = mode;
    let _ = save_preferences(&prefs);
}

/// Salva la modalità angolare nelle preferenze.
#[allow(dead_code)]
pub fn save_pref_angle_mode(mode: AngleMode) {
    let mut prefs = load_preferences();
    prefs.angle_mode = mode;
    let _ = save_preferences(&prefs);
}

/// Salva la base del programmatore nelle preferenze.
#[allow(dead_code)]
pub fn save_pref_programmer_base(base: Base) {
    let mut prefs = load_preferences();
    prefs.programmer_base = base;
    let _ = save_preferences(&prefs);
}

/// Salva lo stile di visualizzazione nelle preferenze.
#[allow(dead_code)]
pub fn save_pref_display_style(style: DisplayStyle) {
    let mut prefs = load_preferences();
    prefs.display_style = style;
    let _ = save_preferences(&prefs);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_missing_file_returns_defaults_without_panic() {
        let nonexistent = Path::new("/path/that/does/not/exist/for/rpn/prefs.ini");
        let prefs = load_from_path(nonexistent);
        assert_eq!(prefs, Preferences::default());
        assert_eq!(prefs.view_mode, ViewMode::Standard);
        assert_eq!(prefs.angle_mode, AngleMode::Deg);
        assert_eq!(prefs.programmer_base, Base::Dec);
        assert_eq!(prefs.display_style, DisplayStyle::default());
    }

    #[test]
    fn test_corrupt_content_returns_defaults_without_panic() {
        let corrupt_ini = "
            not an ini line at all
            [broken
            = something
            key_without_val=
            view_mode = invalid_alien_view
            angle_mode = turns
            programmer_base = base_64
            display_format = unknown_alien_format
            display_decimals = 999
            # comment
            ; another comment
        ";
        let prefs = parse_ini(corrupt_ini);
        assert_eq!(prefs.view_mode, ViewMode::Standard);
        assert_eq!(prefs.angle_mode, AngleMode::Deg);
        assert_eq!(prefs.programmer_base, Base::Dec);
        assert_eq!(
            prefs.display_style,
            DisplayStyle {
                format: DisplayFormat::Norm,
                decimals: 4,
            }
        );
    }

    #[test]
    fn test_round_trip_preferences_in_isolated_dir() {
        let temp_dir = std::env::temp_dir().join(format!(
            "rpn_test_win_prefs_{}_{}",
            std::process::id(),
            fastrand_or_fallback()
        ));
        let file_path = temp_dir.join("prefs.ini");

        let mut prefs = Preferences {
            view_mode: ViewMode::Scientific,
            angle_mode: AngleMode::Grad,
            programmer_base: Base::Hex,
            appearance: Some("dark".to_string()),
            display_style: DisplayStyle {
                format: DisplayFormat::Sci,
                decimals: 5,
            },
        };

        save_to_path(&file_path, &prefs).expect("salvataggio riuscito");
        let reloaded = load_from_path(&file_path);
        assert_eq!(reloaded, prefs);

        // Modifica stile a Fix 2
        prefs.display_style = DisplayStyle {
            format: DisplayFormat::Fix,
            decimals: 2,
        };
        save_to_path(&file_path, &prefs).expect("secondo salvataggio riuscito");
        let reloaded2 = load_from_path(&file_path);
        assert_eq!(
            reloaded2.display_style,
            DisplayStyle {
                format: DisplayFormat::Fix,
                decimals: 2,
            }
        );

        // Modifica stile a Eng 0
        prefs.display_style = DisplayStyle {
            format: DisplayFormat::Eng,
            decimals: 0,
        };
        save_to_path(&file_path, &prefs).expect("terzo salvataggio riuscito");
        let reloaded3 = load_from_path(&file_path);
        assert_eq!(
            reloaded3.display_style,
            DisplayStyle {
                format: DisplayFormat::Eng,
                decimals: 0,
            }
        );

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_parse_display_format_composite_and_separate() {
        let ini_composite = "
            [preferences]
            display_format = FIX 2
        ";
        let prefs1 = parse_ini(ini_composite);
        assert_eq!(
            prefs1.display_style,
            DisplayStyle {
                format: DisplayFormat::Fix,
                decimals: 2,
            }
        );

        let ini_separate = "
            [preferences]
            display_format = sci
            display_decimals = 7
        ";
        let prefs2 = parse_ini(ini_separate);
        assert_eq!(
            prefs2.display_style,
            DisplayStyle {
                format: DisplayFormat::Sci,
                decimals: 7,
            }
        );
    }

    #[test]
    fn test_rpn_config_dir_environment_override_protects_real_config() {
        let temp_dir = std::env::temp_dir().join(format!(
            "rpn_test_win_env_override_{}_{}",
            std::process::id(),
            fastrand_or_fallback()
        ));
        let expected_file = temp_dir.join("prefs.ini");

        // Assicura che prima del test il file non esista
        assert!(!expected_file.exists());

        // Calcola il percorso reale utente per dimostrare che non viene toccato
        let real_config_path = if let Ok(appdata) = std::env::var("APPDATA") {
            PathBuf::from(appdata).join("RPN").join("prefs.ini")
        } else if let Ok(userprofile) = std::env::var("USERPROFILE") {
            PathBuf::from(userprofile)
                .join(".config")
                .join("rpn")
                .join("prefs.ini")
        } else if let Ok(home) = std::env::var("HOME") {
            PathBuf::from(home)
                .join(".config")
                .join("rpn")
                .join("prefs.ini")
        } else {
            PathBuf::from(".config/rpn/prefs.ini")
        };

        let real_mtime_before = std::fs::metadata(&real_config_path)
            .and_then(|m| m.modified())
            .ok();

        // Imposta l'override tramite RPN_CONFIG_DIR (richiede blocco unsafe in Rust 2024)
        unsafe {
            std::env::set_var("RPN_CONFIG_DIR", &temp_dir);
        }

        let resolved_dir = config_dir_path();
        assert_eq!(
            resolved_dir, temp_dir,
            "config_dir_path deve rispettare RPN_CONFIG_DIR"
        );
        let resolved_file = config_file_path();
        assert_eq!(
            resolved_file, expected_file,
            "config_file_path deve puntare al file isolato"
        );

        // Salva le preferenze di test
        let test_prefs = Preferences {
            view_mode: ViewMode::Programmer,
            angle_mode: AngleMode::Rad,
            programmer_base: Base::Bin,
            display_style: DisplayStyle {
                format: DisplayFormat::Fix,
                decimals: 3,
            },
            ..Default::default()
        };

        save_preferences(&test_prefs).expect("salvataggio in temp_dir");
        assert!(
            expected_file.exists(),
            "Il file isolato deve essere stato creato"
        );

        let loaded = load_preferences();
        assert_eq!(
            loaded, test_prefs,
            "Le preferenze rilette devono coincidere"
        );

        // Rimuove l'override (richiede blocco unsafe in Rust 2024)
        unsafe {
            std::env::remove_var("RPN_CONFIG_DIR");
        }

        // Verifica che la vera configurazione utente sia intatta
        let real_mtime_after = std::fs::metadata(&real_config_path)
            .and_then(|m| m.modified())
            .ok();
        assert_eq!(
            real_mtime_before, real_mtime_after,
            "La vera configurazione dell'utente non deve essere stata modificata!"
        );

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    fn fastrand_or_fallback() -> u64 {
        use std::time::SystemTime;
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(42)
    }
}
