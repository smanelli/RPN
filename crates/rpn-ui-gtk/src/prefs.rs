//! Gestione delle preferenze dell'applicazione su file INI per Linux/GTK.
//!
//! Re-esporta l'implementazione condivisa da `rpn_prefs`.
//! Rispetta la decisione architetturale: niente GSettings, formato INI semplice
//! e nessuna operazione va mai in panico.

pub use rpn_prefs::*;

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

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
        assert_eq!(prefs.appearance, AppearanceMode::System);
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

        // Modifica stile a Fix 2
        prefs.display_style = DisplayStyle {
            format: DisplayFormat::Fix,
            decimals: 2,
            max_denominator: 1000,
        };
        save_to_path(&file_path, &prefs).expect("secondo salvataggio riuscito");
        let reloaded2 = load_from_path(&file_path);
        assert_eq!(
            reloaded2.display_style,
            DisplayStyle {
                format: DisplayFormat::Fix,
                decimals: 2,
                max_denominator: 1000,
            }
        );

        // Modifica stile a Eng 0
        prefs.display_style = DisplayStyle {
            format: DisplayFormat::Eng,
            decimals: 0,
            max_denominator: 1000,
        };
        save_to_path(&file_path, &prefs).expect("terzo salvataggio riuscito");
        let reloaded3 = load_from_path(&file_path);
        assert_eq!(
            reloaded3.display_style,
            DisplayStyle {
                format: DisplayFormat::Eng,
                decimals: 0,
                max_denominator: 1000,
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
            appearance: AppearanceMode::System,
            display_style: DisplayStyle {
                format: DisplayFormat::Fix,
                decimals: 2,
                max_denominator: 1000,
            },
            registers: [Value::Real(0.0); 10],
            scale: 1.0,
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
