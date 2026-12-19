//! Gestione unificata delle preferenze dell'applicazione RPN su file INI.
//!
//! Le preferenze sono memorizzate in formato INI semplice:
//! - `$RPN_CONFIG_DIR/prefs.ini` se `RPN_CONFIG_DIR` è impostata;
//! - altrimenti `$XDG_CONFIG_HOME/rpn/prefs.ini` (Linux/Unix) o `%APPDATA%\RPN\prefs.ini` (Windows);
//! - altrimenti `$HOME/.config/rpn/prefs.ini` (o `%USERPROFILE%\.config\rpn\prefs.ini`).
//!
//! La cartella di base può essere **iniettata** a livello di thread o processo (regola di 8r2),
//! garantendo che i test unitari e di integrazione non tocchino mai la configurazione reale dell'utente.
//!
//! Nessuna operazione va mai in panico: chiavi mancanti, corrotte o valori sconosciuti ripiegano
//! silenziosamente sui valori predefiniti.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

pub use rpn_core::{
    AngleMode, Base, DisplayFormat, DisplayStyle, REGISTERS, Value, format_register_value,
    parse_register_value,
};
pub use rpn_layout::ViewMode;
pub use rpn_layout::scale::Scale;

pub const PREF_KEY_VIEW_MODE: &str = "view_mode";
pub const PREF_KEY_ANGLE_MODE: &str = "angle_mode";
pub const PREF_KEY_PROGRAMMER_BASE: &str = "programmer_base";
pub const PREF_KEY_APPEARANCE: &str = "appearance";
pub const PREF_KEY_DISPLAY_FORMAT: &str = "display_format";
pub const PREF_KEY_DISPLAY_DECIMALS: &str = "display_decimals";
pub const PREF_KEY_DISPLAY_MAX_DENOMINATOR: &str = "display_max_denominator";
pub const PREF_KEY_SCALE: &str = "scale";
pub const PREF_KEY_REGISTER_PREFIX: &str = "register_";
pub const PREF_KEY_REGISTERS: &str = "registers";

/// Modalità di aspetto dell'applicazione: Sistema, Chiaro, Scuro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppearanceMode {
    #[default]
    System,
    Light,
    Dark,
}

impl AppearanceMode {
    /// Nome canonico della modalità per la persistenza nel file INI.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    /// Etichetta leggibile per i menu dell'interfaccia utente.
    #[must_use]
    pub const fn menu_label(self) -> &'static str {
        match self {
            Self::System => "Sistema",
            Self::Light => "Chiaro",
            Self::Dark => "Scuro",
        }
    }

    /// Titolo per il ciclo dell'aspetto (coerente con macOS).
    #[must_use]
    pub const fn menu_title(self) -> &'static str {
        match self {
            Self::System => "Aspetto: Sistema",
            Self::Light => "Aspetto: Chiaro",
            Self::Dark => "Aspetto: Scuro",
        }
    }

    /// Commuta ciclicamente: Sistema → Chiaro → Scuro → Sistema.
    #[must_use]
    pub const fn cycle(self) -> Self {
        match self {
            Self::System => Self::Light,
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
        }
    }

    /// Parsing tollerante da stringa (case-insensitive, italiano e inglese).
    /// Qualsiasi valore sconosciuto o non valido ripiega su `System`.
    #[must_use]
    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "light" | "chiaro" => Self::Light,
            "dark" | "scuro" => Self::Dark,
            _ => Self::System,
        }
    }
}

/// Insieme delle preferenze persistite dell'applicazione.
#[derive(Debug, Clone, PartialEq)]
pub struct Preferences {
    pub view_mode: ViewMode,
    pub angle_mode: AngleMode,
    pub programmer_base: Base,
    pub appearance: AppearanceMode,
    pub display_style: DisplayStyle,
    pub registers: [Value; 10],
    pub scale: f64,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            view_mode: ViewMode::Standard,
            angle_mode: AngleMode::Deg,
            programmer_base: Base::Dec,
            appearance: AppearanceMode::System,
            display_style: DisplayStyle::default(),
            registers: [Value::Real(0.0); 10],
            scale: 1.0,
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
        DisplayFormat::Frac => "frac",
    }
}

