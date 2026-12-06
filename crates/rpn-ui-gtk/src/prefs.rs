//! Gestione delle preferenze dell'applicazione su file INI.
//!
//! Rispetta la decisione architetturale: niente GSettings.
//! Le preferenze sono memorizzate in formato INI semplice:
//! - `$RPN_CONFIG_DIR/prefs.ini` se `RPN_CONFIG_DIR` è impostata;
//! - altrimenti `$XDG_CONFIG_HOME/rpn/prefs.ini`;
//! - altrimenti `$HOME/.config/rpn/prefs.ini` (fallback su `.config/rpn/prefs.ini`).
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

/// Determina la directory di configurazione da utilizzare.
#[must_use]
pub fn config_dir_path() -> PathBuf {
    if let Ok(dir) = std::env::var("RPN_CONFIG_DIR")
        && !dir.trim().is_empty()
    {
        return PathBuf::from(dir.trim());
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
        && !xdg.trim().is_empty()
    {
        return PathBuf::from(xdg.trim()).join("rpn");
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
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with(';')
            || trimmed.starts_with('[')
        {
            continue;
        }
        if let Some((raw_k, raw_v)) = trimmed.split_once('=') {
            let key = raw_k.trim().to_ascii_lowercase();
            let val = raw_v.trim();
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
                    prefs.appearance = Some(val.to_string());
                }
                PREF_KEY_DISPLAY_FORMAT => {
                    let tokens: Vec<&str> = val.split_whitespace().collect();
                    if !tokens.is_empty() {
                        prefs.display_style.format = display_format_from_str_lossy(tokens[0]);
                        if tokens.len() >= 2
                            && let Ok(d) = tokens[1].parse::<u8>()
                            && d <= 9
                        {
                            prefs.display_style.decimals = d;
                        }
                    }
                }
                PREF_KEY_DISPLAY_DECIMALS => {
                    if let Ok(d) = val.trim().parse::<u8>()
                        && d <= 9
                    {
                        prefs.display_style.decimals = d;
                    }
                }
                _ => {}
            }
        }
    }
    prefs
}

/// Serializza le preferenze correnti in una stringa INI leggibile.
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

/// Carica le preferenze dal file indicato dal percorso.
///
/// Se il file non esiste o si verifica un errore di lettura, restituisce
/// i valori predefiniti senza mai interrompere l'esecuzione.
#[must_use]
pub fn load_from_path(path: &Path) -> Preferences {
    match std::fs::read_to_string(path) {
        Ok(content) => parse_ini(&content),
        Err(_) => Preferences::default(),
    }
}

/// Salva le preferenze nel file indicato dal percorso.
///
/// Crea le directory genitrici necessarie se non ancora presenti.
pub fn save_to_path(path: &Path, prefs: &Preferences) -> Result<(), std::io::Error> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let content = format_ini(prefs);
    std::fs::write(path, content)
}

/// Carica le preferenze dall'ubicazione canonica (o da `RPN_CONFIG_DIR`).
#[must_use]
pub fn load_preferences() -> Preferences {
    let path = config_file_path();
    load_from_path(&path)
}

/// Salva le preferenze nell'ubicazione canonica (o in `RPN_CONFIG_DIR`).
pub fn save_preferences(prefs: &Preferences) -> Result<(), std::io::Error> {
    let path = config_file_path();
    save_to_path(&path, prefs)
}

/// Salva la modalità della vista nelle preferenze.
pub fn save_pref_view_mode(mode: ViewMode) {
    let mut prefs = load_preferences();
    prefs.view_mode = mode;
    if let Err(err) = save_preferences(&prefs) {
        eprintln!("rpn-ui-gtk: salvataggio preferenza vista fallito: {err}");
    }
}

/// Salva l'unità angolare nelle preferenze.
pub fn save_pref_angle_mode(mode: AngleMode) {
    let mut prefs = load_preferences();
    prefs.angle_mode = mode;
    if let Err(err) = save_preferences(&prefs) {
        eprintln!("rpn-ui-gtk: salvataggio preferenza angolo fallito: {err}");
    }
}

/// Salva la base del programmatore nelle preferenze.
pub fn save_pref_programmer_base(base: Base) {
    let mut prefs = load_preferences();
    prefs.programmer_base = base;
    if let Err(err) = save_preferences(&prefs) {
        eprintln!("rpn-ui-gtk: salvataggio preferenza base fallito: {err}");
    }
}

/// Salva lo stile di visualizzazione nelle preferenze.
pub fn save_pref_display_style(style: DisplayStyle) {
    let mut prefs = load_preferences();
    prefs.display_style = style;
    if let Err(err) = save_preferences(&prefs) {
        eprintln!("rpn-ui-gtk: salvataggio preferenza stile display fallito: {err}");
    }
}

/// Rilegge lo stile di visualizzazione dalle preferenze.
#[cfg_attr(not(test), allow(dead_code))]
#[must_use]
pub fn load_pref_display_style() -> DisplayStyle {
    load_preferences().display_style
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
            "rpn_test_prefs_{}_{}",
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
            "rpn_test_env_override_{}_{}",
            std::process::id(),
            fastrand_or_fallback()
        ));
        let expected_file = temp_dir.join("prefs.ini");

        // Assicura che prima del test il file non esista
        assert!(!expected_file.exists());

        // Calcola il percorso reale utente per dimostrare che non viene toccato
        let real_config_path = if let Ok(home) = std::env::var("HOME") {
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

        // Sovrascrive RPN_CONFIG_DIR
        unsafe {
            std::env::set_var("RPN_CONFIG_DIR", &temp_dir);
        }

        assert_eq!(config_file_path(), expected_file);

        let test_prefs = Preferences {
            view_mode: ViewMode::Programmer,
            angle_mode: AngleMode::Rad,
            programmer_base: Base::Bin,
            appearance: None,
            display_style: DisplayStyle {
                format: DisplayFormat::Fix,
                decimals: 2,
            },
        };

        save_preferences(&test_prefs).expect("salvataggio con override env");
        assert!(
            expected_file.exists(),
            "il file isolato deve essere stato creato"
        );

        let loaded = load_preferences();
        assert_eq!(loaded, test_prefs);
        assert_eq!(load_pref_display_style(), test_prefs.display_style);

        // Ripristina la variabile d'ambiente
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