#[must_use]
pub fn display_format_from_str_lossy(s: &str) -> DisplayFormat {
    match s.trim().to_ascii_lowercase().as_str() {
        "fix" => DisplayFormat::Fix,
        "sci" => DisplayFormat::Sci,
        "eng" => DisplayFormat::Eng,
        "frac" => DisplayFormat::Frac,
        _ => DisplayFormat::Norm,
    }
}

// Supporto per l'iniezione della directory di configurazione (regola di isolamento 8r2).
thread_local! {
    static INJECTED_CONFIG_DIR: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// Imposta la directory di configurazione iniettata per il thread corrente.
///
/// Passare `None` per ripristinare il comportamento predefinito.
pub fn set_injected_config_dir(dir: Option<PathBuf>) {
    INJECTED_CONFIG_DIR.with(|cell| {
        *cell.borrow_mut() = dir;
    });
}

/// Restituisce l'eventuale directory iniettata sul thread corrente.
#[must_use]
pub fn injected_config_dir() -> Option<PathBuf> {
    INJECTED_CONFIG_DIR.with(|cell| cell.borrow().clone())
}

/// Esegue una closure con una directory di configurazione iniettata temporaneamente,
/// ripristinando in modo sicuro lo stato precedente al termine della funzione (anche in caso di panico).
pub fn with_injected_config_dir<F, R>(dir: impl Into<PathBuf>, f: F) -> R
where
    F: FnOnce() -> R,
{
    struct Guard(Option<PathBuf>);
    impl Drop for Guard {
        fn drop(&mut self) {
            set_injected_config_dir(self.0.take());
        }
    }

    let prev = injected_config_dir();
    set_injected_config_dir(Some(dir.into()));
    let _guard = Guard(prev);
    f()
}

/// Determina la directory di configurazione in base alle variabili d'ambiente fornite e alla piattaforma.
///
/// Funzione pura per testare cross-platform la logica di risoluzione Linux e Windows.
#[must_use]
pub fn resolve_config_dir_with_lookup(
    is_windows: bool,
    env_lookup: impl Fn(&str) -> Option<String>,
) -> PathBuf {
    if let Some(dir) = env_lookup("RPN_CONFIG_DIR")
        && !dir.trim().is_empty()
    {
        return PathBuf::from(dir.trim());
    }

    if is_windows {
        if let Some(appdata) = env_lookup("APPDATA")
            && !appdata.trim().is_empty()
        {
            return PathBuf::from(appdata.trim()).join("RPN");
        }
        if let Some(userprofile) = env_lookup("USERPROFILE")
            && !userprofile.trim().is_empty()
        {
            return PathBuf::from(userprofile.trim())
                .join(".config")
                .join("rpn");
        }
    } else if let Some(xdg) = env_lookup("XDG_CONFIG_HOME")
        && !xdg.trim().is_empty()
    {
        return PathBuf::from(xdg.trim()).join("rpn");
    }

    if let Some(home) = env_lookup("HOME")
        && !home.trim().is_empty()
    {
        return PathBuf::from(home.trim()).join(".config").join("rpn");
    }

    PathBuf::from(".config").join("rpn")
}

/// Determina la directory di configurazione effettiva per l'applicazione.
///
/// Ordine di priorità:
/// 1. Directory iniettata per il thread corrente (per isolamento test 8r2);
/// 2. Variabile d'ambiente `RPN_CONFIG_DIR`;
/// 3. Percorso standard di sistema (`%APPDATA%\RPN` su Windows, `$XDG_CONFIG_HOME/rpn` su Unix/Linux);
/// 4. Fallback su `$HOME/.config/rpn` o `.config/rpn`.
#[must_use]
pub fn config_dir_path() -> PathBuf {
    if let Some(injected) = injected_config_dir() {
        return injected;
    }

    let is_windows = cfg!(windows);
    resolve_config_dir_with_lookup(is_windows, |key| std::env::var(key).ok())
}

/// Determina il percorso assoluto del file `prefs.ini`.
#[must_use]
pub fn config_file_path() -> PathBuf {
    config_dir_path().join("prefs.ini")
}

/// Esegue il parsing di una stringa in formato INI estraendo le preferenze note.
///
/// Qualsiasi linea non valida, commento o valore sconosciuto viene ignorato
/// ripiegando sui valori di default senza generare errori o panico.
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

        let Some((raw_k, raw_v)) = trimmed.split_once('=') else {
            continue;
        };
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
                prefs.appearance = AppearanceMode::from_str_lossy(val);
            }
            PREF_KEY_DISPLAY_FORMAT => {
                let tokens: Vec<&str> = val.split_whitespace().collect();
                if !tokens.is_empty() {
                    let fmt = display_format_from_str_lossy(tokens[0]);
                    prefs.display_style.format = fmt;
                    if tokens.len() >= 2 {
                        if fmt == DisplayFormat::Frac {
                            if let Ok(den) = tokens[1].parse::<u16>()
                                && [10, 100, 1000, 10000].contains(&den)
                            {
                                prefs.display_style.max_denominator = den;
                            }
                        } else if let Ok(d) = tokens[1].parse::<u8>()
                            && d <= 9
                        {
                            prefs.display_style.decimals = d;
                        }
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
            PREF_KEY_DISPLAY_MAX_DENOMINATOR => {
                if let Ok(d) = val.trim().parse::<u16>() {
                    if [10, 100, 1000, 10000].contains(&d) {
                        prefs.display_style.max_denominator = d;
                    } else {
                        prefs.display_style.max_denominator = 1000;
                    }
                } else {
                    prefs.display_style.max_denominator = 1000;
                }
            }
            PREF_KEY_SCALE => {
                if let Ok(val_f) = val.trim().parse::<f64>() {
                    prefs.scale = Scale::new(val_f).factor();
                } else {
                    prefs.scale = 1.0;
                }
            }
            PREF_KEY_REGISTERS => {
                // Supporto facoltativo per formato lista con prefisso per elemento:
                // registers = int:42 real:1.5 ...
                for (i, token) in val.split_whitespace().enumerate() {
                    if i < prefs.registers.len() {
                        prefs.registers[i] = parse_register_value(token);
                    }
                }
            }
            k if k.starts_with(PREF_KEY_REGISTER_PREFIX) => {
                if let Ok(idx) = k[PREF_KEY_REGISTER_PREFIX.len()..].parse::<usize>()
                    && idx < prefs.registers.len()
                {
                    prefs.registers[idx] = parse_register_value(val);
                }
            }
            _ => {}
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
    out.push_str(&format!(
        "{PREF_KEY_APPEARANCE} = {}\n",
        prefs.appearance.as_str()
    ));
    out.push_str(&format!(
        "{PREF_KEY_DISPLAY_FORMAT} = {}\n",
        display_format_as_str(prefs.display_style.format)
    ));
    out.push_str(&format!(
        "{PREF_KEY_DISPLAY_DECIMALS} = {}\n",
        prefs.display_style.decimals
    ));
    out.push_str(&format!(
        "{PREF_KEY_DISPLAY_MAX_DENOMINATOR} = {}\n",
        prefs.display_style.max_denominator
    ));
    out.push_str(&format!("{PREF_KEY_SCALE} = {}\n", prefs.scale));
    for (i, val) in prefs.registers.iter().enumerate() {
        out.push_str(&format!(
            "{PREF_KEY_REGISTER_PREFIX}{i} = {}\n",
            format_register_value(val)
        ));
    }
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

/// Carica le preferenze dall'ubicazione canonica (o dalla cartella iniettata/RPN_CONFIG_DIR).
#[must_use]
pub fn load_preferences() -> Preferences {
    let path = config_file_path();
    load_from_path(&path)
}

/// Salva le preferenze nell'ubicazione canonica (o nella cartella iniettata/RPN_CONFIG_DIR).
pub fn save_preferences(prefs: &Preferences) -> Result<(), std::io::Error> {
    let path = config_file_path();
    save_to_path(&path, prefs)
}

/// Salva la modalità della vista nelle preferenze.
pub fn save_pref_view_mode(mode: ViewMode) {
    let mut prefs = load_preferences();
    prefs.view_mode = mode;
    let _ = save_preferences(&prefs);
}

/// Salva l'unità angolare nelle preferenze.
pub fn save_pref_angle_mode(mode: AngleMode) {
    let mut prefs = load_preferences();
    prefs.angle_mode = mode;
    let _ = save_preferences(&prefs);
}

/// Salva la base del programmatore nelle preferenze.
pub fn save_pref_programmer_base(base: Base) {
    let mut prefs = load_preferences();
    prefs.programmer_base = base;
    let _ = save_preferences(&prefs);
}

/// Salva la modalità dell'aspetto nelle preferenze.
pub fn save_pref_appearance(mode: AppearanceMode) {
    let mut prefs = load_preferences();
    prefs.appearance = mode;
    let _ = save_preferences(&prefs);
}

/// Rilegge la modalità dell'aspetto dalle preferenze.
#[must_use]
pub fn load_pref_appearance() -> AppearanceMode {
    load_preferences().appearance
}

/// Salva lo stile di visualizzazione nelle preferenze.
pub fn save_pref_display_style(style: DisplayStyle) {
    let mut prefs = load_preferences();
    prefs.display_style = style;
    let _ = save_preferences(&prefs);
}

/// Rilegge lo stile di visualizzazione dalle preferenze.
#[must_use]
pub fn load_pref_display_style() -> DisplayStyle {
    load_preferences().display_style
}

/// Salva i dieci registri nelle preferenze.
pub fn save_pref_registers(registers: [Value; 10]) {
    let mut prefs = load_preferences();
    prefs.registers = registers;
    let _ = save_preferences(&prefs);
}

/// Rilegge i dieci registri dalle preferenze.
#[must_use]
pub fn load_pref_registers() -> [Value; 10] {
    load_preferences().registers
}

/// Salva il fattore di scala nelle preferenze (clampato tra 0.6 e 2.5).
pub fn save_pref_scale(scale: f64) {
    let mut prefs = load_preferences();
    prefs.scale = Scale::new(scale).factor();
    let _ = save_preferences(&prefs);
}

/// Rilegge il fattore di scala dalle preferenze (già clampato tra 0.6 e 2.5).
#[must_use]
pub fn load_pref_scale() -> f64 {
    Scale::new(load_preferences().scale).factor()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::SystemTime;

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(1);

    fn unique_test_dir(prefix: &str) -> PathBuf {
        let n = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("{prefix}_{}_{now}_{n}", std::process::id()))
    }

    #[test]
    fn test_missing_file_returns_defaults_without_panic() {
        let nonexistent = Path::new("/path/that/does/not/exist/for/rpn/prefs.ini");
        let prefs = load_from_path(nonexistent);
        assert_eq!(prefs, Preferences::default());
        assert_eq!(prefs.view_mode, ViewMode::Standard);
        assert_eq!(prefs.angle_mode, AngleMode::Deg);
        assert_eq!(prefs.programmer_base, Base::Dec);
        assert_eq!(prefs.appearance, AppearanceMode::System);
        assert_eq!(prefs.display_style, DisplayStyle::default());
        assert_eq!(prefs.scale, 1.0);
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
            appearance = vaporwave
            display_format = unknown_alien_format
            display_decimals = 999
            scale = not_a_valid_number_alien
            # comment
            ; another comment
        ";
        let prefs = parse_ini(corrupt_ini);
        assert_eq!(prefs.view_mode, ViewMode::Standard);
        assert_eq!(prefs.angle_mode, AngleMode::Deg);
        assert_eq!(prefs.programmer_base, Base::Dec);
        assert_eq!(prefs.appearance, AppearanceMode::System);
        assert_eq!(prefs.scale, 1.0);
        assert_eq!(
            prefs.display_style,
            DisplayStyle {
                format: DisplayFormat::Norm,
                decimals: 4,
                max_denominator: 1000,
            }
        );
    }

    #[test]
    fn test_round_trip_preferences_in_isolated_dir() {
        let temp_dir = unique_test_dir("rpn_prefs_roundtrip");
        let file_path = temp_dir.join("prefs.ini");

        let mut prefs = Preferences {
            view_mode: ViewMode::Scientific,
            angle_mode: AngleMode::Grad,
            programmer_base: Base::Hex,
            appearance: AppearanceMode::Dark,
            display_style: DisplayStyle {
                format: DisplayFormat::Sci,
                decimals: 5,
                max_denominator: 1000,
            },
            registers: [Value::Real(0.0); 10],
            scale: 1.5,
        };

        save_to_path(&file_path, &prefs).expect("salvataggio riuscito");
        let reloaded = load_from_path(&file_path);
        assert_eq!(reloaded, prefs);

        // Modifica stile a Fix 2 e aspetto a Light
        prefs.appearance = AppearanceMode::Light;
        prefs.display_style = DisplayStyle {
            format: DisplayFormat::Fix,
            decimals: 2,
            max_denominator: 1000,
        };
        save_to_path(&file_path, &prefs).expect("secondo salvataggio riuscito");
        let reloaded2 = load_from_path(&file_path);
        assert_eq!(reloaded2, prefs);
        assert_eq!(reloaded2.appearance, AppearanceMode::Light);
        assert_eq!(
            reloaded2.display_style,
            DisplayStyle {
                format: DisplayFormat::Fix,
                decimals: 2,
                max_denominator: 1000,
            }
        );

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_appearance_three_states_and_fallback() {
        assert_eq!(
            AppearanceMode::from_str_lossy("system"),
            AppearanceMode::System
        );
        assert_eq!(
            AppearanceMode::from_str_lossy("SISTEMA"),
            AppearanceMode::System
        );
        assert_eq!(
            AppearanceMode::from_str_lossy("light"),
            AppearanceMode::Light
        );
        assert_eq!(
            AppearanceMode::from_str_lossy("Chiaro"),
            AppearanceMode::Light
        );
        assert_eq!(AppearanceMode::from_str_lossy("dark"), AppearanceMode::Dark);
        assert_eq!(
            AppearanceMode::from_str_lossy("SCURO"),
            AppearanceMode::Dark
        );
        // Valori ignoti ripiegano su Sistema
        assert_eq!(
            AppearanceMode::from_str_lossy("unknown_mode"),
            AppearanceMode::System
        );
        assert_eq!(AppearanceMode::from_str_lossy(""), AppearanceMode::System);

        // Ciclo
        assert_eq!(AppearanceMode::System.cycle(), AppearanceMode::Light);
        assert_eq!(AppearanceMode::Light.cycle(), AppearanceMode::Dark);
        assert_eq!(AppearanceMode::Dark.cycle(), AppearanceMode::System);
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
                max_denominator: 1000,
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
                max_denominator: 1000,
            }
        );
    }

    #[test]
    fn test_max_denominator_roundtrip_and_unknown_fallback() {
        let isolated_dir = unique_test_dir("rpn_pref_max_denominator");
        let isolated_file = isolated_dir.join("prefs.ini");

        with_injected_config_dir(&isolated_dir, || {
            // 1. Scrittura e lettura di un valore valido (es. 100)
            let mut prefs = load_preferences();
            assert_eq!(prefs.display_style.max_denominator, 1000);
            prefs.display_style.format = DisplayFormat::Frac;
            prefs.display_style.max_denominator = 100;
            save_preferences(&prefs).expect("salvataggio denominatore");
            assert!(isolated_file.exists());

            let reloaded = load_preferences();
            assert_eq!(reloaded.display_style.format, DisplayFormat::Frac);
            assert_eq!(reloaded.display_style.max_denominator, 100);

            // 2. Valore ignoto / non valido nella stringa INI ripiega su 1000 senza toccare la config reale
            let ini_corrupt = "
                [preferences]
                display_format = frac
                display_max_denominator = 42
            ";
            let parsed_corrupt = parse_ini(ini_corrupt);
            assert_eq!(parsed_corrupt.display_style.format, DisplayFormat::Frac);
            assert_eq!(parsed_corrupt.display_style.max_denominator, 1000);

            let ini_unknown_str = "
                [preferences]
                display_format = frac 99999
                display_max_denominator = unknown
            ";
            let parsed_unknown = parse_ini(ini_unknown_str);
            assert_eq!(parsed_unknown.display_style.format, DisplayFormat::Frac);
            assert_eq!(parsed_unknown.display_style.max_denominator, 1000);
        });

        let _ = std::fs::remove_dir_all(&isolated_dir);
    }

    #[test]
    fn test_injected_config_dir_thread_isolation_and_protects_real_config() {
        let real_config_path = if cfg!(windows) {
            std::env::var("APPDATA")
                .map(|p| PathBuf::from(p).join("RPN").join("prefs.ini"))
                .unwrap_or_else(|_| PathBuf::from(".config/rpn/prefs.ini"))
        } else {
            std::env::var("HOME")
                .map(|p| {
                    PathBuf::from(p)
                        .join(".config")
                        .join("rpn")
                        .join("prefs.ini")
                })
                .unwrap_or_else(|_| PathBuf::from(".config/rpn/prefs.ini"))
        };

        let real_mtime_before = std::fs::metadata(&real_config_path)
            .and_then(|m| m.modified())
            .ok();

        let isolated_dir = unique_test_dir("rpn_injected_isolation");
        let isolated_file = isolated_dir.join("prefs.ini");

        with_injected_config_dir(&isolated_dir, || {
            assert_eq!(config_dir_path(), isolated_dir);
            assert_eq!(config_file_path(), isolated_file);

            let test_prefs = Preferences {
                view_mode: ViewMode::Programmer,
                angle_mode: AngleMode::Rad,
                programmer_base: Base::Bin,
                appearance: AppearanceMode::Dark,
                display_style: DisplayStyle {
                    format: DisplayFormat::Eng,
                    decimals: 3,
                    max_denominator: 1000,
                },
                registers: [Value::Real(0.0); 10],
                scale: 1.25,
            };

            save_preferences(&test_prefs).expect("salvataggio in directory iniettata");
            assert!(isolated_file.exists());

            let loaded = load_preferences();
            assert_eq!(loaded, test_prefs);
            assert_eq!(load_pref_appearance(), AppearanceMode::Dark);
            assert_eq!(load_pref_display_style(), test_prefs.display_style);
        });

        // Al di fuori dello scope with_injected_config_dir, l'iniezione deve essere rimossa
        assert_ne!(config_dir_path(), isolated_dir);

        // La configurazione reale dell'utente non deve essere stata toccata
        let real_mtime_after = std::fs::metadata(&real_config_path)
            .and_then(|m| m.modified())
            .ok();
        assert_eq!(
            real_mtime_before, real_mtime_after,
            "La vera configurazione dell'utente non deve essere mai toccata!"
        );

        let _ = std::fs::remove_dir_all(&isolated_dir);
    }

    #[test]
    fn test_platform_path_resolution() {
        // Test risoluzione Linux/Unix
        let dir_linux = resolve_config_dir_with_lookup(false, |k| match k {
            "XDG_CONFIG_HOME" => Some("/custom/xdg".to_string()),
            "HOME" => Some("/home/user".to_string()),
            _ => None,
        });
        assert_eq!(dir_linux, PathBuf::from("/custom/xdg/rpn"));

        // Fallback HOME su Linux
        let dir_linux_home = resolve_config_dir_with_lookup(false, |k| match k {
            "HOME" => Some("/home/user".to_string()),
            _ => None,
        });
        assert_eq!(dir_linux_home, PathBuf::from("/home/user/.config/rpn"));

        // Test risoluzione Windows APPDATA
        let dir_win = resolve_config_dir_with_lookup(true, |k| match k {
            "APPDATA" => Some(r"C:\Users\User\AppData\Roaming".to_string()),
            _ => None,
        });
        assert_eq!(
            dir_win,
            PathBuf::from(r"C:\Users\User\AppData\Roaming").join("RPN")
        );

        // Test override prioritario RPN_CONFIG_DIR su entrambe le piattaforme
        let dir_override = resolve_config_dir_with_lookup(true, |k| match k {
            "RPN_CONFIG_DIR" => Some("/explicit/override".to_string()),
            "APPDATA" => Some(r"C:\Users\User\AppData\Roaming".to_string()),
            _ => None,
        });
        assert_eq!(dir_override, PathBuf::from("/explicit/override"));
    }

    #[test]
    fn test_fase_9m1_registers_roundtrip_mixed_battery() {
        let mut prefs = Preferences::default();
        prefs.registers[0] = Value::Int(42);
        prefs.registers[1] = Value::Real(1.5);
        prefs.registers[2] = Value::Int(-7);
        prefs.registers[3] = Value::Real(-0.5);
        prefs.registers[4] = Value::Int(i64::MAX);
        prefs.registers[5] = Value::Real(0.0);
        // registers[6] non toccato: resta Real(0.0) di riposo
        prefs.registers[7] = Value::Int(0);
        prefs.registers[8] = Value::Real(1234567.89);
        prefs.registers[9] = Value::Int(-9223372036854775808);

        let ini_text = format_ini(&prefs);
        let parsed = parse_ini(&ini_text);

        // Ogni valore torna identico e con la stessa variante
        assert_eq!(parsed.registers, prefs.registers);
        assert_eq!(parsed.registers[0], Value::Int(42));
        assert_eq!(parsed.registers[1], Value::Real(1.5));
        assert_eq!(parsed.registers[2], Value::Int(-7));
        assert_eq!(parsed.registers[3], Value::Real(-0.5));
        assert_eq!(parsed.registers[4], Value::Int(i64::MAX));
        assert_eq!(parsed.registers[5], Value::Real(0.0));
        assert_eq!(parsed.registers[6], Value::Real(0.0));
        assert_eq!(parsed.registers[7], Value::Int(0));
        assert_eq!(parsed.registers[8], Value::Real(1234567.89));
        assert_eq!(parsed.registers[9], Value::Int(i64::MIN));
    }

    #[test]
    fn test_fase_9m1_registers_missing_keys_defaults_to_ten_zeros() {
        let ini_without_registers = "
            [preferences]
            view_mode = standard
            angle_mode = deg
            programmer_base = dec
            appearance = system
            display_format = norm
            display_decimals = 4
            display_max_denominator = 1000
        ";
        let parsed = parse_ini(ini_without_registers);
        assert_eq!(parsed.registers, [Value::Real(0.0); 10]);
    }

    #[test]
    fn test_fase_9m1_registers_corrupt_value_fallback_to_zero_and_others_survive() {
        let ini_with_corruption = "
            [preferences]
            register_0 = int:42
            register_1 = corrupt_alien_value
            register_2 = int:not_a_number
            register_3 = real:1.5
            register_4 = real:broken_float
            register_5 =
            register_6 = int:
            register_7 = real:
            register_8 = real:100.25
            register_9 = int:-99
        ";
        let parsed = parse_ini(ini_with_corruption);

        assert_eq!(parsed.registers[0], Value::Int(42));
        assert_eq!(parsed.registers[1], Value::Real(0.0));
        assert_eq!(parsed.registers[2], Value::Real(0.0));
        assert_eq!(parsed.registers[3], Value::Real(1.5));
        assert_eq!(parsed.registers[4], Value::Real(0.0));
        assert_eq!(parsed.registers[5], Value::Real(0.0));
        assert_eq!(parsed.registers[6], Value::Real(0.0));
        assert_eq!(parsed.registers[7], Value::Real(0.0));
        assert_eq!(parsed.registers[8], Value::Real(100.25));
        assert_eq!(parsed.registers[9], Value::Int(-99));
    }

    #[test]
    fn test_fase_9m1_legacy_ini_without_registers_still_readable() {
        let legacy_ini = "
            [preferences]
            view_mode = scientific
            angle_mode = rad
            programmer_base = hex
            appearance = dark
            display_format = fix 2
            display_decimals = 2
            display_max_denominator = 1000
        ";
        let parsed = parse_ini(legacy_ini);
        assert_eq!(parsed.view_mode, ViewMode::Scientific);
        assert_eq!(parsed.angle_mode, AngleMode::Rad);
        assert_eq!(parsed.programmer_base, Base::Hex);
        assert_eq!(parsed.appearance, AppearanceMode::Dark);
        assert_eq!(parsed.display_style.format, DisplayFormat::Fix);
        assert_eq!(parsed.display_style.decimals, 2);
        assert_eq!(parsed.display_style.max_denominator, 1000);
        assert_eq!(parsed.registers, [Value::Real(0.0); 10]);
    }

    #[test]
    fn test_fase_9m1_registers_list_format_support() {
        let ini_list = "
            [preferences]
            registers = int:10 real:20.5 int:-30 real:40.0
        ";
        let parsed = parse_ini(ini_list);
        assert_eq!(parsed.registers[0], Value::Int(10));
        assert_eq!(parsed.registers[1], Value::Real(20.5));
        assert_eq!(parsed.registers[2], Value::Int(-30));
        assert_eq!(parsed.registers[3], Value::Real(40.0));
        assert_eq!(parsed.registers[4], Value::Real(0.0));
        assert_eq!(parsed.registers[9], Value::Real(0.0));
    }

    #[test]
    fn test_fase_10e_scale_roundtrip() {
        let isolated_dir = unique_test_dir("rpn_pref_scale_roundtrip");
        let isolated_file = isolated_dir.join("prefs.ini");

        with_injected_config_dir(&isolated_dir, || {
            for test_val in [0.6, 0.75, 1.0, 1.25, 1.5, 2.0, 2.5] {
                save_pref_scale(test_val);
                assert!(isolated_file.exists());
                let loaded_scale = load_pref_scale();
                assert!(
                    (loaded_scale - test_val).abs() < 1e-6,
                    "Scala {test_val} deve essere riletta fedelmente, letto: {loaded_scale}"
                );
                let prefs = load_preferences();
                assert!(
                    (prefs.scale - test_val).abs() < 1e-6,
                    "prefs.scale deve coincidere con {test_val}, letto: {}",
                    prefs.scale
                );
            }
        });
    }

    #[test]
    fn test_fase_10e_scale_missing_defaults_to_one() {
        let ini_without_scale = "
            [preferences]
            view_mode = standard
            angle_mode = deg
        ";
        let parsed = parse_ini(ini_without_scale);
        assert_eq!(parsed.scale, 1.0);
    }

    #[test]
    fn test_fase_10e_scale_corrupt_value_fallback_to_one_and_others_survive() {
        let ini_corrupt_scale = "
            [preferences]
            view_mode = scientific
            angle_mode = rad
            scale = corrupt_string_not_a_float
            appearance = dark
            register_0 = int:42
        ";
        let parsed = parse_ini(ini_corrupt_scale);
        assert_eq!(
            parsed.scale, 1.0,
            "Scala corrotta deve ripiegare silenziosamente su 1.0"
        );
        assert_eq!(parsed.view_mode, ViewMode::Scientific);
        assert_eq!(parsed.angle_mode, AngleMode::Rad);
        assert_eq!(parsed.appearance, AppearanceMode::Dark);
        assert_eq!(parsed.registers[0], Value::Int(42));

        let ini_nan_scale = "
            [preferences]
            scale = NaN
            view_mode = programmer
        ";
        let parsed_nan = parse_ini(ini_nan_scale);
        assert_eq!(
            parsed_nan.scale, 1.0,
            "Scala NaN deve ripiegare su 1.0 tramite Scale::new"
        );
        assert_eq!(parsed_nan.view_mode, ViewMode::Programmer);

        let ini_inf_scale = "
            [preferences]
            scale = inf
        ";
        let parsed_inf = parse_ini(ini_inf_scale);
        assert_eq!(
            parsed_inf.scale, 1.0,
            "Scala inf deve ripiegare su 1.0 tramite Scale::new"
        );
    }

    #[test]
    fn test_fase_10e_scale_out_of_bounds_clamped() {
        // Valori sotto Scale::MIN (0.6) vengono clampati a 0.6
        let ini_sub_min = "
            [preferences]
            scale = 0.1
        ";
        let parsed_sub = parse_ini(ini_sub_min);
        assert!(
            (parsed_sub.scale - Scale::MIN).abs() < 1e-6,
            "Valore 0.1 deve essere clampato a Scale::MIN (0.6), ottenuto: {}",
            parsed_sub.scale
        );

        // Valori negativi vengono clampati a Scale::MIN (0.6)
        let ini_negative = "
            [preferences]
            scale = -5.0
        ";
        let parsed_neg = parse_ini(ini_negative);
        assert!(
            (parsed_neg.scale - Scale::MIN).abs() < 1e-6,
            "Valore negativo deve essere clampato a Scale::MIN (0.6), ottenuto: {}",
            parsed_neg.scale
        );

        // Valori sopra Scale::MAX (2.5) vengono clampati a 2.5
        let ini_super_max = "
            [preferences]
            scale = 4.2
        ";
        let parsed_super = parse_ini(ini_super_max);
        assert!(
            (parsed_super.scale - Scale::MAX).abs() < 1e-6,
            "Valore 4.2 deve essere clampato a Scale::MAX (2.5), ottenuto: {}",
            parsed_super.scale
        );
    }
}
