//! Sonda UI nativa per macOS della calcolatrice RPN (`objc2-app-kit`).
//!
//! Mostra una singola finestra con widget AppKit di sistema (display multi-riga,
//! riga di capsule per lo stack e tastierino con supporto scientifico e registri)
//! collegati direttamente al motore `rpn_core::Engine`.
//!
//! Vedi `DESIGN.md`, §9 e decisioni D3, D9, D10, D12, D15, D16, D17.

#[cfg(not(target_os = "macos"))]
use rpn_core as _;

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("rpn-app: solo macOS");
    std::process::exit(2);
}

#[cfg(target_os = "macos")]
fn main() {
    macos::main();
}

#[cfg(target_os = "macos")]
mod macos {
    use std::cell::RefCell;

    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, ProtocolObject};
    use objc2::{AnyThread, DefinedClass, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{
        NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
        NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate,
        NSAttributedStringNSStringDrawing, NSAutoresizingMaskOptions, NSBackingStoreType,
        NSBezelStyle, NSBox, NSBoxType, NSButton, NSButtonType, NSColor, NSControlStateValueOff,
        NSControlStateValueOn, NSEvent, NSEventModifierFlags, NSFont, NSFontAttributeName,
        NSFontWeightRegular, NSForegroundColorAttributeName, NSLineBreakMode, NSMenu, NSMenuItem,
        NSMutableParagraphStyle, NSParagraphStyleAttributeName, NSPasteboard,
        NSPasteboardTypeString, NSResponder, NSTextAlignment, NSTextField, NSView, NSWindow,
        NSWindowStyleMask,
    };
    use objc2_foundation::{
        MainThreadMarker, NSAttributedString, NSMutableAttributedString, NSObject,
        NSObjectProtocol, NSPoint, NSRange, NSRect, NSSize, NSString, NSUserDefaults, ns_string,
    };
    pub use rpn_core::{
        AngleMode, Base, Command, DisplayFormat, DisplayStyle, Engine, NumberMode, Op, Value,
    };

    pub const WINDOW_WIDTH_STANDARD: f64 = 444.0;
    pub const WINDOW_WIDTH_SCIENTIFIC: f64 = 528.0;
    pub const WINDOW_WIDTH_PROGRAMMER: f64 = 528.0;
    pub const WINDOW_HEIGHT_STANDARD: f64 = 660.0;
    pub const WINDOW_HEIGHT_SCIENTIFIC: f64 = 744.0;
    pub const WINDOW_HEIGHT_PROGRAMMER: f64 = 840.0;
    #[cfg_attr(not(test), allow(dead_code))]
    pub const WINDOW_HEIGHT: f64 = 660.0;

    pub const KEYPAD_COLS_STANDARD: [f64; 5] = [16.0, 100.0, 184.0, 268.0, 352.0];
    pub const KEYPAD_COLS_SCIENTIFIC: [f64; 6] = [16.0, 100.0, 184.0, 268.0, 352.0, 436.0];

    pub const CAPSULE_WIDTH: f64 = 40.0;
    pub const CAPSULE_HEIGHT: f64 = 28.0;
    pub const CAPSULE_FONT_SIZE: f64 = 12.0;

    pub const TOGGLE_BUTTON_X: f64 = 72.0;
    pub const TOGGLE_BUTTON_HEIGHT: f64 = 24.0;
    pub const TOGGLE_BUTTON_FONT_SIZE: f64 = 11.0;
    pub const TOGGLE_BUTTON_MARGIN: f64 = 20.0;

    /// Misura la larghezza renderizzata di una stringa con NSFont di dimensione specificata.
    #[must_use]
    pub fn measure_text_width(text: &str, font_size: f64) -> f64 {
        let text_ns = NSString::from_str(text);
        let len = text_ns.length();
        let attr =
            NSMutableAttributedString::initWithString(NSMutableAttributedString::alloc(), &text_ns);
        let font = NSFont::systemFontOfSize(font_size);
        unsafe {
            attr.addAttribute_value_range(NSFontAttributeName, &font, NSRange::new(0, len));
        }
        attr.size().width
    }

    /// Larghezza misurata del testo più lungo del commutatore («Prog») con font 11 pt.
    #[must_use]
    pub fn measured_prog_width() -> f64 {
        measure_text_width("Prog", TOGGLE_BUTTON_FONT_SIZE)
    }

    /// Larghezza misurata del testo «Grad» con font 11 pt.
    #[cfg(test)]
    #[must_use]
    pub fn measured_grad_width() -> f64 {
        measure_text_width("Grad", TOGGLE_BUTTON_FONT_SIZE)
    }

    /// Larghezza del pulsante commutatore vista calcolata dinamicamente sulla larghezza di «Prog» più margine.
    #[must_use]
    pub fn toggle_button_width() -> f64 {
        (measured_prog_width() + TOGGLE_BUTTON_MARGIN).ceil()
    }

    pub const BASE_SECOND_BUTTON_X: f64 = 268.0;
    pub const BASE_SECOND_BUTTON_Y: f64 = 484.0;
    pub const BASE_SECOND_BUTTON_WIDTH: f64 = 76.0;
    pub const BASE_SECOND_BUTTON_HEIGHT: f64 = 24.0;

    pub const DISPLAY_WIDTH_STANDARD: f64 = 248.0;
    pub const DISPLAY_WIDTH_SCIENTIFIC: f64 = 496.0;

    pub const DIGIT_1_BUTTON_INDEX: usize = 4;
    pub const DIGIT_2_BUTTON_INDEX: usize = 5;
    pub const BACKSPACE_BUTTON_INDEX: usize = 16;
    pub const EE_BUTTON_INDEX: usize = 20;
    pub const MOD_BUTTON_INDEX: usize = 21;
    pub const NPR_BUTTON_INDEX: usize = 22;
    pub const NCR_BUTTON_INDEX: usize = 23;
    pub const DPCT_BUTTON_INDEX: usize = 24;

    pub const SECOND_BUTTON_WIDTH: f64 = 76.0;
    pub const SECOND_BUTTON_HEIGHT: f64 = 28.0;
    pub const SECOND_BUTTON_Y: f64 = 524.0;

    /// Colore scuro `#1e1e1e` per il testo a contrasto e lo stato attivo del tasto 2º sotto apparenza scura.
    pub const DARK_SECOND_RED: f64 = 0.1176;
    pub const DARK_SECOND_GREEN: f64 = 0.1176;
    pub const DARK_SECOND_BLUE: f64 = 0.1176;

    /// Colore per lo stato attivo del tasto 2º sotto apparenza chiara.
    /// Variante chiara della stessa tinta scura/neutra a contrasto: `#424242` (RGB ~0.2588)
    /// che mantiene leggibile il testo giallo `systemYellowColor` evitando l'effetto "scuro su chiaro" eccessivo.
    pub const LIGHT_SECOND_ACTIVE_RED: f64 = 0.2588;
    pub const LIGHT_SECOND_ACTIVE_GREEN: f64 = 0.2588;
    pub const LIGHT_SECOND_ACTIVE_BLUE: f64 = 0.2588;

    /// Verifica se l'apparenza specificata è scura (DarkAqua o variante VibrantDark).
    #[must_use]
    pub fn is_dark_appearance(appearance: &NSAppearance) -> bool {
        appearance.name().to_string().contains("Dark")
    }

    /// Colore giallo di sistema Apple (`NSColor::systemYellowColor`) per il tasto `2º`.
    #[must_use]
    pub fn second_button_color() -> Retained<NSColor> {
        NSColor::systemYellowColor()
    }

    /// Colore scuro di sistema personalizzato `#1e1e1e` per il tasto `2º` (variante scura).
    #[must_use]
    pub fn second_button_dark_color() -> Retained<NSColor> {
        NSColor::colorWithSRGBRed_green_blue_alpha(
            DARK_SECOND_RED,
            DARK_SECOND_GREEN,
            DARK_SECOND_BLUE,
            1.0,
        )
    }

    /// Colore per lo stato attivo del tasto `2º` sotto apparenza chiara (variante chiara `#424242`).
    #[must_use]
    pub fn second_button_light_active_color() -> Retained<NSColor> {
        NSColor::colorWithSRGBRed_green_blue_alpha(
            LIGHT_SECOND_ACTIVE_RED,
            LIGHT_SECOND_ACTIVE_GREEN,
            LIGHT_SECOND_ACTIVE_BLUE,
            1.0,
        )
    }

    /// Risolve il colore del bezel per il tasto `2º` attivo data un'apparenza:
    /// - se l'apparenza è scura, restituisce la variante scura `#1e1e1e`;
    /// - se l'apparenza è chiara, restituisce la variante chiara `#424242`.
    #[must_use]
    pub fn second_button_active_color_for_appearance(
        appearance: &NSAppearance,
    ) -> Retained<NSColor> {
        if is_dark_appearance(appearance) {
            second_button_dark_color()
        } else {
            second_button_light_active_color()
        }
    }

    /// Colore ocra scuro `#856900` per il testo della funzione secondaria sotto apparenza chiara.
    /// Valore sRGB (0.5216, 0.4118, 0.0) che mantiene la tonalità del giallo Apple (47.4°)
    /// e supera la soglia di contrasto WCAG AA (>= 4.5:1) sullo sfondo del tasto `#F2F2F2`.
    pub const LIGHT_SECOND_LABEL_RED: f64 = 0.5216;
    pub const LIGHT_SECOND_LABEL_GREEN: f64 = 0.4118;
    pub const LIGHT_SECOND_LABEL_BLUE: f64 = 0.0;

    /// Opacità a riposo per l'etichetta secondaria in apparenza scura (~70%).
    pub const DARK_SECOND_REST_ALPHA: f64 = 0.70;

    /// Opacità a riposo per l'etichetta secondaria in apparenza chiara (1.0 per contrasto >= 4.5:1).
    pub const LIGHT_SECOND_REST_ALPHA: f64 = 1.0;

    /// Colore per il testo della funzione secondaria sotto apparenza chiara (`#856900`).
    #[must_use]
    pub fn second_label_light_color() -> Retained<NSColor> {
        NSColor::colorWithSRGBRed_green_blue_alpha(
            LIGHT_SECOND_LABEL_RED,
            LIGHT_SECOND_LABEL_GREEN,
            LIGHT_SECOND_LABEL_BLUE,
            1.0,
        )
    }

    /// Colore per il testo della funzione secondaria sotto apparenza scura (`systemYellowColor`).
    #[must_use]
    pub fn second_label_dark_color() -> Retained<NSColor> {
        NSColor::systemYellowColor()
    }

    /// Risolve il colore di base per il testo della funzione secondaria data un'apparenza:
    /// - se l'apparenza è scura, restituisce `systemYellowColor`;
    /// - se l'apparenza è chiara, restituisce la variante ocra scura `#856900`.
    #[cfg_attr(not(test), allow(dead_code))]
    #[must_use]
    pub fn second_label_color_for_appearance(appearance: &NSAppearance) -> Retained<NSColor> {
        if is_dark_appearance(appearance) {
            second_label_dark_color()
        } else {
            second_label_light_color()
        }
    }

    /// Colore di sfondo sRGB del tasto in apparenza chiara (`#F2F2F2`).
    #[cfg_attr(not(test), allow(dead_code))]
    pub const LIGHT_BUTTON_BG_RED: f64 = 242.0 / 255.0;
    #[cfg_attr(not(test), allow(dead_code))]
    pub const LIGHT_BUTTON_BG_GREEN: f64 = 242.0 / 255.0;
    #[cfg_attr(not(test), allow(dead_code))]
    pub const LIGHT_BUTTON_BG_BLUE: f64 = 242.0 / 255.0;

    /// Colore di sfondo sRGB del tasto in apparenza scura (`#3A3A3C`).
    #[cfg_attr(not(test), allow(dead_code))]
    pub const DARK_BUTTON_BG_RED: f64 = 58.0 / 255.0;
    #[cfg_attr(not(test), allow(dead_code))]
    pub const DARK_BUTTON_BG_GREEN: f64 = 58.0 / 255.0;
    #[cfg_attr(not(test), allow(dead_code))]
    pub const DARK_BUTTON_BG_BLUE: f64 = 60.0 / 255.0;

    /// Converte una componente sRGB normalizzata [0.0, 1.0] in luminanza lineare (formula WCAG 2.1).
    #[cfg_attr(not(test), allow(dead_code))]
    #[must_use]
    pub fn srgb_to_linear(c: f64) -> f64 {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    /// Calcola la luminanza relativa di un colore sRGB (formula WCAG 2.1).
    #[cfg_attr(not(test), allow(dead_code))]
    #[must_use]
    pub fn relative_luminance(r: f64, g: f64, b: f64) -> f64 {
        0.2126 * srgb_to_linear(r) + 0.7152 * srgb_to_linear(g) + 0.0722 * srgb_to_linear(b)
    }

    /// Calcola il rapporto di contrasto WCAG 2.1 tra due luminanze relative: (L1 + 0.05) / (L2 + 0.05).
    #[cfg_attr(not(test), allow(dead_code))]
    #[must_use]
    pub fn wcag_contrast_ratio(l1: f64, l2: f64) -> f64 {
        let lighter = l1.max(l2);
        let darker = l1.min(l2);
        (lighter + 0.05) / (darker + 0.05)
    }

    /// Calcola il colore risultante dalla composizione alfa di un colore di primo piano
    /// con un colore di sfondo opaco: `c_comp = alpha * c_fg + (1 - alpha) * c_bg`.
    #[cfg_attr(not(test), allow(dead_code))]
    #[must_use]
    pub fn composite_over(
        fg_r: f64,
        fg_g: f64,
        fg_b: f64,
        alpha: f64,
        bg_r: f64,
        bg_g: f64,
        bg_b: f64,
    ) -> (f64, f64, f64) {
        (
            alpha * fg_r + (1.0 - alpha) * bg_r,
            alpha * fg_g + (1.0 - alpha) * bg_g,
            alpha * fg_b + (1.0 - alpha) * bg_b,
        )
    }

    /// Crea il titolo attribuito per il tasto `2º`:
    /// - a riposo (`is_active == false`): testo scuro `#1e1e1e` su sfondo giallo;
    /// - attivo (`is_active == true`): testo giallo `#f7d51d` su sfondo bezel attivo.
    #[must_use]
    pub fn second_button_attributed_title(is_active: bool) -> Retained<NSAttributedString> {
        let title_ns = NSString::from_str("2º");
        let len = title_ns.length();
        let attr = NSMutableAttributedString::initWithString(
            NSMutableAttributedString::alloc(),
            &title_ns,
        );
        let font = NSFont::boldSystemFontOfSize(13.0);
        let color = if is_active {
            second_button_color()
        } else {
            second_button_dark_color()
        };
        let para = NSMutableParagraphStyle::new();
        para.setAlignment(NSTextAlignment::Center);

        unsafe {
            let full_range = NSRange::new(0, len);
            attr.addAttribute_value_range(NSFontAttributeName, &font, full_range);
            attr.addAttribute_value_range(NSForegroundColorAttributeName, &color, full_range);
            attr.addAttribute_value_range(NSParagraphStyleAttributeName, &para, full_range);
        }

        Retained::into_super(attr)
    }

    /// Aggiorna l'aspetto visivo del tasto `2º`:
    /// - a riposo: bezel giallo `#f7d51d`, testo scuro `#1e1e1e`;
    /// - attivo: inversione con bezel risolto per l'apparenza corrente (variante scura `#1e1e1e` o chiara `#424242`),
    ///   e testo giallo `#f7d51d`.
    pub fn update_second_button_appearance(button: &NSButton, is_active: bool) {
        let (bezel, attr_title) = if is_active {
            let eff = button.effectiveAppearance();
            let active_color = second_button_active_color_for_appearance(&eff);
            (active_color, second_button_attributed_title(true))
        } else {
            (second_button_color(), second_button_attributed_title(false))
        };
        button.setBezelColor(Some(&bezel));
        button.setAttributedTitle(&attr_title);
    }

    pub const ANGLE_BUTTON_WIDTH: f64 = 44.0;
    pub const ANGLE_BUTTON_HEIGHT: f64 = 24.0;
    pub const ANGLE_BUTTON_X: f64 = 20.0;
    pub const ANGLE_BUTTON_Y: f64 = 568.0;

    /// Modalità di visualizzazione dell'interfaccia.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum ViewMode {
        #[default]
        Standard,
        Scientific,
        Programmer,
    }

    impl ViewMode {
        #[must_use]
        pub fn cycle(self) -> Self {
            match self {
                Self::Standard => Self::Scientific,
                Self::Scientific => Self::Programmer,
                Self::Programmer => Self::Standard,
            }
        }

        #[must_use]
        pub fn is_scientific(self) -> bool {
            matches!(self, Self::Scientific)
        }

        #[must_use]
        pub fn is_programmer(self) -> bool {
            matches!(self, Self::Programmer)
        }

        #[must_use]
        pub fn window_width(self) -> f64 {
            match self {
                Self::Standard => WINDOW_WIDTH_STANDARD,
                Self::Scientific => WINDOW_WIDTH_SCIENTIFIC,
                Self::Programmer => WINDOW_WIDTH_PROGRAMMER,
            }
        }

        #[must_use]
        pub fn window_height(self) -> f64 {
            match self {
                Self::Standard => WINDOW_HEIGHT_STANDARD,
                Self::Scientific => WINDOW_HEIGHT_SCIENTIFIC,
                Self::Programmer => WINDOW_HEIGHT_PROGRAMMER,
            }
        }

        #[must_use]
        pub fn capsule_y(self) -> f64 {
            match self {
                Self::Standard => 440.0,
                Self::Scientific | Self::Programmer => 524.0,
            }
        }

        #[must_use]
        pub fn display_base_y(self) -> f64 {
            match self {
                Self::Standard => 480.0,
                Self::Scientific => 564.0,
                Self::Programmer => 660.0,
            }
        }

        #[cfg_attr(not(test), allow(dead_code))]
        #[must_use]
        pub fn display_rows(self) -> [f64; 4] {
            let base = self.display_base_y();
            [base, base + 31.0, base + 62.0, base + 93.0]
        }

        #[must_use]
        pub const fn as_str(self) -> &'static str {
            match self {
                Self::Standard => "standard",
                Self::Scientific => "scientific",
                Self::Programmer => "programmer",
            }
        }

        #[must_use]
        pub fn from_str_lossy(s: &str) -> Self {
            match s.trim().to_ascii_lowercase().as_str() {
                "scientific" | "sci" => Self::Scientific,
                "programmer" | "prog" => Self::Programmer,
                _ => Self::Standard,
            }
        }
    }

    pub const PREF_KEY_VIEW_MODE: &str = "view_mode";
    pub const PREF_KEY_ANGLE_MODE: &str = "angle_mode";
    pub const PREF_KEY_PROGRAMMER_BASE: &str = "programmer_base";
    pub const PREF_KEY_DISPLAY_FORMAT: &str = "display_format";
    pub const PREF_KEY_DISPLAY_DECIMALS: &str = "display_decimals";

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

    #[cfg_attr(not(test), allow(dead_code))]
    #[must_use]
    pub fn display_style_from_str_lossy(s: &str) -> DisplayStyle {
        let tokens: Vec<&str> = s.split_whitespace().collect();
        if tokens.is_empty() {
            return DisplayStyle {
                format: DisplayFormat::Norm,
                decimals: 4,
            };
        }
        let (fmt, has_fmt) = match tokens[0].trim().to_ascii_lowercase().as_str() {
            "norm" => (DisplayFormat::Norm, true),
            "fix" => (DisplayFormat::Fix, true),
            "sci" => (DisplayFormat::Sci, true),
            "eng" => (DisplayFormat::Eng, true),
            _ => (DisplayFormat::Norm, false),
        };
        if !has_fmt {
            return DisplayStyle {
                format: DisplayFormat::Norm,
                decimals: 4,
            };
        }
        if tokens.len() > 1 {
            match tokens[1].parse::<u8>() {
                Ok(d) if d <= 9 => DisplayStyle {
                    format: fmt,
                    decimals: d,
                },
                _ => DisplayStyle {
                    format: DisplayFormat::Norm,
                    decimals: 4,
                },
            }
        } else {
            DisplayStyle {
                format: fmt,
                decimals: 4,
            }
        }
    }

    #[must_use]
    pub const fn angle_mode_as_str(mode: AngleMode) -> &'static str {
        match mode {
            AngleMode::Deg => "deg",
            AngleMode::Rad => "rad",
            AngleMode::Grad => "grad",
        }
    }

    #[must_use]
    pub fn angle_mode_from_str_lossy(s: &str) -> AngleMode {
        match s.trim().to_ascii_lowercase().as_str() {
            "rad" | "radianti" => AngleMode::Rad,
            "grad" | "gradi centesimali" | "grd" => AngleMode::Grad,
            _ => AngleMode::Deg,
        }
    }

    #[must_use]
    pub const fn base_as_str(base: Base) -> &'static str {
        match base {
            Base::Hex => "hex",
            Base::Dec => "dec",
            Base::Oct => "oct",
            Base::Bin => "bin",
        }
    }

    #[must_use]
    pub fn base_from_str_lossy(s: &str) -> Base {
        match s.trim().to_ascii_lowercase().as_str() {
            "hex" | "16" => Base::Hex,
            "oct" | "8" => Base::Oct,
            "bin" | "2" => Base::Bin,
            _ => Base::Dec,
        }
    }

    /// Restituisce il nome della suite `NSUserDefaults` isolata per il thread corrente.
    /// Il formato è `it.smanelli.rpn.tests.<id del thread>`, garantendo che due test
    /// in parallelo non possano mai condividere lo stesso archivio.
    #[cfg(test)]
    #[must_use]
    pub fn test_suite_name() -> String {
        let thread_id = std::thread::current().id();
        let id_str = format!("{thread_id:?}");
        let digits: String = id_str.chars().filter(|c| c.is_ascii_digit()).collect();
        let id = if digits.is_empty() {
            let clean: String = id_str.chars().filter(|c| c.is_alphanumeric()).collect();
            if clean.is_empty() {
                "default".to_string()
            } else {
                clean
            }
        } else {
            digits
        };
        format!("it.smanelli.rpn.tests.{id}")
    }

    /// Restituisce l'archivio `NSUserDefaults` da utilizzare:
    /// - In produzione (`#[cfg(not(test))]`): `NSUserDefaults::standardUserDefaults()`,
    ///   mantenendo esattamente l'accesso globale dell'applicazione;
    /// - Nei test (`#[cfg(test)]`): una suite dedicata e isolata per ciascun thread
    ///   (`it.smanelli.rpn.tests.<id del thread>`), garantendo che test concorrenti
    ///   non possano interferire reciprocamente né alterare le preferenze reali dell'utente.
    #[must_use]
    pub fn prefs_store() -> Retained<NSUserDefaults> {
        #[cfg(not(test))]
        {
            NSUserDefaults::standardUserDefaults()
        }
        #[cfg(test)]
        {
            let suite_ns = NSString::from_str(&test_suite_name());
            NSUserDefaults::initWithSuiteName(NSUserDefaults::alloc(), Some(&suite_ns))
                .expect("impossibile inizializzare suite NSUserDefaults di test")
        }
    }

    /// Salva la modalità della vista in `NSUserDefaults`.
    pub fn save_pref_view_mode(mode: ViewMode) {
        let defaults = prefs_store();
        let key = NSString::from_str(PREF_KEY_VIEW_MODE);
        let val = NSString::from_str(mode.as_str());
        unsafe { defaults.setObject_forKey(Some(&val), &key) };
    }

    /// Rilegge la modalità della vista da `NSUserDefaults` con fallback sicuro a `Standard`.
    #[must_use]
    pub fn load_pref_view_mode() -> ViewMode {
        let defaults = prefs_store();
        let key = NSString::from_str(PREF_KEY_VIEW_MODE);
        defaults.stringForKey(&key).map_or(ViewMode::Standard, |s| {
            ViewMode::from_str_lossy(&s.to_string())
        })
    }

    /// Salva l'unità di misura degli angoli in `NSUserDefaults`.
    pub fn save_pref_angle_mode(mode: AngleMode) {
        let defaults = prefs_store();
        let key = NSString::from_str(PREF_KEY_ANGLE_MODE);
        let val = NSString::from_str(angle_mode_as_str(mode));
        unsafe { defaults.setObject_forKey(Some(&val), &key) };
    }

    /// Rilegge l'unità di misura degli angoli da `NSUserDefaults` con fallback sicuro a `Deg`.
    #[must_use]
    pub fn load_pref_angle_mode() -> AngleMode {
        let defaults = prefs_store();
        let key = NSString::from_str(PREF_KEY_ANGLE_MODE);
        defaults.stringForKey(&key).map_or(AngleMode::Deg, |s| {
            angle_mode_from_str_lossy(&s.to_string())
        })
    }

    /// Salva la base di calcolo della vista programmatore in `NSUserDefaults`.
    pub fn save_pref_programmer_base(base: Base) {
        let defaults = prefs_store();
        let key = NSString::from_str(PREF_KEY_PROGRAMMER_BASE);
        let val = NSString::from_str(base_as_str(base));
        unsafe { defaults.setObject_forKey(Some(&val), &key) };
    }

    /// Rilegge la base della vista programmatore da `NSUserDefaults` con fallback sicuro a `Hex`.
    #[must_use]
    pub fn load_pref_programmer_base() -> Base {
        let defaults = prefs_store();
        let key = NSString::from_str(PREF_KEY_PROGRAMMER_BASE);
        defaults
            .stringForKey(&key)
            .map_or(Base::Hex, |s| base_from_str_lossy(&s.to_string()))
    }

    /// Salva lo stile di visualizzazione (formato e decimali) in `NSUserDefaults`.
    pub fn save_pref_display_style(style: DisplayStyle) {
        let defaults = prefs_store();
        let key_fmt = NSString::from_str(PREF_KEY_DISPLAY_FORMAT);
        let val_fmt = NSString::from_str(display_format_as_str(style.format));
        let key_dec = NSString::from_str(PREF_KEY_DISPLAY_DECIMALS);
        let val_dec = NSString::from_str(&style.decimals.to_string());
        unsafe {
            defaults.setObject_forKey(Some(&val_fmt), &key_fmt);
            defaults.setObject_forKey(Some(&val_dec), &key_dec);
        }
    }

    /// Rilegge lo stile di visualizzazione da `NSUserDefaults` con fallback a `Norm 4`.
    #[must_use]
    pub fn load_pref_display_style() -> DisplayStyle {
        let defaults = prefs_store();
        let key_fmt = NSString::from_str(PREF_KEY_DISPLAY_FORMAT);
        let key_dec = NSString::from_str(PREF_KEY_DISPLAY_DECIMALS);

        let format = defaults
            .stringForKey(&key_fmt)
            .map_or(DisplayFormat::Norm, |s| {
                display_format_from_str_lossy(&s.to_string())
            });

        let decimals = defaults.stringForKey(&key_dec).map_or(4, |s| {
            s.to_string()
                .trim()
                .parse::<u8>()
                .ok()
                .filter(|&d| d <= 9)
                .unwrap_or(4)
        });

        DisplayStyle { format, decimals }
    }

    /// Modalità di aspetto dell'applicazione (Sistema -> Chiaro -> Scuro).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum AppearanceMode {
        #[default]
        System,
        Light,
        Dark,
    }

    impl AppearanceMode {
        #[must_use]
        pub fn cycle(self) -> Self {
            match self {
                Self::System => Self::Light,
                Self::Light => Self::Dark,
                Self::Dark => Self::System,
            }
        }

        #[must_use]
        pub const fn as_str(self) -> &'static str {
            match self {
                Self::System => "system",
                Self::Light => "light",
                Self::Dark => "dark",
            }
        }

        #[must_use]
        pub fn from_str_lossy(s: &str) -> Self {
            match s.trim().to_ascii_lowercase().as_str() {
                "light" | "chiaro" => Self::Light,
                "dark" | "scuro" => Self::Dark,
                _ => Self::System,
            }
        }

        #[must_use]
        pub const fn menu_title(self) -> &'static str {
            match self {
                Self::System => "Aspetto: Sistema",
                Self::Light => "Aspetto: Chiaro",
                Self::Dark => "Aspetto: Scuro",
            }
        }
    }

    pub const PREF_KEY_APPEARANCE: &str = "appearance";

    /// Salva la modalità dell'aspetto in `NSUserDefaults`.
    pub fn save_pref_appearance(mode: AppearanceMode) {
        let defaults = prefs_store();
        let key = NSString::from_str(PREF_KEY_APPEARANCE);
        let val = NSString::from_str(mode.as_str());
        unsafe { defaults.setObject_forKey(Some(&val), &key) };
    }

    /// Rilegge la modalità dell'aspetto da `NSUserDefaults` con fallback sicuro a `System`.
    #[must_use]
    pub fn load_pref_appearance() -> AppearanceMode {
        let defaults = prefs_store();
        let key = NSString::from_str(PREF_KEY_APPEARANCE);
        defaults
            .stringForKey(&key)
            .map_or(AppearanceMode::System, |s| {
                AppearanceMode::from_str_lossy(&s.to_string())
            })
    }

    /// Applica l'aspetto specificato all'applicazione:
    /// - `System`: `setAppearance(None)` (segui il tema di macOS)
    /// - `Light`: `appearanceNamed(NSAppearanceNameAqua)`
    /// - `Dark`: `appearanceNamed(NSAppearanceNameDarkAqua)`
    pub fn apply_appearance(app: &NSApplication, mode: AppearanceMode) {
        match mode {
            AppearanceMode::System => {
                app.setAppearance(None);
            }
            AppearanceMode::Light => {
                let app_aqua = unsafe { NSAppearance::appearanceNamed(NSAppearanceNameAqua) };
                app.setAppearance(app_aqua.as_deref());
            }
            AppearanceMode::Dark => {
                let app_dark = unsafe { NSAppearance::appearanceNamed(NSAppearanceNameDarkAqua) };
                app.setAppearance(app_dark.as_deref());
            }
        }
    }

    /// Stato di attesa per i comandi con argomento (STO, STO+op e RCL).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum PendingState {
        None,
        Store,
        StoreOp(Op),
        Recall,
    }

    /// Esito della pressione di un tasto durante l'attesa di un registro.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum PendingOutcome {
        Execute(Command),
        CancelAndClear,
        CancelAndIgnore,
        Continue,
    }

    impl PendingState {
        /// Gestisce un'azione durante l'attesa del registro.
        #[must_use]
        pub fn handle_key(self, action: &str) -> Option<(PendingOutcome, PendingState)> {
            match self {
                PendingState::None => None,
                PendingState::Store => match action {
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                        let reg = (action.as_bytes()[0] - b'0') as usize;
                        Some((
                            PendingOutcome::Execute(Command::Store(reg)),
                            PendingState::None,
                        ))
                    }
                    "+" => Some((PendingOutcome::Continue, PendingState::StoreOp(Op::Add))),
                    "-" | "−" => Some((PendingOutcome::Continue, PendingState::StoreOp(Op::Sub))),
                    "*" | "×" => Some((PendingOutcome::Continue, PendingState::StoreOp(Op::Mul))),
                    "/" | "÷" => Some((PendingOutcome::Continue, PendingState::StoreOp(Op::Div))),
                    "C" => Some((PendingOutcome::CancelAndClear, PendingState::None)),
                    _ => Some((PendingOutcome::CancelAndIgnore, PendingState::None)),
                },
                PendingState::StoreOp(op) => match action {
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                        let reg = (action.as_bytes()[0] - b'0') as usize;
                        Some((
                            PendingOutcome::Execute(Command::StoreOp { op, register: reg }),
                            PendingState::None,
                        ))
                    }
                    "C" => Some((PendingOutcome::CancelAndClear, PendingState::None)),
                    _ => Some((PendingOutcome::CancelAndIgnore, PendingState::None)),
                },
                PendingState::Recall => match action {
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                        let reg = (action.as_bytes()[0] - b'0') as usize;
                        Some((
                            PendingOutcome::Execute(Command::Recall(reg)),
                            PendingState::None,
                        ))
                    }
                    "C" => Some((PendingOutcome::CancelAndClear, PendingState::None)),
                    _ => Some((PendingOutcome::CancelAndIgnore, PendingState::None)),
                },
            }
        }
    }

    /// Specifica di configurazione per un singolo pulsante dell'interfaccia.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct ButtonSpec {
        pub title: &'static str,
        pub tooltip: &'static str,
        pub shortcut: &'static str,
        pub is_orange: bool,
        pub font_size: f64,
        pub x: f64,
        pub y: f64,
        pub width: f64,
        pub height: f64,
    }

    struct KeyDef {
        title: &'static str,
        tooltip: &'static str,
        shortcut: &'static str,
        is_orange: bool,
        font_size: f64,
    }

    /// Specifica di uno dei 12 slot scientifici (2 colonne x 6 righe), contenente entrambe le funzioni (livello 1 e 2).
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct SciKeySlot {
        pub slot: usize,
        pub x: f64,
        pub y: f64,
        pub level1_title: &'static str,
        pub level1_desc: &'static str,
        pub level1_shortcut: &'static str,
        pub level2_title: &'static str,
        pub level2_desc: &'static str,
        pub level2_shortcut: &'static str,
        pub tooltip: &'static str,
    }

    /// Tabella delle 12 posizioni scientifiche stabili con le funzioni del livello 1 (sotto) e del livello 2 (sopra).
    pub const SCI_SLOTS: [SciKeySlot; 12] = [
        // Pos 1 (Col 0, Row 5, y = 436)
        SciKeySlot {
            slot: 0,
            x: 16.0,
            y: 436.0,
            level1_title: "x²",
            level1_desc: "quadrato",
            level1_shortcut: "⌥U",
            level2_title: "√x",
            level2_desc: "radice quadrata",
            level2_shortcut: "⌥Q",
            tooltip: "quadrato — ⌥U · con 2º: radice quadrata (⌥Q)",
        },
        // Pos 2 (Col 0, Row 4, y = 352)
        SciKeySlot {
            slot: 1,
            x: 16.0,
            y: 352.0,
            level1_title: "x³",
            level1_desc: "cubo",
            level1_shortcut: "⌥3",
            level2_title: "∛x",
            level2_desc: "radice cubica",
            level2_shortcut: "⌥B",
            tooltip: "cubo — ⌥3 · con 2º: radice cubica (⌥B)",
        },
        // Pos 3 (Col 0, Row 3, y = 268)
        SciKeySlot {
            slot: 2,
            x: 16.0,
            y: 268.0,
            level1_title: "xʸ",
            level1_desc: "x elevato a y",
            level1_shortcut: "⌥W",
            level2_title: "ʸ√x",
            level2_desc: "radice y-esima di x",
            level2_shortcut: "⌥Y",
            tooltip: "x elevato a y — ⌥W · con 2º: radice y-esima di x (⌥Y)",
        },
        // Pos 4 (Col 0, Row 2, y = 184)
        SciKeySlot {
            slot: 3,
            x: 16.0,
            y: 184.0,
            level1_title: "10ˣ",
            level1_desc: "10 elevato a x",
            level1_shortcut: "⌥D",
            level2_title: "log",
            level2_desc: "logaritmo in base 10",
            level2_shortcut: "⌥G",
            tooltip: "10 elevato a x — ⌥D · con 2º: logaritmo in base 10 (⌥G)",
        },
        // Pos 5 (Col 0, Row 1, y = 100)
        SciKeySlot {
            slot: 4,
            x: 16.0,
            y: 100.0,
            level1_title: "eˣ",
            level1_desc: "e elevato a x",
            level1_shortcut: "⌥X",
            level2_title: "ln",
            level2_desc: "logaritmo naturale",
            level2_shortcut: "⌥L",
            tooltip: "e elevato a x — ⌥X · con 2º: logaritmo naturale (⌥L)",
        },
        // Pos 6 (Col 0, Row 0, y = 16)
        SciKeySlot {
            slot: 5,
            x: 16.0,
            y: 16.0,
            level1_title: "sin",
            level1_desc: "seno",
            level1_shortcut: "⌥S",
            level2_title: "sin⁻¹",
            level2_desc: "arcoseno",
            level2_shortcut: "⌥J",
            tooltip: "seno — ⌥S · con 2º: arcoseno (⌥J)",
        },
        // Pos 7 (Col 1, Row 5, y = 436)
        SciKeySlot {
            slot: 6,
            x: 100.0,
            y: 436.0,
            level1_title: "cos",
            level1_desc: "coseno",
            level1_shortcut: "⌥C",
            level2_title: "cos⁻¹",
            level2_desc: "arcocoseno",
            level2_shortcut: "⌥K",
            tooltip: "coseno — ⌥C · con 2º: arcocoseno (⌥K)",
        },
        // Pos 8 (Col 1, Row 4, y = 352)
        SciKeySlot {
            slot: 7,
            x: 100.0,
            y: 352.0,
            level1_title: "tan",
            level1_desc: "tangente",
            level1_shortcut: "⌥T",
            level2_title: "tan⁻¹",
            level2_desc: "arcotangente",
            level2_shortcut: "⌥V",
            tooltip: "tangente — ⌥T · con 2º: arcotangente (⌥V)",
        },
        // Pos 9 (Col 1, Row 3, y = 268)
        SciKeySlot {
            slot: 8,
            x: 100.0,
            y: 268.0,
            level1_title: "sinh",
            level1_desc: "seno iperbolico",
            level1_shortcut: "⌥H",
            level2_title: "sinh⁻¹",
            level2_desc: "arcoseno iperbolico",
            level2_shortcut: "⌥4",
            tooltip: "seno iperbolico — ⌥H · con 2º: arcoseno iperbolico (⌥4)",
        },
        // Pos 10 (Col 1, Row 2, y = 184)
        SciKeySlot {
            slot: 9,
            x: 100.0,
            y: 184.0,
            level1_title: "cosh",
            level1_desc: "coseno iperbolico",
            level1_shortcut: "⌥O",
            level2_title: "cosh⁻¹",
            level2_desc: "arcocoseno iperbolico",
            level2_shortcut: "⌥5",
            tooltip: "coseno iperbolico — ⌥O · con 2º: arcocoseno iperbolico (⌥5)",
        },
        // Pos 11 (Col 1, Row 1, y = 100)
        SciKeySlot {
            slot: 10,
            x: 100.0,
            y: 100.0,
            level1_title: "tanh",
            level1_desc: "tangente iperbolica",
            level1_shortcut: "⌥Z",
            level2_title: "tanh⁻¹",
            level2_desc: "arcotangente iperbolica",
            level2_shortcut: "⌥6",
            tooltip: "tangente iperbolica — ⌥Z · con 2º: arcotangente iperbolica (⌥6)",
        },
        // Pos 12 (Col 1, Row 0, y = 16)
        SciKeySlot {
            slot: 11,
            x: 100.0,
            y: 16.0,
            level1_title: "1/x",
            level1_desc: "uno su X",
            level1_shortcut: "⌥I",
            level2_title: "x!",
            level2_desc: "fattoriale",
            level2_shortcut: "⌥F",
            tooltip: "uno su X — ⌥I · con 2º: fattoriale (⌥F)",
        },
    ];

    /// Risolve l'azione testuale per uno slot scientifico (0..12) e un livello (1 se false, 2 se true),
    /// in modo completamente indipendente dal testo visualizzato sul pulsante.
    #[must_use]
    pub fn scientific_action_for_slot(slot: usize, is_second: bool) -> Option<&'static str> {
        if slot >= SCI_SLOTS.len() {
            return None;
        }
        if is_second {
            Some(SCI_SLOTS[slot].level2_title)
        } else {
            Some(SCI_SLOTS[slot].level1_title)
        }
    }

    /// Risolve l'operazione (`Op`) per uno slot scientifico e un livello.
    #[cfg_attr(not(test), allow(dead_code))]
    #[must_use]
    pub fn scientific_op_for_slot(slot: usize, is_second: bool) -> Option<Op> {
        scientific_action_for_slot(slot, is_second).and_then(action_to_op)
    }

    /// Crea il titolo attribuito a due righe per un tasto scientifico:
    /// Crea il titolo attribuito a due righe per un tasto scientifico:
    /// funzione livello 2 (14 pt, giallo a contrasto garantito WCAG AA, sopra) e funzione livello 1 (21 pt, sotto).
    /// Lo scambio di enfasi (colore e peso) dipende da `is_second`:
    /// - `is_second == false`: livello 1 a colore pieno, livello 2 giallo di sistema attenuato (~70% opacità in scuro, 100% in chiaro per contrasto >= 4.5);
    /// - `is_second == true`: livello 2 giallo di sistema/ocra scuro pieno e in grassetto, livello 1 attenuato (~45% opacità).
    #[must_use]
    pub fn make_scientific_attributed_title(
        top_text: &str,
        bot_text: &str,
        is_second: bool,
        is_dark: bool,
    ) -> Retained<NSAttributedString> {
        let top_ns = NSString::from_str(top_text);
        let bot_ns = NSString::from_str(bot_text);
        let top_len = top_ns.length();
        let bot_len = bot_ns.length();

        let full_text = format!("{top_text}\n{bot_text}");
        let full_ns = NSString::from_str(&full_text);

        let attr =
            NSMutableAttributedString::initWithString(NSMutableAttributedString::alloc(), &full_ns);

        let para = NSMutableParagraphStyle::new();
        para.setAlignment(NSTextAlignment::Center);
        para.setLineBreakMode(NSLineBreakMode::ByWordWrapping);

        let full_range = NSRange::new(0, top_len + 1 + bot_len);
        let top_range = NSRange::new(0, top_len);
        let bot_range = NSRange::new(top_len + 1, bot_len);

        let (font_top, color_top, font_bot, color_bot) = if is_second {
            let ft = NSFont::boldSystemFontOfSize(14.0);
            let ct = if is_dark {
                second_label_dark_color()
            } else {
                second_label_light_color()
            };
            let fb = NSFont::systemFontOfSize(21.0);
            let cb = NSColor::labelColor().colorWithAlphaComponent(0.45);
            (ft, ct, fb, cb)
        } else {
            let ft = NSFont::systemFontOfSize(14.0);
            let ct = if is_dark {
                second_label_dark_color().colorWithAlphaComponent(DARK_SECOND_REST_ALPHA)
            } else {
                second_label_light_color().colorWithAlphaComponent(LIGHT_SECOND_REST_ALPHA)
            };
            let fb = NSFont::systemFontOfSize(21.0);
            let cb = NSColor::labelColor();
            (ft, ct, fb, cb)
        };

        unsafe {
            attr.addAttribute_value_range(NSParagraphStyleAttributeName, &para, full_range);
            attr.addAttribute_value_range(NSFontAttributeName, &font_top, top_range);
            attr.addAttribute_value_range(NSForegroundColorAttributeName, &color_top, top_range);
            attr.addAttribute_value_range(NSFontAttributeName, &font_bot, bot_range);
            attr.addAttribute_value_range(NSForegroundColorAttributeName, &color_bot, bot_range);
        }

        Retained::into_super(attr)
    }

    /// Crea il titolo attribuito a due righe per un tasto scientifico risolvendo l'apparenza specificata.
    #[must_use]
    pub fn make_scientific_attributed_title_for_appearance(
        top_text: &str,
        bot_text: &str,
        is_second: bool,
        appearance: &NSAppearance,
    ) -> Retained<NSAttributedString> {
        make_scientific_attributed_title(
            top_text,
            bot_text,
            is_second,
            is_dark_appearance(appearance),
        )
    }

    /// Specifiche dei 12 tasti scientifici (2 colonne x 6 righe) in base al livello attivo (1 o 2).
    #[must_use]
    pub fn scientific_button_specs_level(is_second: bool) -> [ButtonSpec; 12] {
        let mut specs = [ButtonSpec {
            title: "",
            tooltip: "",
            shortcut: "",
            is_orange: false,
            font_size: 21.0,
            x: 0.0,
            y: 0.0,
            width: 76.0,
            height: 76.0,
        }; 12];

        for i in 0..12 {
            let slot = &SCI_SLOTS[i];
            let (title, shortcut) = if is_second {
                (slot.level2_title, slot.level2_shortcut)
            } else {
                (slot.level1_title, slot.level1_shortcut)
            };
            specs[i] = ButtonSpec {
                title,
                tooltip: slot.tooltip,
                shortcut,
                is_orange: false,
                font_size: 21.0,
                x: slot.x,
                y: slot.y,
                width: 76.0,
                height: 76.0,
            };
        }

        specs
    }

    /// Specifiche dei 12 tasti scientifici al livello base (livello 1).
    #[must_use]
    pub fn scientific_button_specs() -> [ButtonSpec; 12] {
        scientific_button_specs_level(false)
    }

    /// Specifica del tasto per commutare la seconda funzione (2º).
    /// In vista scientifica sta sopra la colonna scientifica (x = 16, y = 524, 76x28).
    /// In vista base sta sopra il tasto di divisione (x = 268, y = 484, 76x24).
    #[must_use]
    pub fn second_button_spec(scientific: bool) -> ButtonSpec {
        second_button_spec_for_mode(if scientific {
            ViewMode::Scientific
        } else {
            ViewMode::Standard
        })
    }

    /// Specifica del tasto seconda funzione (2º) in base alla modalità di visualizzazione.
    #[must_use]
    pub fn second_button_spec_for_mode(mode: ViewMode) -> ButtonSpec {
        match mode {
            ViewMode::Standard => ButtonSpec {
                title: "2º",
                tooltip: "seconda funzione: attiva CLX — ⌥2",
                shortcut: "⌥2",
                is_orange: false,
                font_size: 13.0,
                x: BASE_SECOND_BUTTON_X,
                y: BASE_SECOND_BUTTON_Y,
                width: BASE_SECOND_BUTTON_WIDTH,
                height: BASE_SECOND_BUTTON_HEIGHT,
            },
            ViewMode::Scientific | ViewMode::Programmer => ButtonSpec {
                title: "2º",
                tooltip: "seconda funzione: inverte i tasti scientifici — ⌥2",
                shortcut: "⌥2",
                is_orange: false,
                font_size: 13.0,
                x: 16.0,
                y: SECOND_BUTTON_Y,
                width: SECOND_BUTTON_WIDTH,
                height: SECOND_BUTTON_HEIGHT,
            },
        }
    }

    /// Specifica del tasto commutatore gradi/radianti/gradi centesimali (nel display a sinistra, y = 568).
    #[must_use]
    pub fn angle_button_spec(mode: AngleMode) -> ButtonSpec {
        let (title, tooltip) = match mode {
            AngleMode::Deg => ("Deg", "passa a radianti — ⌥A"),
            AngleMode::Rad => ("Rad", "passa a gradi centesimali — ⌥A"),
            AngleMode::Grad => ("Grad", "passa a gradi — ⌥A"),
        };
        ButtonSpec {
            title,
            tooltip,
            shortcut: "⌥A",
            is_orange: false,
            font_size: 11.0,
            x: ANGLE_BUTTON_X,
            y: ANGLE_BUTTON_Y,
            width: ANGLE_BUTTON_WIDTH,
            height: ANGLE_BUTTON_HEIGHT,
        }
    }

    /// Specifiche dei tasti del tastierino standard (25 in base a 5 colonne, 20 in scientifica/programmatore).
    #[must_use]
    pub fn keypad_button_specs(scientific: bool) -> Vec<ButtonSpec> {
        const KEYPAD_DEFS: [[KeyDef; 4]; 5] = [
            // Riga 0 (y = 16)
            [
                KeyDef {
                    title: "+/−",
                    tooltip: "cambia segno — n",
                    shortcut: "n",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "0",
                    tooltip: "cifra 0 — 0",
                    shortcut: "0",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: ",",
                    tooltip: "separatore decimale — , oppure .",
                    shortcut: ", oppure .",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "enter",
                    tooltip: "impila il numero — ↩",
                    shortcut: "Return / Enter",
                    is_orange: true,
                    font_size: 18.0,
                },
            ],
            // Riga 1 (y = 100)
            [
                KeyDef {
                    title: "1",
                    tooltip: "cifra 1 — 1 · con 2º: pi greco (π)",
                    shortcut: "1",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "2",
                    tooltip: "cifra 2 — 2 · con 2º: costante e (e)",
                    shortcut: "2",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "3",
                    tooltip: "cifra 3 — 3",
                    shortcut: "3",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "+",
                    tooltip: "più — +",
                    shortcut: "+",
                    is_orange: true,
                    font_size: 24.0,
                },
            ],
            // Riga 2 (y = 184)
            [
                KeyDef {
                    title: "4",
                    tooltip: "cifra 4 — 4",
                    shortcut: "4",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "5",
                    tooltip: "cifra 5 — 5",
                    shortcut: "5",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "6",
                    tooltip: "cifra 6 — 6",
                    shortcut: "6",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "−",
                    tooltip: "meno — -",
                    shortcut: "-",
                    is_orange: true,
                    font_size: 24.0,
                },
            ],
            // Riga 3 (y = 268)
            [
                KeyDef {
                    title: "7",
                    tooltip: "cifra 7 — 7",
                    shortcut: "7",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "8",
                    tooltip: "cifra 8 — 8",
                    shortcut: "8",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "9",
                    tooltip: "cifra 9 — 9",
                    shortcut: "9",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "×",
                    tooltip: "moltiplicato — *",
                    shortcut: "*",
                    is_orange: true,
                    font_size: 24.0,
                },
            ],
            // Riga 4 (y = 352)
            [
                KeyDef {
                    title: "⌫",
                    tooltip: "cancella l'ultima cifra — ⌫ · con 2º: azzera X (CLX)",
                    shortcut: "Backspace / Delete",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "C",
                    tooltip: "azzera tutto — Esc",
                    shortcut: "Esc",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "%",
                    tooltip: "percentuale di un valore — %",
                    shortcut: "%",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "÷",
                    tooltip: "diviso — /",
                    shortcut: "/",
                    is_orange: true,
                    font_size: 24.0,
                },
            ],
        ];

        let cols = if scientific {
            [
                KEYPAD_COLS_SCIENTIFIC[2],
                KEYPAD_COLS_SCIENTIFIC[3],
                KEYPAD_COLS_SCIENTIFIC[4],
                KEYPAD_COLS_SCIENTIFIC[5],
            ]
        } else {
            [
                KEYPAD_COLS_STANDARD[0],
                KEYPAD_COLS_STANDARD[1],
                KEYPAD_COLS_STANDARD[2],
                KEYPAD_COLS_STANDARD[3],
            ]
        };

        let mut specs = Vec::with_capacity(if scientific { 20 } else { 25 });

        for (row_idx, row) in KEYPAD_DEFS.iter().enumerate() {
            let y = 16.0 + row_idx as f64 * 84.0;
            for (col_idx, def) in row.iter().enumerate() {
                let x = cols[col_idx];
                specs.push(ButtonSpec {
                    title: def.title,
                    tooltip: def.tooltip,
                    shortcut: def.shortcut,
                    is_orange: def.is_orange,
                    font_size: def.font_size,
                    x,
                    y,
                    width: 76.0,
                    height: 76.0,
                });
            }
        }

        if !scientific {
            // Quinta colonna (x = 352):
            // - EE alla riga y = 268 (riga 3, accanto a 7 8 9 ×) [index 20]
            // - MOD alla riga y = 16 (riga 0, accanto a +/− 0 , enter) [index 21]
            // - nPr alla riga y = 100 (riga 1, accanto a 1 2 3 +) [index 22]
            // - nCr alla riga y = 184 (riga 2, accanto a 4 5 6 −) [index 23]
            // - Δ% alla riga y = 352 (riga 4, accanto a ⌫ C % ÷) [index 24]
            specs.push(ButtonSpec {
                title: "EE",
                tooltip: "notazione scientifica — ⌥N",
                shortcut: "⌥N",
                is_orange: false,
                font_size: 21.0,
                x: KEYPAD_COLS_STANDARD[4],
                y: 268.0,
                width: 76.0,
                height: 76.0,
            });
            specs.push(ButtonSpec {
                title: "MOD",
                tooltip: "resto con il segno del divisore — m",
                shortcut: "m",
                is_orange: false,
                font_size: 21.0,
                x: KEYPAD_COLS_STANDARD[4],
                y: 16.0,
                width: 76.0,
                height: 76.0,
            });
            specs.push(ButtonSpec {
                title: "nPr",
                tooltip: "disposizioni di Y su X — ⇧P",
                shortcut: "⇧P",
                is_orange: false,
                font_size: 21.0,
                x: KEYPAD_COLS_STANDARD[4],
                y: 100.0,
                width: 76.0,
                height: 76.0,
            });
            specs.push(ButtonSpec {
                title: "nCr",
                tooltip: "combinazioni di Y su X — ⇧C",
                shortcut: "⇧C",
                is_orange: false,
                font_size: 21.0,
                x: KEYPAD_COLS_STANDARD[4],
                y: 184.0,
                width: 76.0,
                height: 76.0,
            });
            specs.push(ButtonSpec {
                title: "Δ%",
                tooltip: "variazione percentuale — ⌥%",
                shortcut: "⌥%",
                is_orange: false,
                font_size: 21.0,
                x: KEYPAD_COLS_STANDARD[4],
                y: 352.0,
                width: 76.0,
                height: 76.0,
            });
        }

        specs
    }

    /// Specifiche delle 5 capsule di gestione stack e registri (y = 440 in base, y = 524 in scientifica/programmatore).
    #[must_use]
    pub fn capsule_button_specs(scientific: bool) -> [ButtonSpec; 5] {
        const CAPSULE_DEFS: [(&str, &str, &str); 5] = [
            ("x⇄y", "scambia X e Y — x", "x"),
            ("LSTx", "richiama l'ultimo X — L", "L"),
            ("drop", "elimina la cima — ⇧D", "⇧D"),
            (
                "STO",
                "memorizza X in un registro (premi cifra, oppure operazione +, −, ×, ÷ e cifra) — ⌥M",
                "⌥M",
            ),
            (
                "RCL",
                "richiama un registro: premi e poi la cifra — ⌥R",
                "⌥R",
            ),
        ];

        let start_x = if scientific { 184.0 } else { 16.0 };
        let y = if scientific { 524.0 } else { 440.0 };
        let mut specs = [ButtonSpec {
            title: "",
            tooltip: "",
            shortcut: "",
            is_orange: false,
            font_size: CAPSULE_FONT_SIZE,
            x: 0.0,
            y,
            width: CAPSULE_WIDTH,
            height: CAPSULE_HEIGHT,
        }; 5];

        for (idx, &(title, tooltip, shortcut)) in CAPSULE_DEFS.iter().enumerate() {
            let x = start_x + idx as f64 * (CAPSULE_WIDTH + 8.0);
            specs[idx] = ButtonSpec {
                title,
                tooltip,
                shortcut,
                is_orange: false,
                font_size: CAPSULE_FONT_SIZE,
                x,
                y,
                width: CAPSULE_WIDTH,
                height: CAPSULE_HEIGHT,
            };
        }

        specs
    }

    /// Tooltip per i 64 bit (MSB 63 a LSB 0).
    pub const BIT_TOOLTIPS: [&str; 64] = [
        "bit 63 — clicca per capovolgere",
        "bit 62 — clicca per capovolgere",
        "bit 61 — clicca per capovolgere",
        "bit 60 — clicca per capovolgere",
        "bit 59 — clicca per capovolgere",
        "bit 58 — clicca per capovolgere",
        "bit 57 — clicca per capovolgere",
        "bit 56 — clicca per capovolgere",
        "bit 55 — clicca per capovolgere",
        "bit 54 — clicca per capovolgere",
        "bit 53 — clicca per capovolgere",
        "bit 52 — clicca per capovolgere",
        "bit 51 — clicca per capovolgere",
        "bit 50 — clicca per capovolgere",
        "bit 49 — clicca per capovolgere",
        "bit 48 — clicca per capovolgere",
        "bit 47 — clicca per capovolgere",
        "bit 46 — clicca per capovolgere",
        "bit 45 — clicca per capovolgere",
        "bit 44 — clicca per capovolgere",
        "bit 43 — clicca per capovolgere",
        "bit 42 — clicca per capovolgere",
        "bit 41 — clicca per capovolgere",
        "bit 40 — clicca per capovolgere",
        "bit 39 — clicca per capovolgere",
        "bit 38 — clicca per capovolgere",
        "bit 37 — clicca per capovolgere",
        "bit 36 — clicca per capovolgere",
        "bit 35 — clicca per capovolgere",
        "bit 34 — clicca per capovolgere",
        "bit 33 — clicca per capovolgere",
        "bit 32 — clicca per capovolgere",
        "bit 31 — clicca per capovolgere",
        "bit 30 — clicca per capovolgere",
        "bit 29 — clicca per capovolgere",
        "bit 28 — clicca per capovolgere",
        "bit 27 — clicca per capovolgere",
        "bit 26 — clicca per capovolgere",
        "bit 25 — clicca per capovolgere",
        "bit 24 — clicca per capovolgere",
        "bit 23 — clicca per capovolgere",
        "bit 22 — clicca per capovolgere",
        "bit 21 — clicca per capovolgere",
        "bit 20 — clicca per capovolgere",
        "bit 19 — clicca per capovolgere",
        "bit 18 — clicca per capovolgere",
        "bit 17 — clicca per capovolgere",
        "bit 16 — clicca per capovolgere",
        "bit 15 — clicca per capovolgere",
        "bit 14 — clicca per capovolgere",
        "bit 13 — clicca per capovolgere",
        "bit 12 — clicca per capovolgere",
        "bit 11 — clicca per capovolgere",
        "bit 10 — clicca per capovolgere",
        "bit 9 — clicca per capovolgere",
        "bit 8 — clicca per capovolgere",
        "bit 7 — clicca per capovolgere",
        "bit 6 — clicca per capovolgere",
        "bit 5 — clicca per capovolgere",
        "bit 4 — clicca per capovolgere",
        "bit 3 — clicca per capovolgere",
        "bit 2 — clicca per capovolgere",
        "bit 1 — clicca per capovolgere",
        "bit 0 — clicca per capovolgere",
    ];

    /// Scorciatoie per i 64 bit (MSB 63 a LSB 0).
    pub const BIT_SHORTCUTS: [&str; 64] = [
        "bit 63", "bit 62", "bit 61", "bit 60", "bit 59", "bit 58", "bit 57", "bit 56", "bit 55",
        "bit 54", "bit 53", "bit 52", "bit 51", "bit 50", "bit 49", "bit 48", "bit 47", "bit 46",
        "bit 45", "bit 44", "bit 43", "bit 42", "bit 41", "bit 40", "bit 39", "bit 38", "bit 37",
        "bit 36", "bit 35", "bit 34", "bit 33", "bit 32", "bit 31", "bit 30", "bit 29", "bit 28",
        "bit 27", "bit 26", "bit 25", "bit 24", "bit 23", "bit 22", "bit 21", "bit 20", "bit 19",
        "bit 18", "bit 17", "bit 16", "bit 15", "bit 14", "bit 13", "bit 12", "bit 11", "bit 10",
        "bit 9", "bit 8", "bit 7", "bit 6", "bit 5", "bit 4", "bit 3", "bit 2", "bit 1", "bit 0",
    ];

    /// Specifica del pulsante di commutazione della vista (x = 72, stessa riga di Deg/Rad).
    /// Mostra l'etichetta della vista corrente (Std, Sci, Prog); il click cicla la vista.
    #[must_use]
    pub fn toggle_button_spec(mode: ViewMode) -> ButtonSpec {
        let (title, tooltip) = match mode {
            ViewMode::Standard => (
                "Std",
                "vista corrente: standard — premi per scientifica — ⌘K",
            ),
            ViewMode::Scientific => (
                "Sci",
                "vista corrente: scientifica — premi per programmatore — ⌘K",
            ),
            ViewMode::Programmer => (
                "Prog",
                "vista corrente: programmatore — premi per standard — ⌘K",
            ),
        };
        let x = TOGGLE_BUTTON_X;
        let y = mode.display_base_y() + 4.0;

        ButtonSpec {
            title,
            tooltip,
            shortcut: "⌘K",
            is_orange: false,
            font_size: TOGGLE_BUTTON_FONT_SIZE,
            x,
            y,
            width: toggle_button_width(),
            height: TOGGLE_BUTTON_HEIGHT,
        }
    }

    /// Specifiche dei 6 tasti esadecimali A-F in colonna 1 (x = 100.0).
    #[must_use]
    pub fn hex_button_specs() -> [ButtonSpec; 6] {
        const HEX_DEFS: [(&str, &str, &str, f64); 6] = [
            ("A", "cifra esadecimale A — A", "A", 436.0),
            ("B", "cifra esadecimale B — B", "B", 352.0),
            ("C", "cifra esadecimale C — C", "C", 268.0),
            ("D", "cifra esadecimale D — D", "D", 184.0),
            ("E", "cifra esadecimale E — E", "E", 100.0),
            ("F", "cifra esadecimale F — F", "F", 16.0),
        ];

        let mut specs = [ButtonSpec {
            title: "",
            tooltip: "",
            shortcut: "",
            is_orange: false,
            font_size: 24.0,
            x: 100.0,
            y: 0.0,
            width: 76.0,
            height: 76.0,
        }; 6];

        for (idx, def) in HEX_DEFS.iter().enumerate() {
            specs[idx] = ButtonSpec {
                title: def.0,
                tooltip: def.1,
                shortcut: def.2,
                is_orange: false,
                font_size: 24.0,
                x: 100.0,
                y: def.3,
                width: 76.0,
                height: 76.0,
            };
        }

        specs
    }

    /// Specifiche dei 9 tasti delle operazioni sui bit in colonna 0 (x = 16.0, larghezza 76, altezza 42, passo 50).
    #[must_use]
    pub fn bit_op_button_specs() -> [ButtonSpec; 9] {
        const BIT_OP_DEFS: [(&str, &str, &str, f64); 9] = [
            ("NOT", "negazione bit a bit — not", "not", 466.0),
            ("AND", "AND bit a bit — and", "and", 416.0),
            ("OR", "OR bit a bit — or", "or", 366.0),
            ("XOR", "XOR bit a bit — xor", "xor", 316.0),
            ("<<", "scorrimento a sinistra — <<", "<<", 266.0),
            (">>", "scorrimento a destra — >>", ">>", 216.0),
            ("ROL", "rotazione a sinistra — rol", "rol", 166.0),
            ("ROR", "rotazione a destra — ror", "ror", 116.0),
            (
                "BSWAP",
                "inversione dell'ordine dei byte — bswap",
                "bswap",
                66.0,
            ),
        ];

        let mut specs = [ButtonSpec {
            title: "",
            tooltip: "",
            shortcut: "",
            is_orange: false,
            font_size: 14.0,
            x: 16.0,
            y: 0.0,
            width: 76.0,
            height: 42.0,
        }; 9];

        for (idx, def) in BIT_OP_DEFS.iter().enumerate() {
            specs[idx] = ButtonSpec {
                title: def.0,
                tooltip: def.1,
                shortcut: def.2,
                is_orange: false,
                font_size: 14.0,
                x: 16.0,
                y: def.3,
                width: 76.0,
                height: 42.0,
            };
        }

        specs
    }

    /// Specifiche dei 4 tasti di selezione della base numerica (HEX, DEC, OCT, BIN, y = 620.0).
    #[must_use]
    pub fn base_button_specs() -> [ButtonSpec; 4] {
        const BASE_DEFS: [(&str, &str, &str); 4] = [
            ("HEX", "base esadecimale — hex", "hex"),
            ("DEC", "base decimale — dec", "dec"),
            ("OCT", "base ottale — oct", "oct"),
            ("BIN", "base binaria — bin", "bin"),
        ];

        let mut specs = [ButtonSpec {
            title: "",
            tooltip: "",
            shortcut: "",
            is_orange: false,
            font_size: 13.0,
            x: 0.0,
            y: 620.0,
            width: 118.0,
            height: 28.0,
        }; 4];

        for (idx, def) in BASE_DEFS.iter().enumerate() {
            let x = 16.0 + idx as f64 * (118.0 + 8.0);
            specs[idx] = ButtonSpec {
                title: def.0,
                tooltip: def.1,
                shortcut: def.2,
                is_orange: false,
                font_size: 13.0,
                x,
                y: 620.0,
                width: 118.0,
                height: 28.0,
            };
        }

        specs
    }

    /// Specifiche dei 64 elementi della parola a 64 bit (y = 564.0, altezza 44.0).
    #[must_use]
    pub fn bit_row_specs() -> [ButtonSpec; 64] {
        let mut specs = [ButtonSpec {
            title: "0",
            tooltip: "",
            shortcut: "",
            is_orange: false,
            font_size: 9.0,
            x: 0.0,
            y: 564.0,
            width: 6.0,
            height: 44.0,
        }; 64];

        for (idx, spec) in specs.iter_mut().enumerate() {
            let byte_idx = idx / 8;
            let bit_in_byte = idx % 8;
            let x = 16.0 + byte_idx as f64 * (55.0 + 8.0) + bit_in_byte as f64 * (6.0 + 1.0);
            *spec = ButtonSpec {
                title: "0",
                tooltip: BIT_TOOLTIPS[idx],
                shortcut: BIT_SHORTCUTS[idx],
                is_orange: false,
                font_size: 9.0,
                x,
                y: 564.0,
                width: 6.0,
                height: 44.0,
            };
        }

        specs
    }

    /// Restituisce i pulsanti visibili per ciascuna vista specifica.
    #[cfg_attr(not(test), allow(dead_code))]
    #[must_use]
    pub fn buttons_for_view(mode: ViewMode) -> Vec<ButtonSpec> {
        match mode {
            ViewMode::Standard => {
                let mut v = Vec::with_capacity(32);
                v.extend(keypad_button_specs(false));
                v.extend(capsule_button_specs(false));
                v.push(toggle_button_spec(mode));
                v.push(second_button_spec_for_mode(mode));
                v
            }
            ViewMode::Scientific => {
                let mut v = Vec::with_capacity(39);
                v.extend(keypad_button_specs(true));
                v.extend(capsule_button_specs(true));
                v.extend(scientific_button_specs());
                v.push(toggle_button_spec(mode));
                v.push(second_button_spec_for_mode(mode));
                v
            }
            ViewMode::Programmer => {
                let mut v = Vec::with_capacity(109);
                v.extend(keypad_button_specs(true));
                v.extend(hex_button_specs());
                v.extend(bit_op_button_specs());
                v.extend(capsule_button_specs(true));
                v.extend(base_button_specs());
                v.extend(bit_row_specs());
                v.push(toggle_button_spec(mode));
                v
            }
        }
    }

    /// Restituisce le specifiche di tutti i 127 pulsanti creati nell'applicazione.
    #[must_use]
    pub fn all_button_specs() -> Vec<ButtonSpec> {
        let mut specs = Vec::with_capacity(127);
        for k in keypad_button_specs(false) {
            specs.push(k);
        }
        for c in capsule_button_specs(false) {
            specs.push(c);
        }
        for s in scientific_button_specs() {
            specs.push(s);
        }
        specs.push(toggle_button_spec(ViewMode::Standard));
        specs.push(second_button_spec(false));
        for h in hex_button_specs() {
            specs.push(h);
        }
        for b in bit_op_button_specs() {
            specs.push(b);
        }
        for base in base_button_specs() {
            specs.push(base);
        }
        for bit in bit_row_specs() {
            specs.push(bit);
        }
        specs
    }

    /// Mappa un'azione testuale nell'operazione corrispondente del motore RPN.
    #[must_use]
    pub fn action_to_op(action: &str) -> Option<Op> {
        match action {
            "+" => Some(Op::Add),
            "-" | "−" => Some(Op::Sub),
            "*" | "×" => Some(Op::Mul),
            "/" | "÷" => Some(Op::Div),
            "%" => Some(Op::Percent),
            "+/−" | "neg" => Some(Op::Neg),
            "x↔y" | "x⇄y" | "swap" => Some(Op::Swap),
            "dup" => Some(Op::Dup),
            "drop" => Some(Op::Drop),
            "R↓" | "rd" => Some(Op::RollDown),
            "R↑" | "ru" => Some(Op::RollUp),
            "lastx" | "LASTx" | "last_x" | "LSTx" | "lstx" => Some(Op::LastX),
            "clx" | "CLx" | "CLX" | "clear_x" => Some(Op::ClearX),
            "MOD" | "mod" => Some(Op::Mod),
            "nPr" | "npr" => Some(Op::Perm),
            "nCr" | "ncr" => Some(Op::Comb),
            "Δ%" | "dpct" => Some(Op::PercentChange),
            // Scientifici Livello 1
            "x²" | "sq" => Some(Op::Square),
            "x³" | "cube" => Some(Op::Cube),
            "xʸ" | "pow" => Some(Op::Pow),
            "10ˣ" | "exp10" => Some(Op::Exp10),
            "eˣ" | "e^x" | "exp" => Some(Op::Exp),
            "EE" | "ee" => Some(Op::Ee),
            "√" | "√x" | "sqrt" => Some(Op::Sqrt),
            "∛" | "∛x" | "cbrt" => Some(Op::Cbrt),
            "ln" => Some(Op::Ln),
            "log" => Some(Op::Log10),
            "sin" => Some(Op::Sin),
            "cos" => Some(Op::Cos),
            "tan" => Some(Op::Tan),
            "sinh" => Some(Op::Sinh),
            "cosh" => Some(Op::Cosh),
            "tanh" => Some(Op::Tanh),
            // Scientifici Livello 2
            "1/x" | "inv" => Some(Op::Inv),
            "ʸ√x" | "yroot" => Some(Op::NthRoot),
            "π" | "pi" => Some(Op::Pi),
            "e" => Some(Op::E),
            "x!" | "fact" | "!" => Some(Op::Factorial),
            "sin⁻¹" | "asin" => Some(Op::Asin),
            "cos⁻¹" | "acos" => Some(Op::Acos),
            "tan⁻¹" | "atan" => Some(Op::Atan),
            "sinh⁻¹" | "asinh" => Some(Op::Asinh),
            "cosh⁻¹" | "acosh" => Some(Op::Acosh),
            "tanh⁻¹" | "atanh" => Some(Op::Atanh),
            // Operazioni sui bit
            "NOT" | "not" | "~" => Some(Op::BitNot),
            "AND" | "and" | "&" => Some(Op::BitAnd),
            "OR" | "or" | "|" => Some(Op::BitOr),
            "XOR" | "xor" | "^" => Some(Op::BitXor),
            "<<" | "shl" => Some(Op::Shl),
            ">>" | "shr" => Some(Op::Shr),
            "ROL" | "rol" => Some(Op::RotateLeft),
            "ROR" | "ror" => Some(Op::RotateRight),
            "BSWAP" | "bswap" => Some(Op::ByteFlip),
            // Conversioni gradi/ore ↔ minuti/secondi (Fase 8t)
            "→HMS" | "->HMS" | "hms" | "HMS" => Some(Op::ToHms),
            "→H" | "->H" | "h" | "H" => Some(Op::ToH),
            _ => None,
        }
    }

    /// Riferimenti alle voci del menu Formato numerico per aggiornare le spunte.
    #[derive(Debug)]
    pub struct FormatMenuItems {
        pub norm: Retained<NSMenuItem>,
        pub fix: Retained<NSMenuItem>,
        pub sci: Retained<NSMenuItem>,
        pub eng: Retained<NSMenuItem>,
        pub decimals: [Retained<NSMenuItem>; 10],
    }

    /// Variabili d'istanza (ivars) della classe Objective-C `RpnController`.
    ///
    /// Lo stato è racchiuso in `RefCell` perché le action arrivano tramite riferimento condiviso `&self`.
    pub(crate) struct ControllerIvars {
        pub(crate) engine: RefCell<Engine>,
        pub(crate) buffer: RefCell<String>,
        pub(crate) pending: RefCell<PendingState>,
        pub(crate) view_mode: RefCell<ViewMode>,
        pub(crate) second_function: RefCell<bool>,
        pub(crate) display_x: Retained<NSTextField>,
        pub(crate) display_y: Retained<NSTextField>,
        pub(crate) display_z: Retained<NSTextField>,
        pub(crate) display_t: Retained<NSTextField>,
        pub(crate) display_label_x: Retained<NSTextField>,
        pub(crate) display_label_y: Retained<NSTextField>,
        pub(crate) display_label_z: Retained<NSTextField>,
        pub(crate) display_label_t: Retained<NSTextField>,
        pub(crate) stack_label: Retained<NSTextField>,
        pub(crate) format_indicator_label: Retained<NSTextField>,
        pub(crate) format_menu_items: RefCell<Option<FormatMenuItems>>,
        pub(crate) window: RefCell<Option<Retained<NSWindow>>>,
        pub(crate) toggle_button: RefCell<Option<Retained<NSButton>>>,
        pub(crate) second_button: RefCell<Option<Retained<NSButton>>>,
        pub(crate) angle_button: RefCell<Option<Retained<NSButton>>>,
        pub(crate) scientific_buttons: RefCell<Vec<Retained<NSButton>>>,
        pub(crate) keypad_buttons: RefCell<Vec<Retained<NSButton>>>,
        pub(crate) capsule_buttons: RefCell<Vec<Retained<NSButton>>>,
        pub(crate) separators: RefCell<Vec<Retained<NSBox>>>,
        pub(crate) programmer_hex_buttons: RefCell<Vec<Retained<NSButton>>>,
        pub(crate) programmer_bit_op_buttons: RefCell<Vec<Retained<NSButton>>>,
        pub(crate) programmer_base_buttons: RefCell<Vec<Retained<NSButton>>>,
        pub(crate) programmer_bit_buttons: RefCell<Vec<Retained<NSButton>>>,
        pub(crate) view_mode_menu_item: RefCell<Option<Retained<NSMenuItem>>>,
        pub(crate) appearance_mode: RefCell<AppearanceMode>,
        pub(crate) appearance_menu_item: RefCell<Option<Retained<NSMenuItem>>>,
    }

    define_class!(
        // SAFETY:
        // - `NSObject` non impone requisiti di sottoclasse non rispettati.
        // - `RpnController` non implementa `Drop`.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "RpnController"]
        #[ivars = ControllerIvars]
        pub(crate) struct RpnController;

        // SAFETY: `NSObjectProtocol` non ha requisiti di sicurezza particolari.
        unsafe impl NSObjectProtocol for RpnController {}

        // SAFETY: `NSApplicationDelegate` non ha requisiti di sicurezza particolari.
        unsafe impl NSApplicationDelegate for RpnController {
            #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
            fn application_should_terminate_after_last_window_closed(
                &self,
                _sender: &NSApplication,
            ) -> bool {
                true
            }
        }

        impl RpnController {
            /// Action per tutti i pulsanti operativi standard (tastierino, capsule, bit op).
            #[unsafe(method(pressed:))]
            fn pressed(&self, sender: &NSButton) {
                let tag = sender.tag() as usize;
                if tag < SCI_SLOTS.len() && sender.action() == Some(sel!(pressedSci:)) {
                    let is_second = *self.ivars().second_function.borrow();
                    if let Some(action) = scientific_action_for_slot(tag, is_second) {
                        self.handle_action(action);
                        return;
                    }
                }
                let title = sender.title().to_string();
                if tag == BACKSPACE_BUTTON_INDEX || title == "⌫" || title.contains('⌫') {
                    self.handle_action("⌫");
                    return;
                }
                if tag == DIGIT_1_BUTTON_INDEX || title == "1" || title.contains('1') {
                    self.handle_action("1");
                    return;
                }
                if tag == DIGIT_2_BUTTON_INDEX || title == "2" || title.contains('2') {
                    self.handle_action("2");
                    return;
                }
                self.handle_action(&title);
            }

            /// Action per i 12 tasti scientifici: risolve l'azione dallo slot e dal livello corrente, mai dal titolo.
            #[unsafe(method(pressedSci:))]
            fn pressed_sci_action(&self, sender: &NSButton) {
                let tag = sender.tag() as usize;
                let is_second = *self.ivars().second_function.borrow();
                if let Some(action) = scientific_action_for_slot(tag, is_second) {
                    self.handle_action(action);
                }
            }

            /// Action per i tasti esadecimali A-F.
            #[unsafe(method(pressedHex:))]
            fn pressed_hex_action(&self, sender: &NSButton) {
                let title = sender.title().to_string();
                if title == "C" {
                    self.handle_action("C_hex");
                } else {
                    self.handle_action(&title);
                }
            }

            /// Action per i tasti di selezione base (HEX, DEC, OCT, BIN).
            #[unsafe(method(pressedBase:))]
            fn pressed_base_action(&self, sender: &NSButton) {
                let title = sender.title().to_string();
                self.handle_base_action(&title);
            }

            /// Action per i 64 bit della parola.
            #[unsafe(method(pressedBit:))]
            fn pressed_bit_action(&self, sender: &NSButton) {
                let bit = sender.tag() as u8;
                self.handle_bit_click(bit);
            }

            /// Action per commutare ciclicamente la vista (Standard -> Scientifica -> Programmatore -> Standard).
            #[unsafe(method(toggleView:))]
            fn toggle_view_action(&self, _sender: Option<&AnyObject>) {
                self.toggle_view();
            }

            /// Action per commutare la vista (compatibilità con menu/selettori esistenti).
            #[unsafe(method(toggleScientific:))]
            fn toggle_scientific_action(&self, _sender: Option<&AnyObject>) {
                self.toggle_view();
            }

            /// Action per commutare la seconda funzione (2º).
            #[unsafe(method(toggleSecondFunction:))]
            fn toggle_second_function_action(&self, _sender: Option<&AnyObject>) {
                self.toggle_second_function();
            }

            /// Action per commutare gradi e radianti (Deg / Rad).
            #[unsafe(method(toggleAngleMode:))]
            fn toggle_angle_mode_action(&self, _sender: Option<&AnyObject>) {
                self.toggle_angle_mode();
            }

            /// Action per commutare ciclicamente l'aspetto (Sistema -> Chiaro -> Scuro -> Sistema).
            #[unsafe(method(toggleAppearance:))]
            fn toggle_appearance_action(&self, _sender: Option<&AnyObject>) {
                self.toggle_appearance();
            }

            /// Action per impostare il formato numerico Norm.
            #[unsafe(method(selectFormatNorm:))]
            fn select_format_norm_action(&self, _sender: Option<&AnyObject>) {
                self.select_format_norm();
            }

            /// Action per impostare il formato numerico Fix.
            #[unsafe(method(selectFormatFix:))]
            fn select_format_fix_action(&self, _sender: Option<&AnyObject>) {
                self.select_format_fix();
            }

            /// Action per impostare il formato numerico Sci.
            #[unsafe(method(selectFormatSci:))]
            fn select_format_sci_action(&self, _sender: Option<&AnyObject>) {
                self.select_format_sci();
            }

            /// Action per impostare il formato numerico Eng.
            #[unsafe(method(selectFormatEng:))]
            fn select_format_eng_action(&self, _sender: Option<&AnyObject>) {
                self.select_format_eng();
            }

            /// Action per impostare i decimali tramite tag del menu item (0..=9).
            #[unsafe(method(selectDecimals:))]
            fn select_decimals_action(&self, sender: Option<&AnyObject>) {
                if let Some(obj) = sender {
                    let tag: isize = unsafe { msg_send![obj, tag] };
                    let d = (tag.max(0) as usize).min(9) as u8;
                    self.select_decimals(d);
                }
            }

            /// Action per la conversione gradi/ore in ore.minuti.secondi (→HMS).
            #[unsafe(method(convertToHms:))]
            fn convert_to_hms_action(&self, _sender: Option<&AnyObject>) {
                self.convert_to_hms();
            }

            /// Action per la conversione ore.minuti.secondi in ore/gradi decimali (→H).
            #[unsafe(method(convertToH:))]
            fn convert_to_h_action(&self, _sender: Option<&AnyObject>) {
                self.convert_to_h();
            }
        }
    );

    /// Insieme dei riferimenti alle viste gestite per il ridimensionamento dinamico.
    pub struct AttachedViews {
        pub window: Option<Retained<NSWindow>>,
        pub toggle_button: Retained<NSButton>,
        pub second_button: Retained<NSButton>,
        pub angle_button: Retained<NSButton>,
        pub scientific_buttons: Vec<Retained<NSButton>>,
        pub keypad_buttons: Vec<Retained<NSButton>>,
        pub capsule_buttons: Vec<Retained<NSButton>>,
        pub separators: Vec<Retained<NSBox>>,
        pub programmer_hex_buttons: Vec<Retained<NSButton>>,
        pub programmer_bit_op_buttons: Vec<Retained<NSButton>>,
        pub programmer_base_buttons: Vec<Retained<NSButton>>,
        pub programmer_bit_buttons: Vec<Retained<NSButton>>,
        pub view_mode_menu_item: Option<Retained<NSMenuItem>>,
        pub appearance_menu_item: Option<Retained<NSMenuItem>>,
    }

    /// Calcola le quattro righe di testo per il display (X in basso, Y, Z, T sopra).
    ///
    /// Se il buffer non è vuoto, la riga X mostra il contenuto del buffer.
    /// Se il sollevamento è disabilitato (es. dopo ENTER o CLX), il valore digitato
    /// sostituirà la cima dello stack anziché impilarla; di conseguenza la vista
    /// dello stack viene spostata di un livello verso l'alto (Y = stack[len-2], ecc.),
    /// evitando di mostrare un livello duplicato prima che venga consolidato.
    #[must_use]
    pub fn compute_display_rows(
        engine: &Engine,
        buffer: &str,
        pending: PendingState,
    ) -> (String, String, String, String) {
        let stack = engine.stack();
        let len = stack.len();

        match pending {
            PendingState::Store => {
                let x = "STO _".to_string();
                let y = if len >= 1 {
                    engine.format_value(&stack[len - 1])
                } else {
                    String::new()
                };
                let z = if len >= 2 {
                    engine.format_value(&stack[len - 2])
                } else {
                    String::new()
                };
                let t = if len >= 3 {
                    engine.format_value(&stack[len - 3])
                } else {
                    String::new()
                };
                (x, y, z, t)
            }
            PendingState::StoreOp(op) => {
                let sym = match op {
                    Op::Add => "+",
                    Op::Sub => "-",
                    Op::Mul => "*",
                    Op::Div => "/",
                    _ => "+",
                };
                let x = format!("STO{sym} _");
                let y = if len >= 1 {
                    engine.format_value(&stack[len - 1])
                } else {
                    String::new()
                };
                let z = if len >= 2 {
                    engine.format_value(&stack[len - 2])
                } else {
                    String::new()
                };
                let t = if len >= 3 {
                    engine.format_value(&stack[len - 3])
                } else {
                    String::new()
                };
                (x, y, z, t)
            }
            PendingState::Recall => {
                let x = "RCL _".to_string();
                let y = if len >= 1 {
                    engine.format_value(&stack[len - 1])
                } else {
                    String::new()
                };
                let z = if len >= 2 {
                    engine.format_value(&stack[len - 2])
                } else {
                    String::new()
                };
                let t = if len >= 3 {
                    engine.format_value(&stack[len - 3])
                } else {
                    String::new()
                };
                (x, y, z, t)
            }
            PendingState::None => {
                if !buffer.is_empty() {
                    let x = buffer.to_string();
                    let (y, z, t) = if engine.lift_enabled() {
                        let y = if len >= 1 {
                            engine.format_value(&stack[len - 1])
                        } else {
                            String::new()
                        };
                        let z = if len >= 2 {
                            engine.format_value(&stack[len - 2])
                        } else {
                            String::new()
                        };
                        let t = if len >= 3 {
                            engine.format_value(&stack[len - 3])
                        } else {
                            String::new()
                        };
                        (y, z, t)
                    } else {
                        let y = if len >= 2 {
                            engine.format_value(&stack[len - 2])
                        } else {
                            String::new()
                        };
                        let z = if len >= 3 {
                            engine.format_value(&stack[len - 3])
                        } else {
                            String::new()
                        };
                        let t = if len >= 4 {
                            engine.format_value(&stack[len - 4])
                        } else {
                            String::new()
                        };
                        (y, z, t)
                    };
                    (x, y, z, t)
                } else {
                    let x = if len >= 1 {
                        engine.format_value(&stack[len - 1])
                    } else {
                        String::new()
                    };
                    let y = if len >= 2 {
                        engine.format_value(&stack[len - 2])
                    } else {
                        String::new()
                    };
                    let z = if len >= 3 {
                        engine.format_value(&stack[len - 3])
                    } else {
                        String::new()
                    };
                    let t = if len >= 4 {
                        engine.format_value(&stack[len - 4])
                    } else {
                        String::new()
                    };
                    (x, y, z, t)
                }
            }
        }
    }

    impl RpnController {
        /// Alloca e inizializza una nuova istanza di `RpnController`.
        pub fn new(
            display_rows: [Retained<NSTextField>; 4],
            initial_mode: ViewMode,
            initial_angle: AngleMode,
            initial_base: Base,
            initial_appearance: AppearanceMode,
            initial_style: DisplayStyle,
            mtm: MainThreadMarker,
        ) -> Retained<Self> {
            let [display_x, display_y, display_z, display_t] = display_rows;
            let mut engine = Engine::new();
            engine.set_angle_mode(initial_angle);
            engine.set_display_style(initial_style);
            if initial_mode == ViewMode::Programmer {
                engine.set_number_mode(NumberMode::Integer);
                engine.set_base(initial_base);
            }

            let display_rows_coords = initial_mode.display_rows();
            let label_font = NSFont::monospacedDigitSystemFontOfSize_weight(20.0, unsafe {
                objc2_app_kit::NSFontWeightRegular
            });
            let stack_font = NSFont::systemFontOfSize(11.0);
            let display_width = if initial_mode == ViewMode::Standard {
                DISPLAY_WIDTH_STANDARD
            } else {
                DISPLAY_WIDTH_SCIENTIFIC
            };

            let display_label_x = create_display_label(
                NSRect::new(
                    NSPoint::new(126.0, display_rows_coords[0]),
                    NSSize::new(32.0, 31.0),
                ),
                "X:",
                &label_font,
                mtm,
            );
            let display_label_y = create_display_label(
                NSRect::new(
                    NSPoint::new(20.0, display_rows_coords[1]),
                    NSSize::new(32.0, 31.0),
                ),
                "Y:",
                &label_font,
                mtm,
            );
            let display_label_z = create_display_label(
                NSRect::new(
                    NSPoint::new(20.0, display_rows_coords[2]),
                    NSSize::new(32.0, 31.0),
                ),
                "Z:",
                &label_font,
                mtm,
            );
            let display_label_t = create_display_label(
                NSRect::new(
                    NSPoint::new(20.0, display_rows_coords[3]),
                    NSSize::new(32.0, 31.0),
                ),
                "T:",
                &label_font,
                mtm,
            );
            let stack_label = create_stack_label(
                NSRect::new(
                    NSPoint::new(16.0, display_rows_coords[3] + 31.0 + 4.0),
                    NSSize::new(display_width, 18.0),
                ),
                &stack_font,
                mtm,
            );
            let format_indicator_label = create_format_label(
                NSRect::new(
                    NSPoint::new(16.0, display_rows_coords[3] + 31.0 + 4.0),
                    NSSize::new(display_width - 80.0, 18.0),
                ),
                &stack_font,
                mtm,
            );
            let indicator = initial_style.indicator_label().unwrap_or_default();
            format_indicator_label.setStringValue(&NSString::from_str(&indicator));
            format_indicator_label.setHidden(indicator.is_empty());

            let ivars = ControllerIvars {
                engine: RefCell::new(engine),
                buffer: RefCell::new(String::new()),
                pending: RefCell::new(PendingState::None),
                view_mode: RefCell::new(initial_mode),
                second_function: RefCell::new(false),
                display_x,
                display_y,
                display_z,
                display_t,
                display_label_x,
                display_label_y,
                display_label_z,
                display_label_t,
                stack_label,
                format_indicator_label,
                format_menu_items: RefCell::new(None),
                window: RefCell::new(None),
                toggle_button: RefCell::new(None),
                second_button: RefCell::new(None),
                angle_button: RefCell::new(None),
                scientific_buttons: RefCell::new(Vec::new()),
                keypad_buttons: RefCell::new(Vec::new()),
                capsule_buttons: RefCell::new(Vec::new()),
                separators: RefCell::new(Vec::new()),
                programmer_hex_buttons: RefCell::new(Vec::new()),
                programmer_bit_op_buttons: RefCell::new(Vec::new()),
                programmer_base_buttons: RefCell::new(Vec::new()),
                programmer_bit_buttons: RefCell::new(Vec::new()),
                view_mode_menu_item: RefCell::new(None),
                appearance_mode: RefCell::new(initial_appearance),
                appearance_menu_item: RefCell::new(None),
            };
            let this = Self::alloc(mtm).set_ivars(ivars);
            // SAFETY: La chiamata a `init` di `NSObject` è corretta e sicura.
            unsafe { msg_send![super(this), init] }
        }

        /// Restituisce le quattro etichette di riga nell'ordine dall'alto in basso: T:, Z:, Y:, X:.
        pub fn display_labels(&self) -> [&Retained<NSTextField>; 4] {
            [
                &self.ivars().display_label_t,
                &self.ivars().display_label_z,
                &self.ivars().display_label_y,
                &self.ivars().display_label_x,
            ]
        }

        /// Restituisce il campo `STACK: n` in alto a destra.
        pub fn stack_label(&self) -> &Retained<NSTextField> {
            &self.ivars().stack_label
        }

        /// Restituisce il campo indicatore del formato numerico (visibile quando non è Norm).
        pub fn format_indicator_label(&self) -> &Retained<NSTextField> {
            &self.ivars().format_indicator_label
        }

        /// Collega i riferimenti alle voci del menu Formato numerico.
        pub fn attach_format_menu(&self, items: FormatMenuItems) {
            *self.ivars().format_menu_items.borrow_mut() = Some(items);
            self.update_format_menu_items();
        }

        /// Aggiorna lo stato delle spunte (checkmark) sulle voci del menu Formato numerico.
        pub fn update_format_menu_items(&self) {
            let engine = self.ivars().engine.borrow();
            let style = engine.display_style();
            if let Some(ref items) = *self.ivars().format_menu_items.borrow() {
                items.norm.setState(if style.format == DisplayFormat::Norm {
                    NSControlStateValueOn
                } else {
                    NSControlStateValueOff
                });
                items.fix.setState(if style.format == DisplayFormat::Fix {
                    NSControlStateValueOn
                } else {
                    NSControlStateValueOff
                });
                items.sci.setState(if style.format == DisplayFormat::Sci {
                    NSControlStateValueOn
                } else {
                    NSControlStateValueOff
                });
                items.eng.setState(if style.format == DisplayFormat::Eng {
                    NSControlStateValueOn
                } else {
                    NSControlStateValueOff
                });

                for (d, item) in items.decimals.iter().enumerate() {
                    let is_sel = style.decimals == d as u8;
                    item.setState(if is_sel {
                        NSControlStateValueOn
                    } else {
                        NSControlStateValueOff
                    });
                }
            }
        }

        /// Imposta il formato numerico (Norm, Fix, Sci, Eng) e aggiorna UI e preferenze.
        pub fn select_format(&self, format: DisplayFormat) {
            let style = {
                let mut engine = self.ivars().engine.borrow_mut();
                engine.set_display_format(format);
                engine.display_style()
            };
            save_pref_display_style(style);
            self.update_format_menu_items();
            self.update_display();
        }

        /// Imposta il numero di decimali (0..=9) e aggiorna UI e preferenze.
        pub fn select_decimals(&self, decimals: u8) {
            let style = {
                let mut engine = self.ivars().engine.borrow_mut();
                engine.set_decimals(decimals);
                engine.display_style()
            };
            save_pref_display_style(style);
            self.update_format_menu_items();
            self.update_display();
        }

        pub fn select_format_norm(&self) {
            self.select_format(DisplayFormat::Norm);
        }

        pub fn select_format_fix(&self) {
            self.select_format(DisplayFormat::Fix);
        }

        pub fn select_format_sci(&self) {
            self.select_format(DisplayFormat::Sci);
        }

        pub fn select_format_eng(&self) {
            self.select_format(DisplayFormat::Eng);
        }

        pub fn convert_to_hms(&self) {
            self.handle_action("→HMS");
        }

        pub fn convert_to_h(&self) {
            self.handle_action("→H");
        }

        #[cfg_attr(not(test), allow(dead_code))]
        #[must_use]
        pub fn display_style(&self) -> DisplayStyle {
            self.ivars().engine.borrow().display_style()
        }

        /// Aggiorna il display usando lo stato attuale di engine, buffer e pending.
        pub fn update_display(&self) {
            let engine = self.ivars().engine.borrow();
            let buffer = self.ivars().buffer.borrow();
            let pending = *self.ivars().pending.borrow();
            self.update_display_with(&engine, &buffer, pending);
        }

        /// Modalità di visualizzazione corrente.
        #[must_use]
        pub fn view_mode(&self) -> ViewMode {
            *self.ivars().view_mode.borrow()
        }

        /// Modalità di aspetto corrente.
        #[cfg_attr(not(test), allow(dead_code))]
        #[must_use]
        pub fn appearance_mode(&self) -> AppearanceMode {
            *self.ivars().appearance_mode.borrow()
        }

        /// Collega i riferimenti alle viste gestite per il ridimensionamento dinamico.
        pub fn attach_views(&self, views: AttachedViews) {
            *self.ivars().window.borrow_mut() = views.window;
            *self.ivars().toggle_button.borrow_mut() = Some(views.toggle_button);
            *self.ivars().second_button.borrow_mut() = Some(views.second_button);
            *self.ivars().angle_button.borrow_mut() = Some(views.angle_button);
            *self.ivars().scientific_buttons.borrow_mut() = views.scientific_buttons;
            *self.ivars().keypad_buttons.borrow_mut() = views.keypad_buttons;
            *self.ivars().capsule_buttons.borrow_mut() = views.capsule_buttons;
            *self.ivars().separators.borrow_mut() = views.separators;
            *self.ivars().programmer_hex_buttons.borrow_mut() = views.programmer_hex_buttons;
            *self.ivars().programmer_bit_op_buttons.borrow_mut() = views.programmer_bit_op_buttons;
            *self.ivars().programmer_base_buttons.borrow_mut() = views.programmer_base_buttons;
            *self.ivars().programmer_bit_buttons.borrow_mut() = views.programmer_bit_buttons;
            *self.ivars().view_mode_menu_item.borrow_mut() = views.view_mode_menu_item;
            *self.ivars().appearance_menu_item.borrow_mut() = views.appearance_menu_item;
        }

        /// Commuta ciclicamente tra le tre viste: Base -> Scientifica -> Programmatore -> Base e salva la preferenza.
        fn toggle_view(&self) {
            let prev_mode = *self.ivars().view_mode.borrow();
            let new_mode = prev_mode.cycle();
            self.apply_view_mode(new_mode, true);
        }

        /// Applica la modalità della vista specificata riposizionando i widget, ridimensionando la finestra
        /// e aggiornando il motore. Se `save_pref` è true, memorizza la modalità su `NSUserDefaults`.
        fn apply_view_mode(&self, new_mode: ViewMode, save_pref: bool) {
            *self.ivars().view_mode.borrow_mut() = new_mode;

            // Se attivo, disarma il tasto 2º al cambio di vista
            if *self.ivars().second_function.borrow() {
                *self.ivars().second_function.borrow_mut() = false;
                if let Some(ref btn) = *self.ivars().second_button.borrow() {
                    btn.setState(NSControlStateValueOff);
                    update_second_button_appearance(btn, false);
                }
            }
            if new_mode == ViewMode::Scientific {
                self.update_scientific_titles(*self.ivars().second_function.borrow());
            }

            // Commuta anche il motore: entrando in programmatore engine.set_number_mode(Integer)
            // e engine.set_base(load_pref_programmer_base()); uscendo engine.set_number_mode(Real) e engine.set_base(Dec).
            {
                let mut engine = self.ivars().engine.borrow_mut();
                if new_mode == ViewMode::Programmer {
                    engine.set_number_mode(NumberMode::Integer);
                    let base = load_pref_programmer_base();
                    engine.set_base(base);
                } else {
                    engine.set_number_mode(NumberMode::Real);
                    engine.set_base(Base::Dec);
                }
            }

            if save_pref {
                save_pref_view_mode(new_mode);
            }

            let is_sci = new_mode.is_scientific();
            let is_prog = new_mode.is_programmer();

            // 1. Finestra: ridimensiona e conserva l'angolo in alto a sinistra
            if let Some(ref window) = *self.ivars().window.borrow() {
                let target_width = new_mode.window_width();
                let target_height = new_mode.window_height();
                let old_frame = window.frame();
                let top_left = NSPoint::new(
                    old_frame.origin.x,
                    old_frame.origin.y + old_frame.size.height,
                );
                window.setContentSize(NSSize::new(target_width, target_height));
                window.setFrameTopLeftPoint(top_left);
            }

            // 2. Mostra/nascondi i 12 tasti scientifici e posiziona il tasto 2º
            for btn in self.ivars().scientific_buttons.borrow().iter() {
                btn.setHidden(!is_sci);
            }
            if let Some(ref btn) = *self.ivars().second_button.borrow() {
                match new_mode {
                    ViewMode::Standard => {
                        btn.setHidden(false);
                        let spec = second_button_spec_for_mode(ViewMode::Standard);
                        btn.setFrame(NSRect::new(
                            NSPoint::new(spec.x, spec.y),
                            NSSize::new(spec.width, spec.height),
                        ));
                        btn.setToolTip(Some(&NSString::from_str(spec.tooltip)));
                    }
                    ViewMode::Scientific => {
                        btn.setHidden(false);
                        let spec = second_button_spec_for_mode(ViewMode::Scientific);
                        btn.setFrame(NSRect::new(
                            NSPoint::new(spec.x, spec.y),
                            NSSize::new(spec.width, spec.height),
                        ));
                        btn.setToolTip(Some(&NSString::from_str(spec.tooltip)));
                    }
                    ViewMode::Programmer => {
                        btn.setHidden(true);
                    }
                }
            }
            self.update_backspace_title(*self.ivars().second_function.borrow());
            self.update_digit1_title(*self.ivars().second_function.borrow());
            self.update_digit2_title(*self.ivars().second_function.borrow());

            // 3. Sposta i 20/25 tasti del tastierino
            let is_std = new_mode == ViewMode::Standard;
            let keypad_cols = if is_std {
                KEYPAD_COLS_STANDARD
            } else {
                [
                    KEYPAD_COLS_SCIENTIFIC[2],
                    KEYPAD_COLS_SCIENTIFIC[3],
                    KEYPAD_COLS_SCIENTIFIC[4],
                    KEYPAD_COLS_SCIENTIFIC[5],
                    0.0,
                ]
            };
            let keypad_btns = self.ivars().keypad_buttons.borrow();
            for (idx, btn) in keypad_btns.iter().enumerate() {
                if idx < 20 {
                    let col = idx % 4;
                    let row = idx / 4;
                    let y = 16.0 + row as f64 * 84.0;
                    let x = keypad_cols[col];
                    btn.setFrame(NSRect::new(NSPoint::new(x, y), NSSize::new(76.0, 76.0)));
                    btn.setHidden(false);
                } else if idx >= 20 {
                    btn.setHidden(!is_std);
                    let y = match idx {
                        MOD_BUTTON_INDEX => 16.0,
                        NPR_BUTTON_INDEX => 100.0,
                        NCR_BUTTON_INDEX => 184.0,
                        EE_BUTTON_INDEX => 268.0,
                        DPCT_BUTTON_INDEX => 352.0,
                        _ => 0.0,
                    };
                    btn.setFrame(NSRect::new(
                        NSPoint::new(KEYPAD_COLS_STANDARD[4], y),
                        NSSize::new(76.0, 76.0),
                    ));
                }
            }

            // 4. Sposta le 5 capsule
            let capsule_x_start = if is_std { 16.0 } else { 184.0 };
            let capsule_y = new_mode.capsule_y();
            let capsule_btns = self.ivars().capsule_buttons.borrow();
            for (idx, btn) in capsule_btns.iter().enumerate() {
                let x = capsule_x_start + idx as f64 * (CAPSULE_WIDTH + 8.0);
                btn.setFrame(NSRect::new(
                    NSPoint::new(x, capsule_y),
                    NSSize::new(CAPSULE_WIDTH, CAPSULE_HEIGHT),
                ));
            }

            // 5. Sposta e aggiorna il pulsante di commutazione
            let toggle_spec = toggle_button_spec(new_mode);
            if let Some(ref toggle_btn) = *self.ivars().toggle_button.borrow() {
                toggle_btn.setFrame(NSRect::new(
                    NSPoint::new(toggle_spec.x, toggle_spec.y),
                    NSSize::new(toggle_spec.width, toggle_spec.height),
                ));
                toggle_btn.setTitle(&NSString::from_str(toggle_spec.title));
                toggle_btn.setToolTip(Some(&NSString::from_str(toggle_spec.tooltip)));
            }

            // 6. Ridimensiona e posiziona display e separatori
            let display_width = if new_mode == ViewMode::Standard {
                DISPLAY_WIDTH_STANDARD
            } else {
                DISPLAY_WIDTH_SCIENTIFIC
            };
            let display_base_y = new_mode.display_base_y();
            let display_rows = new_mode.display_rows();
            self.ivars().display_x.setFrame(NSRect::new(
                NSPoint::new(16.0, display_rows[0]),
                NSSize::new(display_width, 31.0),
            ));
            self.ivars().display_y.setFrame(NSRect::new(
                NSPoint::new(16.0, display_rows[1]),
                NSSize::new(display_width, 31.0),
            ));
            self.ivars().display_z.setFrame(NSRect::new(
                NSPoint::new(16.0, display_rows[2]),
                NSSize::new(display_width, 31.0),
            ));
            self.ivars().display_t.setFrame(NSRect::new(
                NSPoint::new(16.0, display_rows[3]),
                NSSize::new(display_width, 31.0),
            ));

            self.ivars().display_label_x.setFrame(NSRect::new(
                NSPoint::new(126.0, display_rows[0]),
                NSSize::new(32.0, 31.0),
            ));
            self.ivars().display_label_y.setFrame(NSRect::new(
                NSPoint::new(20.0, display_rows[1]),
                NSSize::new(32.0, 31.0),
            ));
            self.ivars().display_label_z.setFrame(NSRect::new(
                NSPoint::new(20.0, display_rows[2]),
                NSSize::new(32.0, 31.0),
            ));
            self.ivars().display_label_t.setFrame(NSRect::new(
                NSPoint::new(20.0, display_rows[3]),
                NSSize::new(32.0, 31.0),
            ));
            self.ivars().stack_label.setFrame(NSRect::new(
                NSPoint::new(16.0, display_rows[3] + 31.0 + 4.0),
                NSSize::new(display_width, 18.0),
            ));
            self.ivars().format_indicator_label.setFrame(NSRect::new(
                NSPoint::new(16.0, display_rows[3] + 31.0 + 4.0),
                NSSize::new(display_width - 80.0, 18.0),
            ));

            for (idx, sep) in self.ivars().separators.borrow().iter().enumerate() {
                let sep_y = display_base_y + (idx + 1) as f64 * 31.0;
                sep.setFrame(NSRect::new(
                    NSPoint::new(16.0, sep_y),
                    NSSize::new(display_width, 1.0),
                ));
            }

            // 7. Mostra/nascondi angle button (nascosto in Programmer)
            if let Some(ref btn) = *self.ivars().angle_button.borrow() {
                btn.setHidden(is_prog);
                btn.setFrame(NSRect::new(
                    NSPoint::new(ANGLE_BUTTON_X, display_base_y + 4.0),
                    NSSize::new(ANGLE_BUTTON_WIDTH, ANGLE_BUTTON_HEIGHT),
                ));
            }

            // 8. Mostra/nascondi i widget specifici di Programmer
            for btn in self.ivars().programmer_hex_buttons.borrow().iter() {
                btn.setHidden(!is_prog);
            }
            for btn in self.ivars().programmer_bit_op_buttons.borrow().iter() {
                btn.setHidden(!is_prog);
            }
            for btn in self.ivars().programmer_base_buttons.borrow().iter() {
                btn.setHidden(!is_prog);
            }
            for btn in self.ivars().programmer_bit_buttons.borrow().iter() {
                btn.setHidden(!is_prog);
            }

            // 9. Aggiorna voce di menu
            if let Some(ref menu_item) = *self.ivars().view_mode_menu_item.borrow() {
                let title = match new_mode {
                    ViewMode::Standard => "Tastierino scientifico",
                    ViewMode::Scientific => "Tastierino programmatore",
                    ViewMode::Programmer => "Tastierino standard",
                };
                menu_item.setTitle(&NSString::from_str(title));
            }

            let engine = self.ivars().engine.borrow();
            let buffer = self.ivars().buffer.borrow();
            let pending = *self.ivars().pending.borrow();
            self.update_display_with(&engine, &buffer, pending);
        }

        /// Alias per toggle_view per compatibilità con il responder chain.
        fn toggle_scientific(&self) {
            self.toggle_view();
        }

        /// Gestione click su un tasto base (HEX, DEC, OCT, BIN).
        fn handle_base_action(&self, base_name: &str) {
            let mut engine = self.ivars().engine.borrow_mut();
            let base = match base_name {
                "HEX" => Base::Hex,
                "DEC" => Base::Dec,
                "OCT" => Base::Oct,
                "BIN" => Base::Bin,
                _ => return,
            };
            engine.set_base(base);
            save_pref_programmer_base(base);
            let buffer = self.ivars().buffer.borrow();
            let pending = *self.ivars().pending.borrow();
            self.update_display_with(&engine, &buffer, pending);
        }

        /// Gestione click su uno dei 64 bit: se cima è intero, inverte il bit. Se non intero, ignora.
        fn handle_bit_click(&self, bit: u8) {
            let mut engine = self.ivars().engine.borrow_mut();
            if let Some(Value::Int(_)) = engine.top() {
                if let Err(err) = engine.apply_command(Command::ToggleBit(bit)) {
                    eprintln!("rpn: {err}");
                }
                let buffer = self.ivars().buffer.borrow();
                let pending = *self.ivars().pending.borrow();
                self.update_display_with(&engine, &buffer, pending);
            }
        }

        /// Aggiorna l'enfasi visiva delle due etichette nei 12 tasti scientifici.
        fn update_scientific_titles(&self, is_second: bool) {
            let sci_btns = self.ivars().scientific_buttons.borrow();
            for (idx, btn) in sci_btns.iter().enumerate() {
                if idx < SCI_SLOTS.len() {
                    let slot = &SCI_SLOTS[idx];
                    let eff = btn.effectiveAppearance();
                    let attr_title = make_scientific_attributed_title_for_appearance(
                        slot.level2_title,
                        slot.level1_title,
                        is_second,
                        &eff,
                    );
                    btn.setAttributedTitle(&attr_title);
                }
            }
        }

        /// Aggiorna l'enfasi visiva delle due etichette del tasto ⌫ / CLX.
        fn update_backspace_title(&self, is_second: bool) {
            let keypad = self.ivars().keypad_buttons.borrow();
            if keypad.len() > BACKSPACE_BUTTON_INDEX {
                let btn = &keypad[BACKSPACE_BUTTON_INDEX];
                let eff = btn.effectiveAppearance();
                let attr_title =
                    make_scientific_attributed_title_for_appearance("CLX", "⌫", is_second, &eff);
                btn.setAttributedTitle(&attr_title);
            }
        }

        /// Aggiorna l'enfasi visiva delle due etichette del tasto 1 / π.
        fn update_digit1_title(&self, is_second: bool) {
            let keypad = self.ivars().keypad_buttons.borrow();
            if keypad.len() > DIGIT_1_BUTTON_INDEX {
                let btn = &keypad[DIGIT_1_BUTTON_INDEX];
                let eff = btn.effectiveAppearance();
                let attr_title =
                    make_scientific_attributed_title_for_appearance("π", "1", is_second, &eff);
                btn.setAttributedTitle(&attr_title);
            }
        }

        /// Aggiorna l'enfasi visiva delle due etichette del tasto 2 / e.
        fn update_digit2_title(&self, is_second: bool) {
            let keypad = self.ivars().keypad_buttons.borrow();
            if keypad.len() > DIGIT_2_BUTTON_INDEX {
                let btn = &keypad[DIGIT_2_BUTTON_INDEX];
                let eff = btn.effectiveAppearance();
                let attr_title =
                    make_scientific_attributed_title_for_appearance("e", "2", is_second, &eff);
                btn.setAttributedTitle(&attr_title);
            }
        }

        /// Commuta ciclicamente tra le tre modalità di aspetto: Sistema -> Chiaro -> Scuro -> Sistema,
        /// applica l'aspetto all'applicazione, aggiorna la voce di menu e salva la preferenza.
        pub fn toggle_appearance(&self) {
            let prev_mode = *self.ivars().appearance_mode.borrow();
            let new_mode = prev_mode.cycle();
            *self.ivars().appearance_mode.borrow_mut() = new_mode;
            save_pref_appearance(new_mode);

            let mtm = unsafe { objc2_foundation::MainThreadMarker::new_unchecked() };
            let app = NSApplication::sharedApplication(mtm);
            apply_appearance(&app, new_mode);

            if let Some(item) = self.ivars().appearance_menu_item.borrow().as_ref() {
                item.setTitle(&NSString::from_str(new_mode.menu_title()));
            }

            let is_second = *self.ivars().second_function.borrow();
            if let Some(second_btn) = self.ivars().second_button.borrow().as_ref() {
                update_second_button_appearance(second_btn, is_second);
            }

            self.update_scientific_titles(is_second);
            self.update_backspace_title(is_second);
            self.update_digit1_title(is_second);
            self.update_digit2_title(is_second);

            if let Some(cv) = self
                .ivars()
                .window
                .borrow()
                .as_ref()
                .and_then(|w| w.contentView())
            {
                cv.setNeedsDisplay(true);
            }
        }

        /// Commuta lo stato del tasto 2º e scambia l'enfasi delle due etichette dei 12 tasti scientifici.
        fn toggle_second_function(&self) {
            let new_state = !*self.ivars().second_function.borrow();
            *self.ivars().second_function.borrow_mut() = new_state;

            // Aggiorna lo stato di pressione e l'aspetto cromatico del tasto 2º
            if let Some(ref btn) = *self.ivars().second_button.borrow() {
                let state_val = if new_state {
                    NSControlStateValueOn
                } else {
                    NSControlStateValueOff
                };
                btn.setState(state_val);
                update_second_button_appearance(btn, new_state);
            }

            // Aggiorna l'enfasi visiva (colore e peso) delle due etichette nei 12 tasti scientifici e nei tasti base bivalenti
            self.update_scientific_titles(new_state);
            self.update_backspace_title(new_state);
            self.update_digit1_title(new_state);
            self.update_digit2_title(new_state);
        }

        /// Commuta ciclicamente tra Deg, Rad e Grad nel motore, memorizza la scelta e aggiorna l'etichetta del tasto.
        fn toggle_angle_mode(&self) {
            let next_mode = {
                let mut engine = self.ivars().engine.borrow_mut();
                let current = engine.angle_mode();
                let next = match current {
                    AngleMode::Deg => AngleMode::Rad,
                    AngleMode::Rad => AngleMode::Grad,
                    AngleMode::Grad => AngleMode::Deg,
                };
                engine.set_angle_mode(next);
                next
            };
            save_pref_angle_mode(next_mode);
            self.update_angle_button_display(next_mode);
        }

        /// Aggiorna titolo e tooltip del tasto del commutatore gradi/radianti/gradi centesimali.
        fn update_angle_button_display(&self, mode: AngleMode) {
            let spec = angle_button_spec(mode);
            if let Some(ref btn) = *self.ivars().angle_button.borrow() {
                btn.setTitle(&NSString::from_str(spec.title));
                btn.setToolTip(Some(&NSString::from_str(spec.tooltip)));
            }
        }

        /// Aggiorna il testo delle 4 righe del display (X in basso, Y, Z, T sopra) e i widget della vista programmatore.
        fn update_display_with(&self, engine: &Engine, buffer: &str, pending: PendingState) {
            self.update_angle_button_display(engine.angle_mode());

            let base = engine.base();
            let (text_x, text_y, text_z, text_t) = compute_display_rows(engine, buffer, pending);

            self.ivars()
                .display_x
                .setStringValue(&NSString::from_str(&text_x));
            self.ivars()
                .display_y
                .setStringValue(&NSString::from_str(&text_y));
            self.ivars()
                .display_z
                .setStringValue(&NSString::from_str(&text_z));
            self.ivars()
                .display_t
                .setStringValue(&NSString::from_str(&text_t));

            let count = engine.stack().len();
            self.ivars()
                .stack_label
                .setStringValue(&NSString::from_str(&format!("STACK: {count}")));

            let indicator = engine.display_style().indicator_label().unwrap_or_default();
            self.ivars()
                .format_indicator_label
                .setStringValue(&NSString::from_str(&indicator));
            self.ivars()
                .format_indicator_label
                .setHidden(indicator.is_empty());

            // Aggiorna evidenziazione dei 4 tasti delle basi
            let orange_color = NSColor::systemOrangeColor();
            let base_buttons = self.ivars().programmer_base_buttons.borrow();
            for btn in base_buttons.iter() {
                let title = btn.title().to_string();
                let is_active = matches!(
                    (title.as_str(), base),
                    ("HEX", Base::Hex)
                        | ("DEC", Base::Dec)
                        | ("OCT", Base::Oct)
                        | ("BIN", Base::Bin)
                );
                btn.setContentTintColor(if is_active { Some(&orange_color) } else { None });
            }

            // Aggiorna i 64 bit della parola (MSB 63 a LSB 0)
            let bit_buttons = self.ivars().programmer_bit_buttons.borrow();
            let int_val_opt = match engine.top() {
                Some(Value::Int(i)) => Some(i as u64),
                _ => None,
            };
            for btn in bit_buttons.iter() {
                let bit = btn.tag() as u8;
                let is_one = if let Some(val) = int_val_opt {
                    (val >> bit) & 1 == 1
                } else {
                    false
                };
                if is_one {
                    btn.setTitle(ns_string!("1"));
                    btn.setContentTintColor(Some(&orange_color));
                } else {
                    btn.setTitle(ns_string!("0"));
                    btn.setContentTintColor(None);
                }
            }
        }

        /// Testo attualmente mostrato sul display nella riga X (per l'azione di copia negli appunti).
        pub(crate) fn current_display_text(&self) -> String {
            let pending = *self.ivars().pending.borrow();
            let engine = self.ivars().engine.borrow();
            let buffer = self.ivars().buffer.borrow();
            let (x, _, _, _) = compute_display_rows(&engine, &buffer, pending);
            x
        }

        /// Se il buffer contiene cifre, lo valuta e lo impila nell'engine azzerando il buffer.
        fn push_number(engine: &mut Engine, buffer: &mut String) {
            if !buffer.is_empty() {
                let normalized = buffer.replace(',', ".");
                if let Err(err) = engine.eval_line(&normalized) {
                    eprintln!("rpn: {err}");
                }
                buffer.clear();
            }
        }

        /// Gestione centralizzata dell'input (condivisa tra tastierino a video e tastiera fisica).
        pub(crate) fn handle_action(&self, action: &str) {
            let mut pending = self.ivars().pending.borrow_mut();
            let mut engine = self.ivars().engine.borrow_mut();
            let mut buffer = self.ivars().buffer.borrow_mut();

            // 1. Se siamo in attesa (STO o RCL), il tasto successivo viene gestito dalla macchina a stati.
            if let Some((outcome, next_state)) = pending.handle_key(action) {
                *pending = next_state;
                match outcome {
                    PendingOutcome::Execute(cmd) => {
                        if let Err(err) = engine.apply_command(cmd) {
                            eprintln!("rpn: {err}");
                        }
                    }
                    PendingOutcome::CancelAndClear => {
                        engine.clear();
                        buffer.clear();
                    }
                    PendingOutcome::CancelAndIgnore => {
                        // Qualsiasi altro tasto durante l'attesa annulla l'attesa e viene ignorato.
                    }
                    PendingOutcome::Continue => {
                        // Transizione a uno stato di attesa intermedio (es. STO -> STO+).
                    }
                }
                self.update_display_with(&engine, &buffer, *pending);
                return;
            }

            // 2. Azioni standard a riposo (nessuna attesa)
            match action {
                "1" => {
                    let is_second = *self.ivars().second_function.borrow();
                    if is_second {
                        Self::push_number(&mut engine, &mut buffer);
                        if let Err(err) = engine.apply(Op::Pi) {
                            eprintln!("rpn: {err}");
                        }
                    } else {
                        buffer.push('1');
                    }
                }
                "2" => {
                    let is_second = *self.ivars().second_function.borrow();
                    if is_second {
                        Self::push_number(&mut engine, &mut buffer);
                        if let Err(err) = engine.apply(Op::E) {
                            eprintln!("rpn: {err}");
                        }
                    } else {
                        buffer.push('2');
                    }
                }
                "0" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "A" | "B" | "D" | "E" | "F"
                | "," | "." => {
                    buffer.push_str(action);
                }
                "C_hex" => {
                    buffer.push('C');
                }
                "enter" | "Enter" | "ENTER↑" => {
                    Self::push_number(&mut engine, &mut buffer);
                    if let Err(err) = engine.apply(Op::Enter) {
                        eprintln!("rpn: {err}");
                    }
                }
                "C" => {
                    engine.clear();
                    buffer.clear();
                }
                "⌫" | "Backspace" => {
                    let is_second = *self.ivars().second_function.borrow();
                    if is_second {
                        buffer.clear();
                        if let Err(err) = engine.apply(Op::ClearX) {
                            eprintln!("rpn: {err}");
                        }
                    } else if !buffer.is_empty() {
                        buffer.pop();
                    } else if let Err(err) = engine.apply(Op::ClearX) {
                        eprintln!("rpn: {err}");
                    }
                }
                "CLX" | "clx" | "CLx" => {
                    buffer.clear();
                    if let Err(err) = engine.apply(Op::ClearX) {
                        eprintln!("rpn: {err}");
                    }
                }
                "STO" => {
                    Self::push_number(&mut engine, &mut buffer);
                    *pending = PendingState::Store;
                }
                "RCL" => {
                    Self::push_number(&mut engine, &mut buffer);
                    *pending = PendingState::Recall;
                }
                "2º" => {
                    self.toggle_second_function();
                }
                "deg_rad_toggle" | "Deg" | "Rad" | "Grad" => {
                    self.toggle_angle_mode();
                }
                _ => {
                    if let Some(op) = action_to_op(action) {
                        Self::push_number(&mut engine, &mut buffer);
                        if let Err(err) = engine.apply(op) {
                            eprintln!("rpn: {err}");
                        }
                    } else {
                        eprintln!("rpn: tasto non riconosciuto: '{action}'");
                    }
                }
            }

            self.update_display_with(&engine, &buffer, *pending);
        }

        /// Chiamata quando un tasto premuto non è mappato; se in attesa (STO/RCL), annulla l'attesa.
        fn handle_unmapped_key(&self) {
            let mut pending = self.ivars().pending.borrow_mut();
            if *pending != PendingState::None {
                *pending = PendingState::None;
                let engine = self.ivars().engine.borrow();
                let buffer = self.ivars().buffer.borrow();
                self.update_display_with(&engine, &buffer, *pending);
            }
        }

        /// Gestione incolla: passa la stringa al motore con `eval_line`.
        /// Se il motore la rifiuta, stampa su stderr e non cambia niente.
        fn paste_line(&self, text: &str) {
            let mut engine = self.ivars().engine.borrow_mut();
            let mut pending = self.ivars().pending.borrow_mut();
            *pending = PendingState::None;
            if let Err(err) = engine.eval_line(text) {
                eprintln!("rpn: {err}");
                return;
            }
            let mut buffer = self.ivars().buffer.borrow_mut();
            buffer.clear();
            self.update_display_with(&engine, &buffer, *pending);
        }

        /// Annulla l'ultima operazione effettuata nel motore.
        /// Se la storia è vuota, scrive "niente da annullare" su stderr.
        fn undo(&self) {
            let mut engine = self.ivars().engine.borrow_mut();
            let mut buffer = self.ivars().buffer.borrow_mut();
            let mut pending = self.ivars().pending.borrow_mut();
            *pending = PendingState::None;
            buffer.clear();
            if !engine.undo() {
                eprintln!("niente da annullare");
            }
            self.update_display_with(&engine, &buffer, *pending);
        }
    }

    /// Mappa le scorciatoie con il modificatore `⌥` (Option + lettera o cifra).
    #[must_use]
    pub fn option_key_to_action(key: &str) -> Option<&'static str> {
        match key {
            // Funzioni scientifiche Livello 1 (12)
            "u" | "U" => Some("x²"),
            "3" => Some("x³"),
            "w" | "W" => Some("xʸ"),
            "d" | "D" => Some("10ˣ"),
            "x" | "X" => Some("eˣ"),
            "s" | "S" => Some("sin"),
            "c" | "C" => Some("cos"),
            "t" | "T" => Some("tan"),
            "h" | "H" => Some("sinh"),
            "o" | "O" => Some("cosh"),
            "z" | "Z" => Some("tanh"),
            "i" | "I" => Some("1/x"),
            // Funzioni scientifiche Livello 2 (12)
            "q" | "Q" => Some("√x"),
            "b" | "B" => Some("∛x"),
            "y" | "Y" => Some("ʸ√x"),
            "g" | "G" => Some("log"),
            "l" | "L" => Some("ln"),
            "j" | "J" => Some("sin⁻¹"),
            "k" | "K" => Some("cos⁻¹"),
            "v" | "V" => Some("tan⁻¹"),
            "4" => Some("sinh⁻¹"),
            "5" => Some("cosh⁻¹"),
            "6" => Some("tanh⁻¹"),
            "f" | "F" => Some("x!"),
            // Costanti e notazione (seconda funzione di 1 e 2, tasto EE)
            "p" | "P" => Some("π"),
            "e" | "E" => Some("e"),
            "n" | "N" => Some("EE"),
            // Comandi registri di memoria
            "m" | "M" => Some("STO"),
            "r" | "R" => Some("RCL"),
            // Tasto seconda funzione (2º)
            "2" => Some("2º"),
            // Commutatore angolare gradi/radianti
            "a" | "A" => Some("deg_rad_toggle"),
            // Variazione percentuale (tasto Δ%, quinta colonna)
            "%" => Some("Δ%"),
            _ => None,
        }
    }

    /// Mappa l'input da tastiera (NSEvent::charactersIgnoringModifiers) nell'azione corrispondente.
    #[must_use]
    pub fn key_to_action(key: &str) -> Option<&'static str> {
        match key {
            "0" => Some("0"),
            "1" => Some("1"),
            "2" => Some("2"),
            "3" => Some("3"),
            "4" => Some("4"),
            "5" => Some("5"),
            "6" => Some("6"),
            "7" => Some("7"),
            "8" => Some("8"),
            "9" => Some("9"),
            "," => Some(","),
            "." => Some("."),
            "\r" | "\n" | "\u{3}" => Some("enter"),
            "+" => Some("+"),
            "-" => Some("−"),
            "*" => Some("×"),
            "/" => Some("÷"),
            "%" => Some("%"),
            "&" => Some("AND"),
            "|" => Some("OR"),
            "^" => Some("XOR"),
            "~" => Some("NOT"),
            "\u{1b}" => Some("C"),
            "\u{8}" | "\u{7f}" => Some("⌫"),
            "n" => Some("+/−"),
            "x" => Some("x↔y"),
            "l" | "L" => Some("LSTx"),
            "D" => Some("drop"),
            "r" => Some("R↓"),
            "R" => Some("R↑"),
            "m" | "M" => Some("MOD"),
            "C" => Some("nCr"),
            "P" => Some("nPr"),
            _ => None,
        }
    }

    /// Variabili d'istanza (ivars) della classe Objective-C `RpnKeyView`.
    struct KeyIvars {
        controller: Retained<RpnController>,
    }

    define_class!(
        // SAFETY:
        // - `NSView` non impone requisiti di sottoclasse non rispettati.
        // - `RpnKeyView` non implementa `Drop`.
        #[unsafe(super(NSView))]
        #[thread_kind = MainThreadOnly]
        #[name = "RpnKeyView"]
        #[ivars = KeyIvars]
        struct RpnKeyView;

        // SAFETY: `NSObjectProtocol` non ha requisiti di sicurezza particolari.
        unsafe impl NSObjectProtocol for RpnKeyView {}

        impl RpnKeyView {
            #[unsafe(method(acceptsFirstResponder))]
            fn accepts_first_responder(&self) -> bool {
                true
            }

            #[unsafe(method(keyDown:))]
            fn key_down(&self, event: &NSEvent) {
                let flags = event.modifierFlags();

                // ⌘K commuta ciclicamente la vista, ⌘⇧T commuta l'aspetto se non intercettati prima dal menu
                if flags.contains(NSEventModifierFlags::Command) {
                    if flags.contains(NSEventModifierFlags::Shift)
                        && event
                            .charactersIgnoringModifiers()
                            .is_some_and(|chars| chars.to_string().eq_ignore_ascii_case("t"))
                    {
                        self.ivars().controller.toggle_appearance();
                        return;
                    }

                    if event
                        .charactersIgnoringModifiers()
                        .is_some_and(|chars| chars.to_string().eq_ignore_ascii_case("k"))
                    {
                        self.ivars().controller.toggle_view();
                        return;
                    }
                    // Le altre scorciatoie Command (⌘Z, ⌘C, ⌘V) passano dal menu AppKit.
                    return;
                }

                if flags.contains(NSEventModifierFlags::Control) {
                    return;
                }

                // Scorciatoie con Option (scientifico e registri): charactersIgnoringModifiers ignora Option
                if flags.contains(NSEventModifierFlags::Option) {
                    if let Some(chars) = event.charactersIgnoringModifiers() {
                        let s = chars.to_string();
                        if let Some(action) = option_key_to_action(&s) {
                            self.ivars().controller.handle_action(action);
                        } else {
                            // Se in attesa (STO/RCL), qualsiasi tasto non mappato annulla l'attesa
                            self.ivars().controller.handle_unmapped_key();
                        }
                    }
                    return;
                }

                // Tasti piani e con Shift
                if let Some(chars) = event.charactersIgnoringModifiers() {
                    let s = chars.to_string();
                    if self.ivars().controller.view_mode() == ViewMode::Programmer {
                        match s.as_str() {
                            "a" | "A" => {
                                self.ivars().controller.handle_action("A");
                                return;
                            }
                            "b" | "B" => {
                                self.ivars().controller.handle_action("B");
                                return;
                            }
                            "c" | "C" => {
                                self.ivars().controller.handle_action("C_hex");
                                return;
                            }
                            "d" | "D" => {
                                self.ivars().controller.handle_action("D");
                                return;
                            }
                            "e" | "E" => {
                                self.ivars().controller.handle_action("E");
                                return;
                            }
                            "f" | "F" => {
                                self.ivars().controller.handle_action("F");
                                return;
                            }
                            _ => {}
                        }
                    }
                    if let Some(action) = key_to_action(&s) {
                        self.ivars().controller.handle_action(action);
                    } else {
                        // Se in attesa (STO/RCL), qualsiasi tasto non mappato annulla l'attesa
                        self.ivars().controller.handle_unmapped_key();
                    }
                }
            }

            #[unsafe(method(copy:))]
            fn copy_action(&self, _sender: Option<&AnyObject>) {
                let text = self.ivars().controller.current_display_text();
                let pboard = NSPasteboard::generalPasteboard();
                pboard.clearContents();
                let ns_text = NSString::from_str(&text);
                pboard.setString_forType(&ns_text, unsafe { NSPasteboardTypeString });
            }

            #[unsafe(method(undo:))]
            fn undo_action(&self, _sender: Option<&AnyObject>) {
                self.ivars().controller.undo();
            }

            #[unsafe(method(paste:))]
            fn paste_action(&self, _sender: Option<&AnyObject>) {
                let pboard = NSPasteboard::generalPasteboard();
                if let Some(ns_str) = pboard.stringForType(unsafe { NSPasteboardTypeString }) {
                    let text = ns_str.to_string();
                    self.ivars().controller.paste_line(&text);
                }
            }

            #[unsafe(method(toggleScientific:))]
            fn toggle_scientific_action(&self, _sender: Option<&AnyObject>) {
                self.ivars().controller.toggle_scientific();
            }

            #[unsafe(method(toggleSecondFunction:))]
            fn toggle_second_function_action(&self, _sender: Option<&AnyObject>) {
                self.ivars().controller.toggle_second_function();
            }

            #[unsafe(method(toggleAngleMode:))]
            fn toggle_angle_mode_action(&self, _sender: Option<&AnyObject>) {
                self.ivars().controller.toggle_angle_mode();
            }

            #[unsafe(method(toggleAppearance:))]
            fn toggle_appearance_action(&self, _sender: Option<&AnyObject>) {
                self.ivars().controller.toggle_appearance();
            }

            #[unsafe(method(selectFormatNorm:))]
            fn select_format_norm_action(&self, _sender: Option<&AnyObject>) {
                self.ivars().controller.select_format_norm();
            }

            #[unsafe(method(selectFormatFix:))]
            fn select_format_fix_action(&self, _sender: Option<&AnyObject>) {
                self.ivars().controller.select_format_fix();
            }

            #[unsafe(method(selectFormatSci:))]
            fn select_format_sci_action(&self, _sender: Option<&AnyObject>) {
                self.ivars().controller.select_format_sci();
            }

            #[unsafe(method(selectFormatEng:))]
            fn select_format_eng_action(&self, _sender: Option<&AnyObject>) {
                self.ivars().controller.select_format_eng();
            }

            #[unsafe(method(selectDecimals:))]
            fn select_decimals_action(&self, sender: Option<&AnyObject>) {
                if let Some(obj) = sender {
                    let tag: isize = unsafe { msg_send![obj, tag] };
                    let d = (tag.max(0) as usize).min(9) as u8;
                    self.ivars().controller.select_decimals(d);
                }
            }
        }
    );

    impl RpnKeyView {
        /// Alloca e inizializza una nuova istanza di `RpnKeyView`.
        fn new(
            frame: NSRect,
            controller: Retained<RpnController>,
            mtm: MainThreadMarker,
        ) -> Retained<Self> {
            let ivars = KeyIvars { controller };
            let this = Self::alloc(mtm).set_ivars(ivars);
            // SAFETY: Inizializza `NSView` con il frame specificato.
            unsafe { msg_send![super(this), initWithFrame: frame] }
        }
    }

    /// Crea un campo `NSTextField` non editabile per una singola riga del display.
    pub fn create_display_row(
        frame: NSRect,
        font: &NSFont,
        mtm: MainThreadMarker,
    ) -> Retained<NSTextField> {
        let field = NSTextField::initWithFrame(NSTextField::alloc(mtm), frame);
        field.setEditable(false);
        field.setBezeled(false);
        field.setBordered(false);
        field.setDrawsBackground(false);
        field.setAlignment(NSTextAlignment::Right);
        field.setTextColor(Some(&NSColor::textColor()));
        field.setFont(Some(font));
        field.setStringValue(ns_string!(""));
        field
    }

    /// Crea un campo `NSTextField` per l'etichetta identificativa di riga (T:, Z:, Y:, X:).
    pub fn create_display_label(
        frame: NSRect,
        text: &str,
        font: &NSFont,
        mtm: MainThreadMarker,
    ) -> Retained<NSTextField> {
        let field = NSTextField::initWithFrame(NSTextField::alloc(mtm), frame);
        field.setEditable(false);
        field.setBezeled(false);
        field.setBordered(false);
        field.setDrawsBackground(false);
        field.setAlignment(NSTextAlignment::Left);
        field.setTextColor(Some(&NSColor::secondaryLabelColor()));
        field.setFont(Some(font));
        field.setStringValue(&NSString::from_str(text));
        field
    }

    /// Crea un campo `NSTextField` in alto a destra per il contatore dello stack (`STACK: n`).
    pub fn create_stack_label(
        frame: NSRect,
        font: &NSFont,
        mtm: MainThreadMarker,
    ) -> Retained<NSTextField> {
        let field = NSTextField::initWithFrame(NSTextField::alloc(mtm), frame);
        field.setEditable(false);
        field.setBezeled(false);
        field.setBordered(false);
        field.setDrawsBackground(false);
        field.setAlignment(NSTextAlignment::Right);
        field.setTextColor(Some(&NSColor::secondaryLabelColor()));
        field.setFont(Some(font));
        field.setStringValue(ns_string!("STACK: 0"));
        field
    }

    /// Crea un campo `NSTextField` in alto a destra per l'indicatore di formato (es. `FIX 2`).
    pub fn create_format_label(
        frame: NSRect,
        font: &NSFont,
        mtm: MainThreadMarker,
    ) -> Retained<NSTextField> {
        let field = NSTextField::initWithFrame(NSTextField::alloc(mtm), frame);
        field.setEditable(false);
        field.setBezeled(false);
        field.setBordered(false);
        field.setDrawsBackground(false);
        field.setAlignment(NSTextAlignment::Right);
        field.setTextColor(Some(&NSColor::secondaryLabelColor()));
        field.setFont(Some(font));
        field.setStringValue(ns_string!(""));
        field
    }

    /// Crea il sottomenu Formato numerico con le voci Norm, Fix, Sci, Eng e i decimali 0..=9.
    pub fn create_format_menu(
        controller: &Retained<RpnController>,
        mtm: MainThreadMarker,
    ) -> (Retained<NSMenuItem>, Retained<NSMenu>) {
        let format_menu_item = NSMenuItem::new(mtm);
        format_menu_item.setTitle(ns_string!("Formato numerico"));
        let format_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Formato numerico"));

        let norm_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Norm"),
                Some(sel!(selectFormatNorm:)),
                ns_string!(""),
            )
        };
        unsafe { norm_item.setTarget(Some(controller)) };
        format_menu.addItem(&norm_item);

        let fix_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Fix"),
                Some(sel!(selectFormatFix:)),
                ns_string!(""),
            )
        };
        unsafe { fix_item.setTarget(Some(controller)) };
        format_menu.addItem(&fix_item);

        let sci_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Sci"),
                Some(sel!(selectFormatSci:)),
                ns_string!(""),
            )
        };
        unsafe { sci_item.setTarget(Some(controller)) };
        format_menu.addItem(&sci_item);

        let eng_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Eng"),
                Some(sel!(selectFormatEng:)),
                ns_string!(""),
            )
        };
        unsafe { eng_item.setTarget(Some(controller)) };
        format_menu.addItem(&eng_item);

        format_menu.addItem(&NSMenuItem::separatorItem(mtm));

        let mut dec_items = Vec::with_capacity(10);
        for d in 0..=9 {
            let title = NSString::from_str(&d.to_string());
            let item = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(mtm),
                    &title,
                    Some(sel!(selectDecimals:)),
                    ns_string!(""),
                )
            };
            item.setTag(d as isize);
            unsafe { item.setTarget(Some(controller)) };
            format_menu.addItem(&item);
            dec_items.push(item);
        }

        let items = FormatMenuItems {
            norm: norm_item,
            fix: fix_item,
            sci: sci_item,
            eng: eng_item,
            decimals: [
                dec_items[0].clone(),
                dec_items[1].clone(),
                dec_items[2].clone(),
                dec_items[3].clone(),
                dec_items[4].clone(),
                dec_items[5].clone(),
                dec_items[6].clone(),
                dec_items[7].clone(),
                dec_items[8].clone(),
                dec_items[9].clone(),
            ],
        };
        controller.attach_format_menu(items);

        // Voci di menu per conversioni gradi/ore ↔ minuti/secondi (Fase 8t)
        format_menu.addItem(&NSMenuItem::separatorItem(mtm));

        let to_hms_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("→HMS"),
                Some(sel!(convertToHms:)),
                ns_string!("m"),
            )
        };
        to_hms_item.setKeyEquivalentModifierMask(
            NSEventModifierFlags::Command | NSEventModifierFlags::Shift,
        );
        unsafe { to_hms_item.setTarget(Some(controller)) };
        format_menu.addItem(&to_hms_item);

        let to_h_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("→H"),
                Some(sel!(convertToH:)),
                ns_string!("h"),
            )
        };
        to_h_item.setKeyEquivalentModifierMask(
            NSEventModifierFlags::Command | NSEventModifierFlags::Shift,
        );
        unsafe { to_h_item.setTarget(Some(controller)) };
        format_menu.addItem(&to_h_item);

        format_menu_item.setSubmenu(Some(&format_menu));
        (format_menu_item, format_menu)
    }

    /// Punto di ingresso nativo per macOS.
    pub fn main() {
        let Some(mtm) = MainThreadMarker::new() else {
            eprintln!("rpn-app: errore: non in esecuzione sul main thread");
            std::process::exit(1);
        };

        // Applicazione e politica di attivazione regolare per comparsa in primo piano da terminale.
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);

        // Aspetto persistito in NSUserDefaults: applicato subito prima di creare o mostrare la finestra.
        let saved_appearance = load_pref_appearance();
        apply_appearance(&app, saved_appearance);

        // Carica la configurazione salvata (o valori di default Standard / Deg / Hex / Norm 4)
        let saved_mode = load_pref_view_mode();
        let saved_angle = load_pref_angle_mode();
        let saved_base = load_pref_programmer_base();
        let saved_style = load_pref_display_style();

        let initial_base_y = saved_mode.display_base_y();
        let display_width = if saved_mode == ViewMode::Standard {
            DISPLAY_WIDTH_STANDARD
        } else {
            DISPLAY_WIDTH_SCIENTIFIC
        };
        let display_rows = saved_mode.display_rows();

        // Display: 4 righe alte 31, allineate a destra, margine interno 16,
        // font monospaziato di sistema a 22 punti.
        let weight = unsafe { NSFontWeightRegular };
        let display_font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);

        let display_x = create_display_row(
            NSRect::new(
                NSPoint::new(16.0, display_rows[0]),
                NSSize::new(display_width, 31.0),
            ),
            &display_font,
            mtm,
        );
        let display_y = create_display_row(
            NSRect::new(
                NSPoint::new(16.0, display_rows[1]),
                NSSize::new(display_width, 31.0),
            ),
            &display_font,
            mtm,
        );
        let display_z = create_display_row(
            NSRect::new(
                NSPoint::new(16.0, display_rows[2]),
                NSSize::new(display_width, 31.0),
            ),
            &display_font,
            mtm,
        );
        let display_t = create_display_row(
            NSRect::new(
                NSPoint::new(16.0, display_rows[3]),
                NSSize::new(display_width, 31.0),
            ),
            &display_font,
            mtm,
        );

        // Controller con ivars dello stato e riferimenti alle 4 righe del display.
        let controller = RpnController::new(
            [
                display_x.clone(),
                display_y.clone(),
                display_z.clone(),
                display_t.clone(),
            ],
            saved_mode,
            saved_angle,
            saved_base,
            saved_appearance,
            saved_style,
            mtm,
        );
        app.setDelegate(Some(ProtocolObject::from_ref(&*controller)));

        // Barra dei menu completa con menu RPN, Modifica, Vista, Formato numerico e Finestra.
        let main_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("MainMenu"));

        // 1. Menu RPN
        let app_menu_item = NSMenuItem::new(mtm);
        let app_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("RPN"));

        let about_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Informazioni su RPN"),
                Some(sel!(orderFrontStandardAboutPanel:)),
                ns_string!(""),
            )
        };
        unsafe { about_item.setTarget(Some(&app)) };
        app_menu.addItem(&about_item);

        app_menu.addItem(&NSMenuItem::separatorItem(mtm));

        let appearance_title = NSString::from_str(saved_appearance.menu_title());
        let appearance_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                &appearance_title,
                Some(sel!(toggleAppearance:)),
                ns_string!("t"),
            )
        };
        appearance_item.setKeyEquivalentModifierMask(
            NSEventModifierFlags::Command | NSEventModifierFlags::Shift,
        );
        unsafe { appearance_item.setTarget(Some(&controller)) };
        app_menu.addItem(&appearance_item);

        app_menu.addItem(&NSMenuItem::separatorItem(mtm));

        let hide_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Nascondi RPN"),
                Some(sel!(hide:)),
                ns_string!("h"),
            )
        };
        unsafe { hide_item.setTarget(Some(&app)) };
        app_menu.addItem(&hide_item);

        let quit_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Esci RPN"),
                Some(sel!(terminate:)),
                ns_string!("q"),
            )
        };
        unsafe { quit_item.setTarget(Some(&app)) };
        app_menu.addItem(&quit_item);

        app_menu_item.setSubmenu(Some(&app_menu));
        main_menu.addItem(&app_menu_item);

        // 2. Menu Modifica (Annulla, Copia e Incolla delegati alla responder chain per attivarsi con RpnKeyView)
        let edit_menu_item = NSMenuItem::new(mtm);
        let edit_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Modifica"));

        let undo_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Annulla"),
                Some(sel!(undo:)),
                ns_string!("z"),
            )
        };
        undo_item.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
        edit_menu.addItem(&undo_item);

        edit_menu.addItem(&NSMenuItem::separatorItem(mtm));

        let copy_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Copia"),
                Some(sel!(copy:)),
                ns_string!("c"),
            )
        };
        copy_item.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
        edit_menu.addItem(&copy_item);

        let paste_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Incolla"),
                Some(sel!(paste:)),
                ns_string!("v"),
            )
        };
        paste_item.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
        edit_menu.addItem(&paste_item);

        edit_menu_item.setSubmenu(Some(&edit_menu));
        main_menu.addItem(&edit_menu_item);

        // 3. Menu Vista (Tastierino scientifico — ⌘K)
        let view_menu_item = NSMenuItem::new(mtm);
        let view_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Vista"));

        let sci_menu_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Tastierino scientifico"),
                Some(sel!(toggleScientific:)),
                ns_string!("k"),
            )
        };
        sci_menu_item.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
        view_menu.addItem(&sci_menu_item);

        view_menu_item.setSubmenu(Some(&view_menu));
        main_menu.addItem(&view_menu_item);

        // 4. Menu Formato numerico
        let (format_menu_item, _format_menu) = create_format_menu(&controller, mtm);
        main_menu.addItem(&format_menu_item);

        // 5. Menu Finestra (Riduci e Zoom)
        let window_menu_item = NSMenuItem::new(mtm);
        let window_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Finestra"));

        let miniaturize_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Riduci"),
                Some(sel!(performMiniaturize:)),
                ns_string!("m"),
            )
        };
        miniaturize_item.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
        window_menu.addItem(&miniaturize_item);

        let zoom_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Zoom"),
                Some(sel!(performZoom:)),
                ns_string!(""),
            )
        };
        window_menu.addItem(&zoom_item);

        window_menu_item.setSubmenu(Some(&window_menu));
        main_menu.addItem(&window_menu_item);

        app.setMainMenu(Some(&main_menu));
        app.setWindowsMenu(Some(&window_menu));

        // Finestra principale con dimensioni della modalità salvata, centrata, stile Titled | Closable | Miniaturizable.
        let window_rect = NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(saved_mode.window_width(), saved_mode.window_height()),
        );
        let window_style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable;

        // SAFETY: Creiamo la finestra specificando le opzioni corrette di backing store e stile.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                window_rect,
                window_style,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        // SAFETY: Evita il rilascio automatico quando la finestra viene chiusa fuori da un window controller.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(ns_string!("RPN"));
        // Colore semantico di sistema per lo sfondo della finestra.
        window.setBackgroundColor(Some(&NSColor::windowBackgroundColor()));

        let Some(content_view) = window.contentView() else {
            eprintln!("rpn-app: errore: contentView mancante");
            std::process::exit(1);
        };

        // Vista per la gestione dei tasti e degli appunti: aggiunta come prima vista (la più in fondo),
        // con autoresizingMask per seguire automaticamente i bounds della contentView quando ridimensionata.
        let key_view = RpnKeyView::new(content_view.bounds(), controller.clone(), mtm);
        key_view.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        content_view.addSubview(&key_view);

        // Aggiunta delle righe del display
        content_view.addSubview(&display_x);
        content_view.addSubview(&display_y);
        content_view.addSubview(&display_z);
        content_view.addSubview(&display_t);
        for lbl in controller.display_labels() {
            content_view.addSubview(lbl);
        }
        content_view.addSubview(controller.stack_label());
        content_view.addSubview(controller.format_indicator_label());

        // Tre separatori orizzontali sottili fra le quattro righe (NSBox con NSBoxType::Separator)
        let mut separators = Vec::with_capacity(3);
        for idx in 0..3 {
            let sep_y = initial_base_y + (idx + 1) as f64 * 31.0;
            let sep = NSBox::initWithFrame(
                NSBox::alloc(mtm),
                NSRect::new(NSPoint::new(16.0, sep_y), NSSize::new(display_width, 1.0)),
            );
            sep.setBoxType(NSBoxType::Separator);
            content_view.addSubview(&sep);
            separators.push(sep);
        }

        // Commutatore gradi/radianti/gradi centesimali (nel display, angolo in basso a sinistra)
        let angle_spec = angle_button_spec(saved_angle);
        let angle_btn_title = NSString::from_str(angle_spec.title);
        let angle_button = unsafe {
            NSButton::buttonWithTitle_target_action(
                &angle_btn_title,
                Some(&controller),
                Some(sel!(toggleAngleMode:)),
                mtm,
            )
        };
        angle_button.setFrame(NSRect::new(
            NSPoint::new(angle_spec.x, initial_base_y + 4.0),
            NSSize::new(angle_spec.width, angle_spec.height),
        ));
        angle_button.setBezelStyle(NSBezelStyle::FlexiblePush);
        let angle_btn_font = NSFont::systemFontOfSize(angle_spec.font_size);
        angle_button.setFont(Some(&angle_btn_font));
        angle_button.setToolTip(Some(&NSString::from_str(angle_spec.tooltip)));
        content_view.addSubview(&angle_button);

        let orange_color = NSColor::systemOrangeColor();
        let mut keypad_buttons = Vec::with_capacity(25);
        let mut capsule_buttons = Vec::with_capacity(5);
        let mut scientific_buttons = Vec::with_capacity(12);
        let mut toggle_button_opt = None;
        let mut second_button_opt = None;
        let mut programmer_hex_buttons = Vec::with_capacity(6);
        let mut programmer_bit_op_buttons = Vec::with_capacity(9);
        let mut programmer_base_buttons = Vec::with_capacity(4);
        let mut programmer_bit_buttons = Vec::with_capacity(64);

        for (idx, spec) in all_button_specs().iter().enumerate() {
            let btn_title = NSString::from_str(spec.title);
            if idx < 25 {
                // Keypad (25 tasti: 20 standard + 5 nella quinta colonna)
                let button = unsafe {
                    NSButton::buttonWithTitle_target_action(
                        &btn_title,
                        Some(&controller),
                        Some(sel!(pressed:)),
                        mtm,
                    )
                };
                button.setFrame(NSRect::new(
                    NSPoint::new(spec.x, spec.y),
                    NSSize::new(spec.width, spec.height),
                ));
                button.setBezelStyle(NSBezelStyle::FlexiblePush);
                let btn_font = NSFont::systemFontOfSize(spec.font_size);
                button.setFont(Some(&btn_font));
                button.setToolTip(Some(&NSString::from_str(spec.tooltip)));
                if spec.is_orange {
                    button.setContentTintColor(Some(&orange_color));
                }
                if idx == BACKSPACE_BUTTON_INDEX {
                    button.setTag(BACKSPACE_BUTTON_INDEX as isize);
                    let eff = app.effectiveAppearance();
                    let attr_title =
                        make_scientific_attributed_title_for_appearance("CLX", "⌫", false, &eff);
                    if let Some(cell) = button.cell() {
                        cell.setWraps(true);
                    }
                    button.setAttributedTitle(&attr_title);
                } else if idx == DIGIT_1_BUTTON_INDEX {
                    button.setTag(DIGIT_1_BUTTON_INDEX as isize);
                    let eff = app.effectiveAppearance();
                    let attr_title =
                        make_scientific_attributed_title_for_appearance("π", "1", false, &eff);
                    if let Some(cell) = button.cell() {
                        cell.setWraps(true);
                    }
                    button.setAttributedTitle(&attr_title);
                } else if idx == DIGIT_2_BUTTON_INDEX {
                    button.setTag(DIGIT_2_BUTTON_INDEX as isize);
                    let eff = app.effectiveAppearance();
                    let attr_title =
                        make_scientific_attributed_title_for_appearance("e", "2", false, &eff);
                    if let Some(cell) = button.cell() {
                        cell.setWraps(true);
                    }
                    button.setAttributedTitle(&attr_title);
                } else if idx >= 20 {
                    button.setTag(idx as isize);
                    button.setHidden(saved_mode != ViewMode::Standard);
                }
                content_view.addSubview(&button);
                keypad_buttons.push(button);
            } else if idx < 30 {
                // Capsule (5 tasti)
                let button = unsafe {
                    NSButton::buttonWithTitle_target_action(
                        &btn_title,
                        Some(&controller),
                        Some(sel!(pressed:)),
                        mtm,
                    )
                };
                button.setFrame(NSRect::new(
                    NSPoint::new(spec.x, spec.y),
                    NSSize::new(spec.width, spec.height),
                ));
                button.setBezelStyle(NSBezelStyle::FlexiblePush);
                let btn_font = NSFont::systemFontOfSize(spec.font_size);
                button.setFont(Some(&btn_font));
                button.setToolTip(Some(&NSString::from_str(spec.tooltip)));
                content_view.addSubview(&button);
                capsule_buttons.push(button);
            } else if idx < 42 {
                // Scientifici (12 tasti)
                let sci_idx = idx - 30;
                let slot = &SCI_SLOTS[sci_idx];
                let eff = app.effectiveAppearance();
                let attr_title = make_scientific_attributed_title_for_appearance(
                    slot.level2_title,
                    slot.level1_title,
                    false,
                    &eff,
                );
                let button = unsafe {
                    NSButton::buttonWithTitle_target_action(
                        ns_string!(""),
                        Some(&controller),
                        Some(sel!(pressedSci:)),
                        mtm,
                    )
                };
                button.setTag(sci_idx as isize);
                button.setFrame(NSRect::new(
                    NSPoint::new(spec.x, spec.y),
                    NSSize::new(spec.width, spec.height),
                ));
                button.setBezelStyle(NSBezelStyle::FlexiblePush);
                if let Some(cell) = button.cell() {
                    cell.setWraps(true);
                }
                button.setAttributedTitle(&attr_title);
                button.setToolTip(Some(&NSString::from_str(slot.tooltip)));
                button.setHidden(true);
                content_view.addSubview(&button);
                scientific_buttons.push(button);
            } else if idx == 42 {
                // Commutatore vista (Std/Sci/Prog, 1 tasto accanto a Deg/Rad)
                let toggle_spec = toggle_button_spec(saved_mode);
                let toggle_title = NSString::from_str(toggle_spec.title);
                let button = unsafe {
                    NSButton::buttonWithTitle_target_action(
                        &toggle_title,
                        Some(&controller),
                        Some(sel!(toggleScientific:)),
                        mtm,
                    )
                };
                button.setFrame(NSRect::new(
                    NSPoint::new(toggle_spec.x, toggle_spec.y),
                    NSSize::new(toggle_spec.width, toggle_spec.height),
                ));
                button.setBezelStyle(NSBezelStyle::FlexiblePush);
                let btn_font = NSFont::systemFontOfSize(toggle_spec.font_size);
                button.setFont(Some(&btn_font));
                button.setToolTip(Some(&NSString::from_str(toggle_spec.tooltip)));
                content_view.addSubview(&button);
                toggle_button_opt = Some(button);
            } else if idx == 43 {
                // Tasto seconda funzione (2º, 1 tasto): modificatore giallo a due stati
                let is_base = saved_mode == ViewMode::Standard;
                let is_sci = saved_mode == ViewMode::Scientific;
                let sec_spec = second_button_spec_for_mode(saved_mode);
                let button = unsafe {
                    NSButton::buttonWithTitle_target_action(
                        ns_string!(""),
                        Some(&controller),
                        Some(sel!(toggleSecondFunction:)),
                        mtm,
                    )
                };
                button.setFrame(NSRect::new(
                    NSPoint::new(sec_spec.x, sec_spec.y),
                    NSSize::new(sec_spec.width, sec_spec.height),
                ));
                button.setBezelStyle(NSBezelStyle::FlexiblePush);
                button.setButtonType(NSButtonType::PushOnPushOff);
                button.setState(NSControlStateValueOff);
                update_second_button_appearance(&button, false);
                button.setToolTip(Some(&NSString::from_str(sec_spec.tooltip)));
                button.setHidden(!is_base && !is_sci);
                content_view.addSubview(&button);
                second_button_opt = Some(button);
            } else if idx < 50 {
                // Tasti esadecimali (6 tasti: A-F)
                let button = unsafe {
                    NSButton::buttonWithTitle_target_action(
                        &btn_title,
                        Some(&controller),
                        Some(sel!(pressedHex:)),
                        mtm,
                    )
                };
                button.setFrame(NSRect::new(
                    NSPoint::new(spec.x, spec.y),
                    NSSize::new(spec.width, spec.height),
                ));
                button.setBezelStyle(NSBezelStyle::FlexiblePush);
                let btn_font = NSFont::systemFontOfSize(spec.font_size);
                button.setFont(Some(&btn_font));
                button.setToolTip(Some(&NSString::from_str(spec.tooltip)));
                button.setHidden(true);
                content_view.addSubview(&button);
                programmer_hex_buttons.push(button);
            } else if idx < 59 {
                // Operazioni sui bit (9 tasti)
                let button = unsafe {
                    NSButton::buttonWithTitle_target_action(
                        &btn_title,
                        Some(&controller),
                        Some(sel!(pressed:)),
                        mtm,
                    )
                };
                button.setFrame(NSRect::new(
                    NSPoint::new(spec.x, spec.y),
                    NSSize::new(spec.width, spec.height),
                ));
                button.setBezelStyle(NSBezelStyle::FlexiblePush);
                let btn_font = NSFont::systemFontOfSize(spec.font_size);
                button.setFont(Some(&btn_font));
                button.setToolTip(Some(&NSString::from_str(spec.tooltip)));
                button.setHidden(true);
                content_view.addSubview(&button);
                programmer_bit_op_buttons.push(button);
            } else if idx < 63 {
                // Tasti basi numeriche (4 tasti: HEX, DEC, OCT, BIN)
                let button = unsafe {
                    NSButton::buttonWithTitle_target_action(
                        &btn_title,
                        Some(&controller),
                        Some(sel!(pressedBase:)),
                        mtm,
                    )
                };
                button.setFrame(NSRect::new(
                    NSPoint::new(spec.x, spec.y),
                    NSSize::new(spec.width, spec.height),
                ));
                button.setBezelStyle(NSBezelStyle::FlexiblePush);
                let btn_font = NSFont::systemFontOfSize(spec.font_size);
                button.setFont(Some(&btn_font));
                button.setToolTip(Some(&NSString::from_str(spec.tooltip)));
                button.setHidden(true);
                content_view.addSubview(&button);
                programmer_base_buttons.push(button);
            } else {
                // Parola a 64 bit (64 elementi, da bit 63 a bit 0)
                let bit_idx = (63 - (idx - 63)) as isize;
                let button = unsafe {
                    NSButton::buttonWithTitle_target_action(
                        &btn_title,
                        Some(&controller),
                        Some(sel!(pressedBit:)),
                        mtm,
                    )
                };
                button.setTag(bit_idx);
                button.setFrame(NSRect::new(
                    NSPoint::new(spec.x, spec.y),
                    NSSize::new(spec.width, spec.height),
                ));
                button.setBezelStyle(NSBezelStyle::FlexiblePush);
                let btn_font = NSFont::systemFontOfSize(spec.font_size);
                button.setFont(Some(&btn_font));
                button.setToolTip(Some(&NSString::from_str(spec.tooltip)));
                button.setHidden(true);
                content_view.addSubview(&button);
                programmer_bit_buttons.push(button);
            }
        }

        let Some(toggle_button) = toggle_button_opt else {
            eprintln!("rpn-app: errore: commutatore mancante");
            std::process::exit(1);
        };
        let Some(second_button) = second_button_opt else {
            eprintln!("rpn-app: errore: tasto 2º mancante");
            std::process::exit(1);
        };

        // Collega i widget al controller per supportare il ridimensionamento
        controller.attach_views(AttachedViews {
            window: Some(window.clone()),
            toggle_button,
            second_button,
            angle_button,
            scientific_buttons,
            keypad_buttons,
            capsule_buttons,
            separators,
            programmer_hex_buttons,
            programmer_bit_op_buttons,
            programmer_base_buttons,
            programmer_bit_buttons,
            view_mode_menu_item: Some(sci_menu_item),
            appearance_menu_item: Some(appearance_item),
        });

        // Applica subito la vista salvata prima di mostrare la finestra (niente sfarfallio)
        controller.apply_view_mode(saved_mode, false);

        // Rende `key_view` primo responder prima dell'attivazione per gestire subito la tastiera.
        let key_responder: &NSResponder = &key_view;
        window.makeFirstResponder(Some(key_responder));

        window.center();
        window.makeKeyAndOrderFront(None);
        app.activate();
        app.run();
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::macos::*;
    use objc2::rc::Retained;
    use objc2::{DefinedClass, MainThreadOnly, sel};
    use objc2_app_kit::{
        NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
        NSAttributedStringNSStringDrawing, NSButton, NSColor, NSColorSpace, NSControlStateValueOff,
        NSControlStateValueOn, NSEventModifierFlags, NSFont, NSFontAttributeName,
        NSForegroundColorAttributeName, NSMenuItem,
    };
    use objc2_foundation::{
        MainThreadMarker, NSAttributedString, NSPoint, NSRect, NSSize, NSString, ns_string,
    };
    use rpn_core::{AngleMode, Base, Command, Engine, Op, Value};
    use std::collections::HashSet;
    use std::sync::{Arc, Barrier};
    use std::thread;

    fn font_at_index(attr: &NSAttributedString, index: usize) -> Retained<NSFont> {
        let obj = unsafe {
            attr.attribute_atIndex_effectiveRange(NSFontAttributeName, index, std::ptr::null_mut())
        };
        obj.expect("font presente")
            .downcast::<NSFont>()
            .expect("downcast a NSFont")
    }

    fn color_at_index(attr: &NSAttributedString, index: usize) -> Retained<NSColor> {
        let obj = unsafe {
            attr.attribute_atIndex_effectiveRange(
                NSForegroundColorAttributeName,
                index,
                std::ptr::null_mut(),
            )
        };
        obj.expect("colore presente")
            .downcast::<NSColor>()
            .expect("downcast a NSColor")
    }

    #[test]
    fn test_button_counts_scientific_and_programmer() {
        let sci_buttons = buttons_for_view(ViewMode::Scientific);
        assert_eq!(
            sci_buttons.len(),
            39,
            "La vista scientifica deve avere esattamente 39 pulsanti (20 tastierino + 5 capsule + 12 scientifici + 1 commutatore sci + 1 tasto 2º)"
        );

        let prog_buttons = buttons_for_view(ViewMode::Programmer);
        assert_eq!(
            prog_buttons.len(),
            109,
            "La vista programmatore deve avere esattamente 109 pulsanti (26 tastierino [20 std + 6 hex] + 9 operazioni bit + 5 capsule + 4 basi + 64 parola bit + 1 commutatore)"
        );

        let std_buttons = buttons_for_view(ViewMode::Standard);
        assert_eq!(
            std_buttons.len(),
            32,
            "La vista standard deve avere esattamente 32 pulsanti (25 tastierino + 5 capsule + 1 commutatore + 1 tasto 2º)"
        );

        // Verifica che ogni pulsante abbia titolo, tooltip con em-dash e scorciatoia
        for mode in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            for btn in buttons_for_view(mode) {
                assert!(!btn.title.is_empty(), "Titolo non vuoto");
                assert!(
                    !btn.tooltip.is_empty(),
                    "Tooltip non vuoto per {}",
                    btn.title
                );
                assert!(
                    btn.tooltip.contains(" — "),
                    "Tooltip deve contenere em-dash nel formato 'descrizione — scorciatoia': {}",
                    btn.tooltip
                );
            }
        }

        // Verifica che i 12 tasti scientifici portino esattamente due etichette distinte ciascuno
        assert_eq!(
            SCI_SLOTS.len(),
            12,
            "Devono esserci esattamente 12 slot scientifici"
        );
        for slot in &SCI_SLOTS {
            assert!(
                !slot.level1_title.is_empty(),
                "Slot {} deve avere un'etichetta per il livello 1",
                slot.slot + 1
            );
            assert!(
                !slot.level2_title.is_empty(),
                "Slot {} deve avere un'etichetta per il livello 2",
                slot.slot + 1
            );
            assert_ne!(
                slot.level1_title,
                slot.level2_title,
                "Slot {} deve avere etichette distinte per i due livelli",
                slot.slot + 1
            );
            assert!(
                slot.tooltip.contains(slot.level1_desc),
                "Tooltip dello slot {} deve citare la funzione livello 1",
                slot.slot + 1
            );
            assert!(
                slot.tooltip.contains(slot.level2_desc),
                "Tooltip dello slot {} deve citare la funzione livello 2",
                slot.slot + 1
            );
            assert!(
                slot.tooltip.contains(" · con 2º: "),
                "Tooltip dello slot {} deve contenere il separatore ' · con 2º: '",
                slot.slot + 1
            );
        }
    }

    #[test]
    fn test_scientific_slot_action_resolution_independent_of_title() {
        assert_eq!(
            SCI_SLOTS.len(),
            12,
            "Devono esserci esattamente 12 slot scientifici"
        );
        for slot_idx in 0..12 {
            // Risoluzione azione livello 1
            let act1 = scientific_action_for_slot(slot_idx, false)
                .expect("Azione livello 1 deve essere definita");
            let op1 =
                action_to_op(act1).expect("Azione livello 1 deve mappare su un'operazione valida");

            // Risoluzione azione livello 2
            let act2 = scientific_action_for_slot(slot_idx, true)
                .expect("Azione livello 2 deve essere definita");
            let op2 =
                action_to_op(act2).expect("Azione livello 2 deve mappare su un'operazione valida");

            // scientific_op_for_slot deve restituire le medesime operazioni
            assert_eq!(scientific_op_for_slot(slot_idx, false), Some(op1));
            assert_eq!(scientific_op_for_slot(slot_idx, true), Some(op2));

            // I due livelli devono essere distinti
            assert_ne!(act1, act2);
            assert_ne!(op1, op2);

            // Prova che il titolo multilinea a video ("sin⁻¹\nsin") NON può essere risolto
            // da action_to_op: la risoluzione del clic DEVE usare slot + livello, mai il titolo.
            let displayed_multiline_title = format!("{act2}\n{act1}");
            assert!(
                action_to_op(&displayed_multiline_title).is_none(),
                "Il titolo visualizzato a due righe '{displayed_multiline_title}' non deve essere risolvibile da action_to_op"
            );
        }
    }

    #[test]
    fn test_second_button_yellow_and_spec() {
        let spec = second_button_spec(true);
        assert_eq!(spec.title, "2º");
        assert_eq!(spec.shortcut, "⌥2");
        assert!(
            spec.tooltip
                .contains("seconda funzione: inverte i tasti scientifici — ⌥2")
        );
        assert_eq!(spec.x, 16.0);
        assert_eq!(spec.y, SECOND_BUTTON_Y);
        assert_eq!(spec.width, SECOND_BUTTON_WIDTH);
        assert_eq!(spec.height, SECOND_BUTTON_HEIGHT);

        // Specifica per vista standard (sopra il tasto di divisione)
        let spec_std = second_button_spec(false);
        assert_eq!(spec_std.title, "2º");
        assert_eq!(spec_std.shortcut, "⌥2");
        assert!(
            spec_std
                .tooltip
                .contains("seconda funzione: attiva CLX — ⌥2")
        );
        assert_eq!(spec_std.x, BASE_SECOND_BUTTON_X);
        assert_eq!(spec_std.y, BASE_SECOND_BUTTON_Y);
        assert_eq!(spec_std.width, BASE_SECOND_BUTTON_WIDTH);
        assert_eq!(spec_std.height, BASE_SECOND_BUTTON_HEIGHT);

        // Verifica costanti RGB dello scuro di contrasto #1e1e1e
        assert_eq!(DARK_SECOND_RED, 0.1176);
        assert_eq!(DARK_SECOND_GREEN, 0.1176);
        assert_eq!(DARK_SECOND_BLUE, 0.1176);

        let mtm = unsafe { objc2_foundation::MainThreadMarker::new_unchecked() };
        let button = NSButton::new(mtm);
        let dark_aqua = unsafe { NSAppearance::appearanceNamed(NSAppearanceNameDarkAqua) };
        button.setAppearance(dark_aqua.as_deref());
        button.setFrame(NSRect::new(
            NSPoint::new(spec.x, spec.y),
            NSSize::new(spec.width, spec.height),
        ));

        // 1. Verifica che il frame coincida esattamente con il rettangolo 76x28 a y = 524
        let frame = button.frame();
        assert_eq!(frame.origin.x, 16.0);
        assert_eq!(frame.origin.y, 524.0);
        assert_eq!(frame.size.width, 76.0);
        assert_eq!(frame.size.height, 28.0);

        // Colore giallo di sistema Apple atteso (in sRGB)
        let expected_yellow = NSColor::systemYellowColor()
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("sRGB system yellow");

        // 2. A riposo: bezel giallo di sistema Apple, testo scuro #1e1e1e
        update_second_button_appearance(&button, false);
        let color_rest = button.bezelColor().expect("bezelColor a riposo");
        let srgb_rest = color_rest
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("conversione sRGB bezel a riposo");
        assert!(
            (srgb_rest.redComponent() - expected_yellow.redComponent()).abs() < 1e-4,
            "Red a riposo: {} != {}",
            srgb_rest.redComponent(),
            expected_yellow.redComponent()
        );
        assert!(
            (srgb_rest.greenComponent() - expected_yellow.greenComponent()).abs() < 1e-4,
            "Green a riposo: {} != {}",
            srgb_rest.greenComponent(),
            expected_yellow.greenComponent()
        );
        assert!(
            (srgb_rest.blueComponent() - expected_yellow.blueComponent()).abs() < 1e-4,
            "Blue a riposo: {} != {}",
            srgb_rest.blueComponent(),
            expected_yellow.blueComponent()
        );

        // Verifica colore del testo attribuito a riposo: scuro #1e1e1e
        let title_rest = button.attributedTitle();
        let text_color_rest = color_at_index(&title_rest, 0)
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("sRGB testo a riposo");
        assert!((text_color_rest.redComponent() - DARK_SECOND_RED).abs() < 1e-3);
        assert!((text_color_rest.greenComponent() - DARK_SECOND_GREEN).abs() < 1e-3);
        assert!((text_color_rest.blueComponent() - DARK_SECOND_BLUE).abs() < 1e-3);

        // 3. Attivo: inversione completa — bezel scuro #1e1e1e, testo giallo di sistema Apple
        update_second_button_appearance(&button, true);
        let color_active = button.bezelColor().expect("bezelColor attivo");
        let r_active = color_active.redComponent();
        let g_active = color_active.greenComponent();
        let b_active = color_active.blueComponent();
        assert!(
            (r_active - DARK_SECOND_RED).abs() < 1e-3,
            "Red attivo: {r_active} != {DARK_SECOND_RED}"
        );
        assert!(
            (g_active - DARK_SECOND_GREEN).abs() < 1e-3,
            "Green attivo: {g_active} != {DARK_SECOND_GREEN}"
        );
        assert!(
            (b_active - DARK_SECOND_BLUE).abs() < 1e-3,
            "Blue attivo: {b_active} != {DARK_SECOND_BLUE}"
        );

        // Verifica colore del testo attribuito attivo: giallo di sistema Apple
        let title_active = button.attributedTitle();
        let text_color_active = color_at_index(&title_active, 0)
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("sRGB testo attivo");
        assert!(
            (text_color_active.redComponent() - expected_yellow.redComponent()).abs() < 1e-4,
            "Red testo attivo: {} != {}",
            text_color_active.redComponent(),
            expected_yellow.redComponent()
        );
        assert!(
            (text_color_active.greenComponent() - expected_yellow.greenComponent()).abs() < 1e-4,
            "Green testo attivo: {} != {}",
            text_color_active.greenComponent(),
            expected_yellow.greenComponent()
        );
        assert!(
            (text_color_active.blueComponent() - expected_yellow.blueComponent()).abs() < 1e-4,
            "Blue testo attivo: {} != {}",
            text_color_active.blueComponent(),
            expected_yellow.blueComponent()
        );

        // 4. Verifica inversione netta tra i due stati
        assert!((srgb_rest.redComponent() - r_active).abs() > 0.5);
        assert!((srgb_rest.greenComponent() - g_active).abs() > 0.5);
    }

    #[test]
    fn test_no_button_overlaps_all_views() {
        for mode in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            let width = mode.window_width();
            let height = mode.window_height();
            let buttons = buttons_for_view(mode);

            // Verifica che ogni pulsante stia dentro la finestra
            for btn in &buttons {
                assert!(
                    btn.x >= 0.0,
                    "Pulsante '{}' in {:?} esce a sinistra: x = {}",
                    btn.title,
                    mode,
                    btn.x
                );
                assert!(
                    btn.x + btn.width <= width,
                    "Pulsante '{}' in {:?} esce a destra: x + w = {} > {}",
                    btn.title,
                    mode,
                    btn.x + btn.width,
                    width
                );
                assert!(
                    btn.y >= 0.0,
                    "Pulsante '{}' in {:?} esce in basso: y = {}",
                    btn.title,
                    mode,
                    btn.y
                );
                assert!(
                    btn.y + btn.height <= height,
                    "Pulsante '{}' in {:?} esce in alto: y + h = {} > {}",
                    btn.title,
                    mode,
                    btn.y + btn.height,
                    height
                );
            }

            // Verifica che nessuna coppia di pulsanti si intersechi
            for i in 0..buttons.len() {
                for j in (i + 1)..buttons.len() {
                    let b1 = &buttons[i];
                    let b2 = &buttons[j];

                    let intersects = b1.x < b2.x + b2.width
                        && b1.x + b1.width > b2.x
                        && b1.y < b2.y + b2.height
                        && b1.y + b1.height > b2.y;

                    assert!(
                        !intersects,
                        "Sovrapposizione rilevata in vista {:?} tra '{}' ({}, {}, {}, {}) e '{}' ({}, {}, {}, {})",
                        mode,
                        b1.title,
                        b1.x,
                        b1.y,
                        b1.width,
                        b1.height,
                        b2.title,
                        b2.x,
                        b2.y,
                        b2.width,
                        b2.height
                    );
                }
            }
        }
    }

    #[test]
    fn test_base_buttons_exist_and_tooltips() {
        let bases = base_button_specs();
        assert_eq!(bases.len(), 4, "Devono esserci esattamente 4 tasti base");
        let titles: Vec<&str> = bases.iter().map(|b| b.title).collect();
        assert_eq!(titles, vec!["HEX", "DEC", "OCT", "BIN"]);

        for btn in &bases {
            assert!(!btn.title.is_empty());
            assert!(!btn.tooltip.is_empty());
            assert!(
                btn.tooltip.contains(" — "),
                "Tooltip deve contenere em-dash nel formato 'descrizione — scorciatoia': {}",
                btn.tooltip
            );
            assert!(!btn.shortcut.is_empty());
        }
    }

    #[test]
    fn test_bit_row_has_64_elements() {
        let bits = bit_row_specs();
        assert_eq!(
            bits.len(),
            64,
            "La parola a 64 bit deve avere esattamente 64 elementi"
        );

        for (idx, btn) in bits.iter().enumerate() {
            let bit_idx = 63 - idx;
            assert!(
                btn.tooltip.contains(&format!("bit {bit_idx}")),
                "Tooltip deve contenere 'bit {bit_idx}': {}",
                btn.tooltip
            );
            assert!(
                btn.tooltip.contains(" — "),
                "Tooltip deve contenere em-dash: {}",
                btn.tooltip
            );
            assert_eq!(btn.width, 6.0);
            assert_eq!(btn.height, 44.0);
            assert_eq!(btn.y, 564.0);
        }
    }

    #[test]
    fn test_scientific_two_levels_and_no_shortcut_collisions() {
        let l1 = scientific_button_specs_level(false);
        let l2 = scientific_button_specs_level(true);

        assert_eq!(l1.len(), 12, "Livello 1 deve avere esattamente 12 tasti");
        assert_eq!(l2.len(), 12, "Livello 2 deve avere esattamente 12 tasti");

        let mut shortcuts_l1 = HashSet::new();
        let mut shortcuts_l2 = HashSet::new();

        for i in 0..12 {
            let b1 = &l1[i];
            let b2 = &l2[i];

            // Posizioni fisiche identiche tra i due livelli
            assert_eq!(
                (b1.x, b1.y, b1.width, b1.height),
                (b2.x, b2.y, b2.width, b2.height),
                "La posizione fisica del tasto {} deve coincidere tra i due livelli",
                i + 1
            );

            // Titoli diversi
            assert_ne!(
                b1.title,
                b2.title,
                "Il titolo del tasto {} deve cambiare tra i livelli",
                i + 1
            );

            // Entrambi mappano su operazioni RPN valide
            assert!(
                action_to_op(b1.title).is_some(),
                "Livello 1 '{}' deve mappare su un'operazione valida",
                b1.title
            );
            assert!(
                action_to_op(b2.title).is_some(),
                "Livello 2 '{}' deve mappare su un'operazione valida",
                b2.title
            );

            // Tooltip nel formato richiesto
            assert!(b1.tooltip.contains(" — "));
            assert!(b2.tooltip.contains(" — "));

            // Scorciatoie
            assert!(
                shortcuts_l1.insert(b1.shortcut),
                "Scorciatoia duplicata in livello 1: {}",
                b1.shortcut
            );
            assert!(
                shortcuts_l2.insert(b2.shortcut),
                "Scorciatoia duplicata in livello 2: {}",
                b2.shortcut
            );
        }

        // Verifica che le scorciatoie del livello 2 non collidano con quelle del livello 1
        let intersection: Vec<_> = shortcuts_l1.intersection(&shortcuts_l2).copied().collect();
        assert!(
            intersection.is_empty(),
            "Le scorciatoie del livello 2 non devono collidere con quelle del livello 1: {:?}",
            intersection
        );

        // Verifica unicità globale di tutte le scorciatoie Option registrate nell'app
        let all_option_keys = [
            // Livello 1 (12)
            "u", "3", "w", "d", "x", "s", "c", "t", "h", "o", "z", "i", // Livello 2 (12)
            "q", "b", "y", "g", "l", "j", "k", "v", "4", "5", "6", "f",
            // Costanti e notazione (3)
            "p", "e", "n", // Registri (2)
            "m", "r", // Tasto 2º (1)
            "2", // Tasto Angolo (1)
            "a",
        ];
        let mut seen = HashSet::new();
        for key in all_option_keys {
            assert!(seen.insert(key), "Scorciatoia Option duplicata: {key}");
            assert!(
                option_key_to_action(key).is_some(),
                "Tasto Option '{key}' non mappato"
            );
        }
        assert_eq!(
            seen.len(),
            31,
            "Devono esserci esattamente 31 scorciatoie Option distinte"
        );
    }

    #[test]
    fn test_angle_button_exists_and_tooltip() {
        let deg_spec = angle_button_spec(AngleMode::Deg);
        assert_eq!(deg_spec.title, "Deg");
        assert!(deg_spec.tooltip.contains("passa a radianti — ⌥A"));
        assert_eq!(deg_spec.shortcut, "⌥A");
        assert_eq!(deg_spec.x, 20.0);
        assert_eq!(deg_spec.y, 568.0);
        assert_eq!(deg_spec.width, 44.0);
        assert_eq!(deg_spec.height, 24.0);

        let rad_spec = angle_button_spec(AngleMode::Rad);
        assert_eq!(rad_spec.title, "Rad");
        assert!(rad_spec.tooltip.contains("passa a gradi centesimali — ⌥A"));
        assert_eq!(rad_spec.shortcut, "⌥A");
        assert_eq!(rad_spec.x, 20.0);
        assert_eq!(rad_spec.y, 568.0);
        assert_eq!(rad_spec.width, 44.0);
        assert_eq!(rad_spec.height, 24.0);

        let grad_spec = angle_button_spec(AngleMode::Grad);
        assert_eq!(grad_spec.title, "Grad");
        assert!(grad_spec.tooltip.contains("passa a gradi — ⌥A"));
        assert_eq!(grad_spec.shortcut, "⌥A");
        assert_eq!(grad_spec.x, 20.0);
        assert_eq!(grad_spec.y, 568.0);
        assert_eq!(grad_spec.width, 44.0);
        assert_eq!(grad_spec.height, 24.0);
    }

    #[test]
    fn test_angle_button_fits_grad_text_width() {
        let deg_w = measure_text_width("Deg", TOGGLE_BUTTON_FONT_SIZE);
        let rad_w = measure_text_width("Rad", TOGGLE_BUTTON_FONT_SIZE);
        let grad_w = measured_grad_width();
        println!(
            "Larghezze testo tasto angolo (11pt): Deg={deg_w:.2}, Rad={rad_w:.2}, Grad={grad_w:.2}"
        );
        assert!(
            grad_w < ANGLE_BUTTON_WIDTH,
            "Grad ({grad_w}) deve essere minore della larghezza del pulsante ({ANGLE_BUTTON_WIDTH})"
        );
        let margin = ANGLE_BUTTON_WIDTH - grad_w;
        assert!(
            margin >= 10.0,
            "Margine bezel per Grad deve essere almeno 10pt (trovato {margin:.2}pt)"
        );
    }

    #[test]
    fn test_action_to_op_mappings() {
        assert_eq!(action_to_op("+"), Some(Op::Add));
        assert_eq!(action_to_op("-"), Some(Op::Sub));
        assert_eq!(action_to_op("−"), Some(Op::Sub));
        assert_eq!(action_to_op("*"), Some(Op::Mul));
        assert_eq!(action_to_op("×"), Some(Op::Mul));
        assert_eq!(action_to_op("/"), Some(Op::Div));
        assert_eq!(action_to_op("÷"), Some(Op::Div));
        assert_eq!(action_to_op("%"), Some(Op::Percent));
        assert_eq!(action_to_op("+/−"), Some(Op::Neg));
        assert_eq!(action_to_op("neg"), Some(Op::Neg));
        assert_eq!(action_to_op("x↔y"), Some(Op::Swap));
        assert_eq!(action_to_op("swap"), Some(Op::Swap));
        assert_eq!(action_to_op("dup"), Some(Op::Dup));
        assert_eq!(action_to_op("drop"), Some(Op::Drop));
        assert_eq!(action_to_op("R↓"), Some(Op::RollDown));
        assert_eq!(action_to_op("rd"), Some(Op::RollDown));
        assert_eq!(action_to_op("R↑"), Some(Op::RollUp));
        assert_eq!(action_to_op("ru"), Some(Op::RollUp));

        // 12 funzioni scientifiche Livello 1
        assert_eq!(action_to_op("x²"), Some(Op::Square));
        assert_eq!(action_to_op("sq"), Some(Op::Square));
        assert_eq!(action_to_op("x³"), Some(Op::Cube));
        assert_eq!(action_to_op("cube"), Some(Op::Cube));
        assert_eq!(action_to_op("xʸ"), Some(Op::Pow));
        assert_eq!(action_to_op("pow"), Some(Op::Pow));
        assert_eq!(action_to_op("10ˣ"), Some(Op::Exp10));
        assert_eq!(action_to_op("exp10"), Some(Op::Exp10));
        assert_eq!(action_to_op("eˣ"), Some(Op::Exp));
        assert_eq!(action_to_op("e^x"), Some(Op::Exp));
        assert_eq!(action_to_op("exp"), Some(Op::Exp));
        assert_eq!(action_to_op("EE"), Some(Op::Ee));
        assert_eq!(action_to_op("ee"), Some(Op::Ee));
        assert_eq!(action_to_op("√"), Some(Op::Sqrt));
        assert_eq!(action_to_op("√x"), Some(Op::Sqrt));
        assert_eq!(action_to_op("sqrt"), Some(Op::Sqrt));
        assert_eq!(action_to_op("∛"), Some(Op::Cbrt));
        assert_eq!(action_to_op("∛x"), Some(Op::Cbrt));
        assert_eq!(action_to_op("cbrt"), Some(Op::Cbrt));
        assert_eq!(action_to_op("ln"), Some(Op::Ln));
        assert_eq!(action_to_op("log"), Some(Op::Log10));
        assert_eq!(action_to_op("sin"), Some(Op::Sin));
        assert_eq!(action_to_op("cos"), Some(Op::Cos));
        assert_eq!(action_to_op("tan"), Some(Op::Tan));
        assert_eq!(action_to_op("sinh"), Some(Op::Sinh));
        assert_eq!(action_to_op("cosh"), Some(Op::Cosh));
        assert_eq!(action_to_op("tanh"), Some(Op::Tanh));

        // 12 funzioni scientifiche Livello 2
        assert_eq!(action_to_op("1/x"), Some(Op::Inv));
        assert_eq!(action_to_op("inv"), Some(Op::Inv));
        assert_eq!(action_to_op("ʸ√x"), Some(Op::NthRoot));
        assert_eq!(action_to_op("yroot"), Some(Op::NthRoot));
        assert_eq!(action_to_op("π"), Some(Op::Pi));
        assert_eq!(action_to_op("pi"), Some(Op::Pi));
        assert_eq!(action_to_op("e"), Some(Op::E));
        assert_eq!(action_to_op("x!"), Some(Op::Factorial));
        assert_eq!(action_to_op("fact"), Some(Op::Factorial));
        assert_eq!(action_to_op("!"), Some(Op::Factorial));
        assert_eq!(action_to_op("sin⁻¹"), Some(Op::Asin));
        assert_eq!(action_to_op("asin"), Some(Op::Asin));
        assert_eq!(action_to_op("cos⁻¹"), Some(Op::Acos));
        assert_eq!(action_to_op("acos"), Some(Op::Acos));
        assert_eq!(action_to_op("tan⁻¹"), Some(Op::Atan));
        assert_eq!(action_to_op("atan"), Some(Op::Atan));
        assert_eq!(action_to_op("sinh⁻¹"), Some(Op::Asinh));
        assert_eq!(action_to_op("asinh"), Some(Op::Asinh));
        assert_eq!(action_to_op("cosh⁻¹"), Some(Op::Acosh));
        assert_eq!(action_to_op("acosh"), Some(Op::Acosh));
        assert_eq!(action_to_op("tanh⁻¹"), Some(Op::Atanh));
        assert_eq!(action_to_op("atanh"), Some(Op::Atanh));

        // 9 operazioni sui bit
        assert_eq!(action_to_op("NOT"), Some(Op::BitNot));
        assert_eq!(action_to_op("not"), Some(Op::BitNot));
        assert_eq!(action_to_op("~"), Some(Op::BitNot));
        assert_eq!(action_to_op("AND"), Some(Op::BitAnd));
        assert_eq!(action_to_op("and"), Some(Op::BitAnd));
        assert_eq!(action_to_op("&"), Some(Op::BitAnd));
        assert_eq!(action_to_op("OR"), Some(Op::BitOr));
        assert_eq!(action_to_op("or"), Some(Op::BitOr));
        assert_eq!(action_to_op("|"), Some(Op::BitOr));
        assert_eq!(action_to_op("XOR"), Some(Op::BitXor));
        assert_eq!(action_to_op("xor"), Some(Op::BitXor));
        assert_eq!(action_to_op("^"), Some(Op::BitXor));
        assert_eq!(action_to_op("<<"), Some(Op::Shl));
        assert_eq!(action_to_op("shl"), Some(Op::Shl));
        assert_eq!(action_to_op(">>"), Some(Op::Shr));
        assert_eq!(action_to_op("shr"), Some(Op::Shr));
        assert_eq!(action_to_op("ROL"), Some(Op::RotateLeft));
        assert_eq!(action_to_op("rol"), Some(Op::RotateLeft));
        assert_eq!(action_to_op("ROR"), Some(Op::RotateRight));
        assert_eq!(action_to_op("ror"), Some(Op::RotateRight));
        assert_eq!(action_to_op("BSWAP"), Some(Op::ByteFlip));
        assert_eq!(action_to_op("bswap"), Some(Op::ByteFlip));

        // Conversioni gradi/ore ↔ minuti/secondi (Fase 8t)
        assert_eq!(action_to_op("→HMS"), Some(Op::ToHms));
        assert_eq!(action_to_op("->HMS"), Some(Op::ToHms));
        assert_eq!(action_to_op("hms"), Some(Op::ToHms));
        assert_eq!(action_to_op("HMS"), Some(Op::ToHms));
        assert_eq!(action_to_op("→H"), Some(Op::ToH));
        assert_eq!(action_to_op("->H"), Some(Op::ToH));
        assert_eq!(action_to_op("h"), Some(Op::ToH));
        assert_eq!(action_to_op("H"), Some(Op::ToH));

        assert_eq!(action_to_op("LSTx"), Some(Op::LastX));
        assert_eq!(action_to_op("lastx"), Some(Op::LastX));
        assert_eq!(action_to_op("CLX"), Some(Op::ClearX));
        assert_eq!(action_to_op("clx"), Some(Op::ClearX));

        // 4 operazioni calcolo combinatorio, modulo e variazione percentuale (Fase 8q)
        assert_eq!(action_to_op("MOD"), Some(Op::Mod));
        assert_eq!(action_to_op("mod"), Some(Op::Mod));
        assert_eq!(action_to_op("nPr"), Some(Op::Perm));
        assert_eq!(action_to_op("npr"), Some(Op::Perm));
        assert_eq!(action_to_op("nCr"), Some(Op::Comb));
        assert_eq!(action_to_op("ncr"), Some(Op::Comb));
        assert_eq!(action_to_op("Δ%"), Some(Op::PercentChange));
        assert_eq!(action_to_op("dpct"), Some(Op::PercentChange));

        assert_eq!(action_to_op("0"), None);
        assert_eq!(action_to_op("enter"), None);
        assert_eq!(action_to_op("C"), None);
        assert_eq!(action_to_op("⌫"), None);
        assert_eq!(action_to_op("STO"), None);
        assert_eq!(action_to_op("RCL"), None);
        assert_eq!(action_to_op("2º"), None);
        assert_eq!(action_to_op("deg_rad_toggle"), None);
    }

    #[test]
    fn test_orange_operators() {
        let buttons = all_button_specs();
        let orange_titles: Vec<&str> = buttons
            .iter()
            .filter(|b| b.is_orange)
            .map(|b| b.title)
            .collect();

        assert_eq!(
            orange_titles,
            vec!["enter", "+", "−", "×", "÷"],
            "Esattamente i 5 operatori a destra devono essere arancioni"
        );
    }

    #[test]
    fn test_keypad_and_stack_geometry() {
        // Finestra standard, scientifica e programmatore
        assert_eq!(WINDOW_WIDTH_STANDARD, 444.0);
        assert_eq!(WINDOW_WIDTH_SCIENTIFIC, 528.0);
        assert_eq!(WINDOW_WIDTH_PROGRAMMER, 528.0);
        assert_eq!(WINDOW_HEIGHT_STANDARD, 660.0);
        assert_eq!(WINDOW_HEIGHT_SCIENTIFIC, 744.0);
        assert_eq!(WINDOW_HEIGHT_PROGRAMMER, 840.0);
        assert_eq!(WINDOW_HEIGHT, 660.0);

        // Colonne tastierino
        assert_eq!(KEYPAD_COLS_STANDARD, [16.0, 100.0, 184.0, 268.0, 352.0]);
        assert_eq!(
            KEYPAD_COLS_SCIENTIFIC,
            [16.0, 100.0, 184.0, 268.0, 352.0, 436.0]
        );

        // Dimensioni tastierino
        let keypad = keypad_button_specs(false);
        assert_eq!(keypad.len(), 25);
        for btn in &keypad {
            assert_eq!(btn.width, 76.0);
            assert_eq!(btn.height, 76.0);
            assert!(btn.y >= 16.0 && btn.y <= 352.0);
        }

        // Specifiche e geometria capsule (y = 440.0 in base, y = 524.0 in scientifica/programmatore)
        assert_eq!(CAPSULE_WIDTH, 40.0);
        assert_eq!(CAPSULE_HEIGHT, 28.0);
        assert_eq!(CAPSULE_FONT_SIZE, 12.0);

        let std_caps = capsule_button_specs(false);
        assert_eq!(std_caps.len(), 5);
        for cap in &std_caps {
            assert_eq!(cap.width, 40.0);
            assert_eq!(cap.height, 28.0);
            assert_eq!(cap.font_size, 12.0);
            assert_eq!(cap.y, 440.0);
            assert!(!cap.is_orange);
        }
        assert_eq!(std_caps[0].x, 16.0);
        assert_eq!(std_caps[4].x, 208.0);

        let sci_caps = capsule_button_specs(true);
        assert_eq!(sci_caps.len(), 5);
        for cap in &sci_caps {
            assert_eq!(cap.width, 40.0);
            assert_eq!(cap.height, 28.0);
            assert_eq!(cap.font_size, 12.0);
            assert_eq!(cap.y, 524.0);
        }
        assert_eq!(sci_caps[0].x, 184.0);
        assert_eq!(sci_caps[4].x, 376.0);

        // Commutatore dinamico accanto a Deg/Rad (x = 72)
        let prog_btn_w = toggle_button_width();
        let toggle_std = toggle_button_spec(ViewMode::Standard);
        assert_eq!(toggle_std.title, "Std");
        assert_eq!(toggle_std.width, prog_btn_w);
        assert_eq!(toggle_std.height, 24.0);
        assert_eq!(toggle_std.y, 484.0);
        assert_eq!(toggle_std.x, 72.0);

        let toggle_sci = toggle_button_spec(ViewMode::Scientific);
        assert_eq!(toggle_sci.title, "Sci");
        assert_eq!(toggle_sci.width, prog_btn_w);
        assert_eq!(toggle_sci.height, 24.0);
        assert_eq!(toggle_sci.y, 568.0);
        assert_eq!(toggle_sci.x, 72.0);

        let toggle_prog = toggle_button_spec(ViewMode::Programmer);
        assert_eq!(toggle_prog.title, "Prog");
        assert_eq!(toggle_prog.width, prog_btn_w);
        assert_eq!(toggle_prog.height, 24.0);
        assert_eq!(toggle_prog.y, 664.0);
        assert_eq!(toggle_prog.x, 72.0);

        // Tasto 2º (in scientifica sopra colonna scientifica a y = 524; in standard sopra la divisione a x = 268, y = 484)
        let second_sci = second_button_spec(true);
        assert_eq!(second_sci.title, "2º");
        assert_eq!(second_sci.x, 16.0);
        assert_eq!(second_sci.y, 524.0);
        assert_eq!(second_sci.width, 76.0);
        assert_eq!(second_sci.height, 28.0);

        let second_std = second_button_spec(false);
        assert_eq!(second_std.title, "2º");
        assert_eq!(second_std.x, 268.0);
        assert_eq!(second_std.y, 484.0);
        assert_eq!(second_std.width, 76.0);
        assert_eq!(second_std.height, 24.0);

        // 12 Tasti scientifici (2 colonne x 6 righe)
        let sci_btns = scientific_button_specs();
        assert_eq!(sci_btns.len(), 12);
        for btn in &sci_btns {
            assert_eq!(btn.width, 76.0);
            assert_eq!(btn.height, 76.0);
            assert!(btn.x == 16.0 || btn.x == 100.0);
            assert!(btn.y >= 16.0 && btn.y <= 436.0);
        }

        // 6 Tasti esadecimali A-F in colonna 1 (x = 100.0)
        let hex_btns = hex_button_specs();
        assert_eq!(hex_btns.len(), 6);
        for btn in &hex_btns {
            assert_eq!(btn.width, 76.0);
            assert_eq!(btn.height, 76.0);
            assert_eq!(btn.x, 100.0);
            assert!(btn.y >= 16.0 && btn.y <= 436.0);
        }

        // 9 Tasti operazioni sui bit in colonna 0 (x = 16.0)
        let bit_op_btns = bit_op_button_specs();
        assert_eq!(bit_op_btns.len(), 9);
        for btn in &bit_op_btns {
            assert_eq!(btn.width, 76.0);
            assert_eq!(btn.height, 42.0);
            assert_eq!(btn.x, 16.0);
            assert!(btn.y >= 66.0 && btn.y <= 466.0);
        }
    }

    #[test]
    fn test_key_to_action_mappings() {
        for c in '0'..='9' {
            let s = c.to_string();
            assert_eq!(key_to_action(&s), Some(s.as_str()));
        }
        assert_eq!(key_to_action(","), Some(","));
        assert_eq!(key_to_action("."), Some("."));
        assert_eq!(key_to_action("\r"), Some("enter"));
        assert_eq!(key_to_action("\n"), Some("enter"));
        assert_eq!(key_to_action("\u{3}"), Some("enter"));
        assert_eq!(key_to_action("+"), Some("+"));
        assert_eq!(key_to_action("-"), Some("−"));
        assert_eq!(key_to_action("*"), Some("×"));
        assert_eq!(key_to_action("/"), Some("÷"));
        assert_eq!(key_to_action("%"), Some("%"));
        assert_eq!(key_to_action("&"), Some("AND"));
        assert_eq!(key_to_action("|"), Some("OR"));
        assert_eq!(key_to_action("^"), Some("XOR"));
        assert_eq!(key_to_action("~"), Some("NOT"));
        assert_eq!(key_to_action("\u{1b}"), Some("C"));
        assert_eq!(key_to_action("\u{8}"), Some("⌫"));
        assert_eq!(key_to_action("\u{7f}"), Some("⌫"));
        assert_eq!(key_to_action("n"), Some("+/−"));
        assert_eq!(key_to_action("x"), Some("x↔y"));
        assert_eq!(key_to_action("l"), Some("LSTx"));
        assert_eq!(key_to_action("L"), Some("LSTx"));
        assert_eq!(key_to_action("d"), None);
        assert_eq!(key_to_action("D"), Some("drop"));
        assert_eq!(key_to_action("r"), Some("R↓"));
        assert_eq!(key_to_action("R"), Some("R↑"));
        assert_eq!(key_to_action("m"), Some("MOD"));
        assert_eq!(key_to_action("M"), Some("MOD"));
        assert_eq!(key_to_action("C"), Some("nCr"));
        assert_eq!(key_to_action("P"), Some("nPr"));

        assert_eq!(key_to_action("q"), None);
        assert_eq!(key_to_action("a"), None);
    }

    #[test]
    fn test_option_key_mappings() {
        // 12 funzioni scientifiche Livello 1
        assert_eq!(option_key_to_action("u"), Some("x²"));
        assert_eq!(option_key_to_action("U"), Some("x²"));
        assert_eq!(option_key_to_action("3"), Some("x³"));
        assert_eq!(option_key_to_action("w"), Some("xʸ"));
        assert_eq!(option_key_to_action("W"), Some("xʸ"));
        assert_eq!(option_key_to_action("d"), Some("10ˣ"));
        assert_eq!(option_key_to_action("D"), Some("10ˣ"));
        assert_eq!(option_key_to_action("x"), Some("eˣ"));
        assert_eq!(option_key_to_action("X"), Some("eˣ"));
        assert_eq!(option_key_to_action("s"), Some("sin"));
        assert_eq!(option_key_to_action("S"), Some("sin"));
        assert_eq!(option_key_to_action("c"), Some("cos"));
        assert_eq!(option_key_to_action("C"), Some("cos"));
        assert_eq!(option_key_to_action("t"), Some("tan"));
        assert_eq!(option_key_to_action("T"), Some("tan"));
        assert_eq!(option_key_to_action("h"), Some("sinh"));
        assert_eq!(option_key_to_action("H"), Some("sinh"));
        assert_eq!(option_key_to_action("o"), Some("cosh"));
        assert_eq!(option_key_to_action("O"), Some("cosh"));
        assert_eq!(option_key_to_action("z"), Some("tanh"));
        assert_eq!(option_key_to_action("Z"), Some("tanh"));
        assert_eq!(option_key_to_action("i"), Some("1/x"));
        assert_eq!(option_key_to_action("I"), Some("1/x"));

        // 12 funzioni scientifiche Livello 2
        assert_eq!(option_key_to_action("q"), Some("√x"));
        assert_eq!(option_key_to_action("Q"), Some("√x"));
        assert_eq!(option_key_to_action("b"), Some("∛x"));
        assert_eq!(option_key_to_action("B"), Some("∛x"));
        assert_eq!(option_key_to_action("y"), Some("ʸ√x"));
        assert_eq!(option_key_to_action("Y"), Some("ʸ√x"));
        assert_eq!(option_key_to_action("g"), Some("log"));
        assert_eq!(option_key_to_action("G"), Some("log"));
        assert_eq!(option_key_to_action("l"), Some("ln"));
        assert_eq!(option_key_to_action("L"), Some("ln"));
        assert_eq!(option_key_to_action("j"), Some("sin⁻¹"));
        assert_eq!(option_key_to_action("J"), Some("sin⁻¹"));
        assert_eq!(option_key_to_action("k"), Some("cos⁻¹"));
        assert_eq!(option_key_to_action("K"), Some("cos⁻¹"));
        assert_eq!(option_key_to_action("v"), Some("tan⁻¹"));
        assert_eq!(option_key_to_action("V"), Some("tan⁻¹"));
        assert_eq!(option_key_to_action("4"), Some("sinh⁻¹"));
        assert_eq!(option_key_to_action("5"), Some("cosh⁻¹"));
        assert_eq!(option_key_to_action("6"), Some("tanh⁻¹"));
        assert_eq!(option_key_to_action("f"), Some("x!"));
        assert_eq!(option_key_to_action("F"), Some("x!"));

        // Costanti e notazione (seconda funzione di 1 e 2, tasto EE)
        assert_eq!(option_key_to_action("p"), Some("π"));
        assert_eq!(option_key_to_action("P"), Some("π"));
        assert_eq!(option_key_to_action("e"), Some("e"));
        assert_eq!(option_key_to_action("E"), Some("e"));
        assert_eq!(option_key_to_action("n"), Some("EE"));
        assert_eq!(option_key_to_action("N"), Some("EE"));

        // 2 comandi di registro
        assert_eq!(option_key_to_action("m"), Some("STO"));
        assert_eq!(option_key_to_action("M"), Some("STO"));
        assert_eq!(option_key_to_action("r"), Some("RCL"));
        assert_eq!(option_key_to_action("R"), Some("RCL"));

        // Tasto 2º
        assert_eq!(option_key_to_action("2"), Some("2º"));

        // Commutatore gradi/radianti
        assert_eq!(option_key_to_action("a"), Some("deg_rad_toggle"));
        assert_eq!(option_key_to_action("A"), Some("deg_rad_toggle"));

        // Variazione percentuale (tasto Δ%, quinta colonna)
        assert_eq!(option_key_to_action("%"), Some("Δ%"));

        // Tasti non mappati
        assert_eq!(option_key_to_action("1"), None);
        assert_eq!(option_key_to_action("7"), None);
    }

    #[test]
    fn test_pending_state_machine() {
        // 1. STO -> cifra -> Command::Store(n)
        for digit in 0..=9 {
            let key = digit.to_string();
            let (outcome, next) = PendingState::Store.handle_key(&key).expect("gestito");
            assert_eq!(next, PendingState::None);
            assert_eq!(outcome, PendingOutcome::Execute(Command::Store(digit)));
        }

        // 2. STO -> operazione (+, -, *, /) -> cifra -> Command::StoreOp { op, register }
        let store_ops = [
            ("+", Op::Add),
            ("-", Op::Sub),
            ("−", Op::Sub),
            ("*", Op::Mul),
            ("×", Op::Mul),
            ("/", Op::Div),
            ("÷", Op::Div),
        ];
        for (sym, op) in store_ops {
            let (outcome, next) = PendingState::Store.handle_key(sym).expect("gestito");
            assert_eq!(outcome, PendingOutcome::Continue);
            assert_eq!(next, PendingState::StoreOp(op));

            // Dallo stato StoreOp: cifra -> Command::StoreOp
            for digit in 0..=9 {
                let key = digit.to_string();
                let (digit_outcome, digit_next) = next.handle_key(&key).expect("gestito");
                assert_eq!(digit_next, PendingState::None);
                assert_eq!(
                    digit_outcome,
                    PendingOutcome::Execute(Command::StoreOp {
                        op,
                        register: digit,
                    })
                );
            }

            // Dallo stato StoreOp: Esc ("C") -> annullata con azzeramento
            let (c_outcome, c_next) = next.handle_key("C").expect("gestito");
            assert_eq!(c_next, PendingState::None);
            assert_eq!(c_outcome, PendingOutcome::CancelAndClear);

            // Dallo stato StoreOp: altro tasto -> annullata e tasto ignorato
            for other in &["enter", "x↔y", "dup", "drop", "+", "q", "invalid"] {
                let (oth_outcome, oth_next) = next.handle_key(other).expect("gestito");
                assert_eq!(oth_next, PendingState::None);
                assert_eq!(oth_outcome, PendingOutcome::CancelAndIgnore);
            }
        }

        // 3. RCL -> cifra -> Command::Recall(n)
        for digit in 0..=9 {
            let key = digit.to_string();
            let (outcome, next) = PendingState::Recall.handle_key(&key).expect("gestito");
            assert_eq!(next, PendingState::None);
            assert_eq!(outcome, PendingOutcome::Execute(Command::Recall(digit)));
        }

        // 4. STO -> Esc ("C") -> annullata con azzeramento
        let (outcome, next) = PendingState::Store.handle_key("C").expect("gestito");
        assert_eq!(next, PendingState::None);
        assert_eq!(outcome, PendingOutcome::CancelAndClear);

        // RCL -> Esc ("C") -> annullata con azzeramento
        let (outcome, next) = PendingState::Recall.handle_key("C").expect("gestito");
        assert_eq!(next, PendingState::None);
        assert_eq!(outcome, PendingOutcome::CancelAndClear);

        // 5. STO -> altro tasto non operazione -> annullata e tasto ignorato
        for other in &["enter", "x↔y", "dup", "drop", "invalid", "q", "10"] {
            let (outcome, next) = PendingState::Store.handle_key(other).expect("gestito");
            assert_eq!(next, PendingState::None);
            assert_eq!(outcome, PendingOutcome::CancelAndIgnore);
        }

        // RCL -> altro tasto -> annullata e tasto ignorato
        for other in &[
            "+", "−", "×", "÷", "enter", "x↔y", "dup", "drop", "invalid", "q",
        ] {
            let (outcome, next) = PendingState::Recall.handle_key(other).expect("gestito");
            assert_eq!(next, PendingState::None);
            assert_eq!(outcome, PendingOutcome::CancelAndIgnore);
        }
    }

    #[test]
    fn test_commutatore_cycles_three_views() {
        let mut mode = ViewMode::Standard;
        assert!(!mode.is_scientific());
        assert!(!mode.is_programmer());
        assert_eq!(mode.window_width(), 444.0);
        assert_eq!(mode.window_height(), 660.0);
        let spec_std = toggle_button_spec(mode);
        assert_eq!(spec_std.title, "Std");
        assert_eq!(spec_std.x, 72.0);
        assert_eq!(spec_std.y, 484.0);
        assert_eq!(spec_std.height, 24.0);

        mode = mode.cycle();
        assert!(mode.is_scientific());
        assert!(!mode.is_programmer());
        assert_eq!(mode.window_width(), 528.0);
        assert_eq!(mode.window_height(), 744.0);
        let spec_sci = toggle_button_spec(mode);
        assert_eq!(spec_sci.title, "Sci");
        assert_eq!(spec_sci.x, 72.0);
        assert_eq!(spec_sci.y, 568.0);
        assert_eq!(spec_sci.height, 24.0);

        mode = mode.cycle();
        assert!(!mode.is_scientific());
        assert!(mode.is_programmer());
        assert_eq!(mode.window_width(), 528.0);
        assert_eq!(mode.window_height(), 840.0);
        let spec_prog = toggle_button_spec(mode);
        assert_eq!(spec_prog.title, "Prog");
        assert_eq!(spec_prog.x, 72.0);
        assert_eq!(spec_prog.y, 664.0);
        assert_eq!(spec_prog.height, 24.0);

        mode = mode.cycle();
        assert_eq!(mode, ViewMode::Standard);
        assert_eq!(mode.window_width(), 444.0);
        assert_eq!(mode.window_height(), 660.0);
        assert_eq!(toggle_button_spec(mode).title, "Std");
    }

    #[test]
    fn test_view_geometry_rules() {
        for mode in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            // 1. Per ogni vista: capsule_y == top_del_gruppo_piu_alto + 12
            let top_keypad = match mode {
                ViewMode::Standard => {
                    let k = keypad_button_specs(false);
                    k.iter().map(|b| b.y + b.height).fold(0.0, f64::max)
                }
                ViewMode::Scientific => {
                    let s = scientific_button_specs();
                    s.iter().map(|b| b.y + b.height).fold(0.0, f64::max)
                }
                ViewMode::Programmer => {
                    let h = hex_button_specs();
                    h.iter().map(|b| b.y + b.height).fold(0.0, f64::max)
                }
            };
            assert_eq!(
                mode.capsule_y(),
                top_keypad + 12.0,
                "Regola 1 fallita in {:?}: capsule_y ({}) != top_del_gruppo_piu_alto ({}) + 12",
                mode,
                mode.capsule_y(),
                top_keypad
            );
            let caps = capsule_button_specs(mode != ViewMode::Standard);
            assert_eq!(
                caps[0].y,
                mode.capsule_y(),
                "capsule_button_specs per {:?} non coincide con capsule_y",
                mode
            );

            // 2. Per ogni vista: display_y_bottom == top_del_gruppo_sotto + 12
            // Per Standard e Scientific il display sta 12pt sopra le capsule (capsule_y + 28 + 12)
            // Per Programmer i bit e i tasti base occupano spazio sotto il display (top base = 648),
            // quindi il display sta 12pt sopra i tasti base (648 + 12 = 660)
            let expected_display_bottom = match mode {
                ViewMode::Standard | ViewMode::Scientific => {
                    mode.capsule_y() + CAPSULE_HEIGHT + 12.0
                }
                ViewMode::Programmer => {
                    let base_specs = base_button_specs();
                    let base_top = base_specs
                        .iter()
                        .map(|b| b.y + b.height)
                        .fold(0.0, f64::max);
                    base_top + 12.0
                }
            };
            assert_eq!(
                mode.display_base_y(),
                expected_display_bottom,
                "Regola 2 fallita in {:?}: display_base_y ({}) != atteso ({})",
                mode,
                mode.display_base_y(),
                expected_display_bottom
            );

            // 3. Per ogni vista: window_height == display_y_top + 31 + 56
            let display_rows = mode.display_rows();
            let display_y_top = display_rows[3];
            assert_eq!(
                mode.window_height(),
                display_y_top + 31.0 + 56.0,
                "Regola 3 fallita in {:?}: window_height ({}) != display_y_top ({}) + 31 + 56",
                mode,
                mode.window_height(),
                display_y_top
            );
        }
    }

    #[test]
    fn test_scientific_attributed_title_font_sizes_and_colors() {
        let expected_yellow = NSColor::systemYellowColor()
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("sRGB system yellow");

        let expected_light_ochre = second_label_light_color()
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("sRGB light second label");

        for is_dark in [false, true] {
            let (expected_r, expected_g, expected_b, expected_rest_alpha) = if is_dark {
                (
                    expected_yellow.redComponent(),
                    expected_yellow.greenComponent(),
                    expected_yellow.blueComponent(),
                    DARK_SECOND_REST_ALPHA,
                )
            } else {
                (
                    expected_light_ochre.redComponent(),
                    expected_light_ochre.greenComponent(),
                    expected_light_ochre.blueComponent(),
                    LIGHT_SECOND_REST_ALPHA,
                )
            };

            for slot in &SCI_SLOTS {
                let top_len = NSString::from_str(slot.level2_title).length();
                let bot_start = top_len + 1; // dopo il carattere '\n'

                // --- STATO 1: A riposo (is_second == false) ---
                let title_rest = make_scientific_attributed_title(
                    slot.level2_title,
                    slot.level1_title,
                    false,
                    is_dark,
                );

                // Secondaria (top, range 0..top_len):
                // - font dimensione 14.0 regolare
                // - colore conforme all'apparenza (attenuato in scuro, pieno in chiaro)
                let font_top_rest = font_at_index(&title_rest, 0);
                assert_eq!(
                    font_top_rest.pointSize(),
                    14.0,
                    "Font secondaria a riposo per '{}' deve essere 14 pt",
                    slot.level2_title
                );

                let color_top_rest = color_at_index(&title_rest, 0)
                    .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                    .expect("sRGB secondaria a riposo");
                assert!(
                    (color_top_rest.redComponent() - expected_r).abs() < 1e-4,
                    "Colore R secondaria errato a riposo per '{}' (dark={}): {} != {}",
                    slot.level2_title,
                    is_dark,
                    color_top_rest.redComponent(),
                    expected_r
                );
                assert!(
                    (color_top_rest.greenComponent() - expected_g).abs() < 1e-4,
                    "Colore G secondaria errato a riposo per '{}' (dark={}): {} != {}",
                    slot.level2_title,
                    is_dark,
                    color_top_rest.greenComponent(),
                    expected_g
                );
                assert!(
                    (color_top_rest.blueComponent() - expected_b).abs() < 1e-4,
                    "Colore B secondaria errato a riposo per '{}' (dark={}): {} != {}",
                    slot.level2_title,
                    is_dark,
                    color_top_rest.blueComponent(),
                    expected_b
                );
                assert!(
                    (color_top_rest.alphaComponent() - expected_rest_alpha).abs() < 1e-3,
                    "Opacità secondaria a riposo deve essere {} (trovato {}) per '{}' (dark={})",
                    expected_rest_alpha,
                    color_top_rest.alphaComponent(),
                    slot.level2_title,
                    is_dark
                );

                // Principale (bot, range bot_start..):
                // - font dimensione 21.0
                // - colore principale pieno (opacità 1.0)
                let font_bot_rest = font_at_index(&title_rest, bot_start);
                assert_eq!(
                    font_bot_rest.pointSize(),
                    21.0,
                    "Font principale a riposo per '{}' deve essere 21 pt",
                    slot.level1_title
                );

                let color_bot_rest = color_at_index(&title_rest, bot_start)
                    .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                    .expect("sRGB principale a riposo");
                let expected_label_rest = NSColor::labelColor()
                    .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                    .expect("sRGB labelColor a riposo");
                assert!(
                    (color_bot_rest.alphaComponent() - expected_label_rest.alphaComponent()).abs()
                        < 1e-3,
                    "Opacità principale a riposo deve corrispondere a labelColor ({}) per '{}'",
                    expected_label_rest.alphaComponent(),
                    slot.level1_title
                );

                // --- STATO 2: Attivo (is_second == true) ---
                let title_active = make_scientific_attributed_title(
                    slot.level2_title,
                    slot.level1_title,
                    true,
                    is_dark,
                );

                // Secondaria (top):
                // - font dimensione 14.0 in grassetto
                // - colore conforme all'apparenza pieno (opacità 1.0)
                let font_top_active = font_at_index(&title_active, 0);
                assert_eq!(
                    font_top_active.pointSize(),
                    14.0,
                    "Font secondaria attiva per '{}' deve essere 14 pt",
                    slot.level2_title
                );

                let color_top_active = color_at_index(&title_active, 0)
                    .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                    .expect("sRGB secondaria attiva");
                assert!(
                    (color_top_active.redComponent() - expected_r).abs() < 1e-4,
                    "Colore R secondaria errato attivo per '{}' (dark={}): {} != {}",
                    slot.level2_title,
                    is_dark,
                    color_top_active.redComponent(),
                    expected_r
                );
                assert!(
                    (color_top_active.greenComponent() - expected_g).abs() < 1e-4,
                    "Colore G secondaria errato attivo per '{}' (dark={}): {} != {}",
                    slot.level2_title,
                    is_dark,
                    color_top_active.greenComponent(),
                    expected_g
                );
                assert!(
                    (color_top_active.blueComponent() - expected_b).abs() < 1e-4,
                    "Colore B secondaria errato attivo per '{}' (dark={}): {} != {}",
                    slot.level2_title,
                    is_dark,
                    color_top_active.blueComponent(),
                    expected_b
                );
                assert!(
                    (color_top_active.alphaComponent() - 1.0).abs() < 1e-3,
                    "Opacità secondaria attiva deve essere 1.0 (piena enfasi) per '{}'",
                    slot.level2_title
                );

                // Principale (bot):
                // - font dimensione 21.0
                // - colore principale attenuato (~45% opacità)
                let font_bot_active = font_at_index(&title_active, bot_start);
                assert_eq!(
                    font_bot_active.pointSize(),
                    21.0,
                    "Font principale attiva per '{}' deve essere 21 pt",
                    slot.level1_title
                );

                let color_bot_active = color_at_index(&title_active, bot_start)
                    .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                    .expect("sRGB principale attiva");
                assert!(
                    (color_bot_active.alphaComponent() - 0.45).abs() < 1e-3,
                    "Opacità principale attiva deve essere ~45% (attenuata) per '{}'",
                    slot.level1_title
                );

                // Scambio netto di attenuazione tra i due stati in scuro
                if is_dark {
                    assert!(
                        color_top_active.alphaComponent() > color_top_rest.alphaComponent(),
                        "Secondaria attiva (piena) deve avere opacità maggiore di quella a riposo per '{}'",
                        slot.level2_title
                    );
                }
                assert!(
                    color_bot_rest.alphaComponent() > color_bot_active.alphaComponent(),
                    "Principale a riposo (piena) deve avere opacità maggiore di quella attiva per '{}'",
                    slot.level1_title
                );
            }
        }
    }

    #[test]
    fn test_scientific_attributed_title_dimensions_and_fit() {
        for slot in &SCI_SLOTS {
            for is_second in [false, true] {
                for is_dark in [false, true] {
                    let attr = make_scientific_attributed_title(
                        slot.level2_title,
                        slot.level1_title,
                        is_second,
                        is_dark,
                    );
                    let sz = attr.size();
                    // Ogni tasto scientifico ha larghezza 76.0 e altezza 76.0
                    assert!(
                        sz.width <= 76.0,
                        "Etichetta '{} / {}' (second={}, dark={}) eccede larghezza 76.0: {:.1}",
                        slot.level2_title,
                        slot.level1_title,
                        is_second,
                        is_dark,
                        sz.width
                    );
                    assert!(
                        sz.height <= 76.0,
                        "Etichetta '{} / {}' (second={}, dark={}) eccede altezza 76.0: {:.1}",
                        slot.level2_title,
                        slot.level1_title,
                        is_second,
                        is_dark,
                        sz.height
                    );
                }
            }
        }
    }

    #[test]
    fn test_scientific_secondary_label_contrast_wcag_aa() {
        for slot in &SCI_SLOTS {
            // 1. Apparenza chiara, a riposo: colore attenuato contro #F2F2F2 -> >= 4.5
            let title_light_rest = make_scientific_attributed_title(
                slot.level2_title,
                slot.level1_title,
                false,
                false,
            );
            let color_light_rest = color_at_index(&title_light_rest, 0)
                .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                .expect("sRGB per colore secondaria in tema chiaro a riposo");
            let (comp_r_lr, comp_g_lr, comp_b_lr) = composite_over(
                color_light_rest.redComponent(),
                color_light_rest.greenComponent(),
                color_light_rest.blueComponent(),
                color_light_rest.alphaComponent(),
                LIGHT_BUTTON_BG_RED,
                LIGHT_BUTTON_BG_GREEN,
                LIGHT_BUTTON_BG_BLUE,
            );
            let lum_comp_lr = relative_luminance(comp_r_lr, comp_g_lr, comp_b_lr);
            let lum_bg_l = relative_luminance(
                LIGHT_BUTTON_BG_RED,
                LIGHT_BUTTON_BG_GREEN,
                LIGHT_BUTTON_BG_BLUE,
            );
            let cr_light_rest = wcag_contrast_ratio(lum_comp_lr, lum_bg_l);

            // 2. Apparenza scura, a riposo: colore attenuato contro #3A3A3C -> >= 4.5
            let title_dark_rest =
                make_scientific_attributed_title(slot.level2_title, slot.level1_title, false, true);
            let color_dark_rest = color_at_index(&title_dark_rest, 0)
                .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                .expect("sRGB per colore secondaria in tema scuro a riposo");
            let (comp_r_dr, comp_g_dr, comp_b_dr) = composite_over(
                color_dark_rest.redComponent(),
                color_dark_rest.greenComponent(),
                color_dark_rest.blueComponent(),
                color_dark_rest.alphaComponent(),
                DARK_BUTTON_BG_RED,
                DARK_BUTTON_BG_GREEN,
                DARK_BUTTON_BG_BLUE,
            );
            let lum_comp_dr = relative_luminance(comp_r_dr, comp_g_dr, comp_b_dr);
            let lum_bg_d = relative_luminance(
                DARK_BUTTON_BG_RED,
                DARK_BUTTON_BG_GREEN,
                DARK_BUTTON_BG_BLUE,
            );
            let cr_dark_rest = wcag_contrast_ratio(lum_comp_dr, lum_bg_d);

            // 3. Apparenza chiara, attivo (non attenuato) contro #F2F2F2 -> >= 4.5
            let title_light_active =
                make_scientific_attributed_title(slot.level2_title, slot.level1_title, true, false);
            let color_light_active = color_at_index(&title_light_active, 0)
                .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                .expect("sRGB per colore secondaria in tema chiaro attivo");
            let (comp_r_la, comp_g_la, comp_b_la) = composite_over(
                color_light_active.redComponent(),
                color_light_active.greenComponent(),
                color_light_active.blueComponent(),
                color_light_active.alphaComponent(),
                LIGHT_BUTTON_BG_RED,
                LIGHT_BUTTON_BG_GREEN,
                LIGHT_BUTTON_BG_BLUE,
            );
            let lum_comp_la = relative_luminance(comp_r_la, comp_g_la, comp_b_la);
            let cr_light_active = wcag_contrast_ratio(lum_comp_la, lum_bg_l);

            // 4. Apparenza scura, attivo (non attenuato) contro #3A3A3C -> >= 4.5
            let title_dark_active =
                make_scientific_attributed_title(slot.level2_title, slot.level1_title, true, true);
            let color_dark_active = color_at_index(&title_dark_active, 0)
                .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                .expect("sRGB per colore secondaria in tema scuro attivo");
            let (comp_r_da, comp_g_da, comp_b_da) = composite_over(
                color_dark_active.redComponent(),
                color_dark_active.greenComponent(),
                color_dark_active.blueComponent(),
                color_dark_active.alphaComponent(),
                DARK_BUTTON_BG_RED,
                DARK_BUTTON_BG_GREEN,
                DARK_BUTTON_BG_BLUE,
            );
            let lum_comp_da = relative_luminance(comp_r_da, comp_g_da, comp_b_da);
            let cr_dark_active = wcag_contrast_ratio(lum_comp_da, lum_bg_d);

            if slot.level2_title == SCI_SLOTS[0].level2_title {
                println!(
                    "Contrasto misurato (WCAG 2.1) per '{}' [L2: {}, L1: {}]:",
                    slot.level2_title, slot.level2_title, slot.level1_title
                );
                println!("  1. Chiaro a riposo: {:.2}:1", cr_light_rest);
                println!("  2. Scuro a riposo:  {:.2}:1", cr_dark_rest);
                println!("  3. Chiaro attivo:   {:.2}:1", cr_light_active);
                println!("  4. Scuro attivo:    {:.2}:1", cr_dark_active);
            }

            assert!(
                cr_light_rest >= 4.5,
                "Contrasto tema chiaro a riposo per '{}' ({:.2}:1) deve essere >= 4.5",
                slot.level2_title,
                cr_light_rest
            );
            assert!(
                cr_dark_rest >= 4.5,
                "Contrasto tema scuro a riposo per '{}' ({:.2}:1) deve essere >= 4.5",
                slot.level2_title,
                cr_dark_rest
            );
            assert!(
                cr_light_active >= 4.5,
                "Contrasto tema chiaro attivo per '{}' ({:.2}:1) deve essere >= 4.5",
                slot.level2_title,
                cr_light_active
            );
            assert!(
                cr_dark_active >= 4.5,
                "Contrasto tema scuro attivo per '{}' ({:.2}:1) deve essere >= 4.5",
                slot.level2_title,
                cr_dark_active
            );
        }
    }

    #[test]
    fn test_view_mode_string_roundtrip_and_unknown_fallback() {
        // Roundtrip per tutti e tre i valori
        for mode in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            let s = mode.as_str();
            let parsed = ViewMode::from_str_lossy(s);
            assert_eq!(
                parsed, mode,
                "Roundtrip fallito per {mode:?} con stringa '{s}'"
            );
        }

        // Varianti case-insensitive e abbreviazioni
        assert_eq!(ViewMode::from_str_lossy("Standard"), ViewMode::Standard);
        assert_eq!(ViewMode::from_str_lossy("SCIENTIFIC"), ViewMode::Scientific);
        assert_eq!(ViewMode::from_str_lossy("sci"), ViewMode::Scientific);
        assert_eq!(ViewMode::from_str_lossy("Programmer"), ViewMode::Programmer);
        assert_eq!(ViewMode::from_str_lossy("prog"), ViewMode::Programmer);

        // Stringhe ignote, vuote o con caratteri non validi ricadono sempre su Standard
        assert_eq!(ViewMode::from_str_lossy("ignoto"), ViewMode::Standard);
        assert_eq!(ViewMode::from_str_lossy(""), ViewMode::Standard);
        assert_eq!(ViewMode::from_str_lossy("   "), ViewMode::Standard);
        assert_eq!(
            ViewMode::from_str_lossy("scientific_extra"),
            ViewMode::Standard
        );
        assert_eq!(ViewMode::from_str_lossy("12345"), ViewMode::Standard);
    }

    #[test]
    fn test_angle_mode_and_base_string_roundtrip_and_fallback() {
        // AngleMode roundtrip
        for mode in [AngleMode::Deg, AngleMode::Rad, AngleMode::Grad] {
            let s = angle_mode_as_str(mode);
            let parsed = angle_mode_from_str_lossy(s);
            assert_eq!(parsed, mode);
        }
        assert_eq!(angle_mode_from_str_lossy("grad"), AngleMode::Grad);
        assert_eq!(angle_mode_from_str_lossy("grd"), AngleMode::Grad);
        assert_eq!(
            angle_mode_from_str_lossy("gradi centesimali"),
            AngleMode::Grad
        );
        assert_eq!(angle_mode_from_str_lossy("unknown"), AngleMode::Deg);
        assert_eq!(angle_mode_from_str_lossy(""), AngleMode::Deg);
        assert_eq!(angle_mode_from_str_lossy("   "), AngleMode::Deg);

        // Base roundtrip
        for base in [Base::Hex, Base::Dec, Base::Oct, Base::Bin] {
            let s = base_as_str(base);
            let parsed = base_from_str_lossy(s);
            assert_eq!(parsed, base);
        }
        assert_eq!(base_from_str_lossy("unknown"), Base::Dec);
        assert_eq!(base_from_str_lossy(""), Base::Dec);
        assert_eq!(base_from_str_lossy("   "), Base::Dec);
    }

    /// Guardia RAII che rimuove la suite isolata del thread corrente
    /// (`removePersistentDomainForName`) quando esce dallo scope, anche in caso di panic,
    /// garantendo che non resti alcuna traccia nelle preferenze persistenti.
    struct SuiteCleanupGuard {
        suite_ns: Retained<NSString>,
        suite_name: String,
    }

    impl Drop for SuiteCleanupGuard {
        fn drop(&mut self) {
            let defaults = prefs_store();
            defaults.removePersistentDomainForName(&self.suite_ns);
            if let Some(home) = std::env::var_os("HOME") {
                let plist_path = std::path::PathBuf::from(home)
                    .join("Library/Preferences")
                    .join(format!("{}.plist", self.suite_name));
                let _ = std::fs::remove_file(plist_path);
            }
        }
    }

    /// Elimina qualsiasi file `.plist` residuo generato dai test in `~/Library/Preferences`.
    /// Agisce unicamente sui file che iniziano per `it.smanelli.rpn.tests.` e terminano per `.plist`,
    /// preservando rigorosamente le preferenze dell'applicazione `it.smanelli.rpn.plist`.
    fn cleanup_all_test_plists() {
        if let Some(home) = std::env::var_os("HOME") {
            let prefs_dir = std::path::PathBuf::from(home).join("Library/Preferences");
            if let Ok(entries) = std::fs::read_dir(prefs_dir) {
                for entry in entries.flatten() {
                    if let Some(name) = entry.file_name().to_str()
                        && name.starts_with("it.smanelli.rpn.tests.")
                        && name.ends_with(".plist")
                    {
                        let _ = std::fs::remove_file(entry.path());
                    }
                }
            }
        }
    }

    /// Helper unico per l'esecuzione di test che interagiscono con le preferenze:
    /// azzera la suite dedicata del thread all'inizio (partendo da uno stato noto e pulito)
    /// ed elimina il dominio persistente al termine dell'esecuzione tramite `SuiteCleanupGuard`.
    fn with_prefs<T>(f: impl FnOnce() -> T) -> T {
        let suite_name = test_suite_name();
        let suite_ns = NSString::from_str(&suite_name);
        let defaults = prefs_store();
        // Azzera la suite all'inizio per garantire uno stato noto privo di residui precedenti
        defaults.removePersistentDomainForName(&suite_ns);
        let _cleanup = SuiteCleanupGuard {
            suite_ns,
            suite_name,
        };
        f()
    }

    #[test]
    fn test_with_prefs_thread_isolation() {
        const NUM_THREADS: usize = 8;
        const ITERATIONS: usize = 30;

        let barrier = Arc::new(Barrier::new(NUM_THREADS));
        let mut handles = Vec::new();

        for i in 0..NUM_THREADS {
            let barrier = Arc::clone(&barrier);
            handles.push(thread::spawn(move || {
                with_prefs(|| {
                    let expected_view = match i % 3 {
                        0 => ViewMode::Standard,
                        1 => ViewMode::Scientific,
                        _ => ViewMode::Programmer,
                    };
                    let expected_angle = match i % 3 {
                        0 => AngleMode::Deg,
                        1 => AngleMode::Rad,
                        _ => AngleMode::Grad,
                    };
                    let expected_base = match i % 4 {
                        0 => Base::Hex,
                        1 => Base::Dec,
                        2 => Base::Oct,
                        _ => Base::Bin,
                    };
                    let expected_appearance = match i % 3 {
                        0 => AppearanceMode::System,
                        1 => AppearanceMode::Light,
                        _ => AppearanceMode::Dark,
                    };

                    // Sincronizza tutti i thread per iniziare i cicli concorrenti allo stesso istante
                    barrier.wait();

                    for _ in 0..ITERATIONS {
                        save_pref_view_mode(expected_view);
                        save_pref_angle_mode(expected_angle);
                        save_pref_programmer_base(expected_base);
                        save_pref_appearance(expected_appearance);

                        // Cede il controllo per favorire l'interleaving con gli altri thread
                        thread::yield_now();

                        assert_eq!(
                            load_pref_view_mode(),
                            expected_view,
                            "Isolamento ViewMode violato per thread {i}"
                        );
                        assert_eq!(
                            load_pref_angle_mode(),
                            expected_angle,
                            "Isolamento AngleMode violato per thread {i}"
                        );
                        assert_eq!(
                            load_pref_programmer_base(),
                            expected_base,
                            "Isolamento Base violato per thread {i}"
                        );
                        assert_eq!(
                            load_pref_appearance(),
                            expected_appearance,
                            "Isolamento AppearanceMode violato per thread {i}"
                        );
                    }
                });
            }));
        }

        for handle in handles {
            handle.join().expect("thread join riuscito");
        }
        cleanup_all_test_plists();
    }

    #[test]
    fn test_tests_never_touch_real_user_defaults() {
        use objc2_foundation::NSUserDefaults;

        cleanup_all_test_plists();

        // Verifica che nei test test_suite_name() sia un dominio dedicato distinto da quello dell'app
        let suite = test_suite_name();
        assert!(
            suite.starts_with("it.smanelli.rpn.tests."),
            "La suite di test deve essere isolata e iniziare per 'it.smanelli.rpn.tests.', trovato: {suite}"
        );
        assert_ne!(
            suite, "it.smanelli.rpn",
            "La suite di test non deve coincidere con il dominio dell'app"
        );

        // Fotografa il valore corrente in standardUserDefaults per verificare l'invarianza
        let std_defaults = NSUserDefaults::standardUserDefaults();
        let key_view = NSString::from_str(PREF_KEY_VIEW_MODE);
        let orig_val = std_defaults.stringForKey(&key_view).map(|s| s.to_string());

        with_prefs(|| {
            // Sceglie un valore diverso da quello originario
            let test_val = if orig_val.as_deref() == Some("scientific") {
                ViewMode::Programmer
            } else {
                ViewMode::Scientific
            };

            save_pref_view_mode(test_val);
            assert_eq!(load_pref_view_mode(), test_val);

            // Verifica che standardUserDefaults non sia stato intaccato
            let current_std_val = std_defaults.stringForKey(&key_view).map(|s| s.to_string());
            assert_eq!(
                current_std_val, orig_val,
                "save_pref_view_mode ha alterato standardUserDefaults!"
            );
        });
    }

    #[test]
    fn test_nsuserdefaults_persistence_roundtrip() {
        with_prefs(|| {
            // Salva e rilegge ViewMode
            for mode in [
                ViewMode::Standard,
                ViewMode::Scientific,
                ViewMode::Programmer,
            ] {
                save_pref_view_mode(mode);
                let loaded = load_pref_view_mode();
                assert_eq!(
                    loaded, mode,
                    "Salvataggio e lettura ViewMode fallito per {mode:?}"
                );
            }

            // Salva e rilegge AngleMode
            for angle in [AngleMode::Deg, AngleMode::Rad, AngleMode::Grad] {
                save_pref_angle_mode(angle);
                let loaded = load_pref_angle_mode();
                assert_eq!(
                    loaded, angle,
                    "Salvataggio e lettura AngleMode fallito per {angle:?}"
                );
            }

            // Salva e rilegge Base
            for base in [Base::Hex, Base::Dec, Base::Oct, Base::Bin] {
                save_pref_programmer_base(base);
                let loaded = load_pref_programmer_base();
                assert_eq!(
                    loaded, base,
                    "Salvataggio e lettura Base fallito per {base:?}"
                );
            }

            // Salva e rilegge AppearanceMode
            for app_mode in [
                AppearanceMode::System,
                AppearanceMode::Light,
                AppearanceMode::Dark,
            ] {
                save_pref_appearance(app_mode);
                let loaded = load_pref_appearance();
                assert_eq!(
                    loaded, app_mode,
                    "Salvataggio e lettura AppearanceMode fallito per {app_mode:?}"
                );
            }
        });
    }

    #[test]
    fn test_appearance_mode_string_roundtrip_and_unknown_fallback() {
        for mode in [
            AppearanceMode::System,
            AppearanceMode::Light,
            AppearanceMode::Dark,
        ] {
            let s = mode.as_str();
            let parsed = AppearanceMode::from_str_lossy(s);
            assert_eq!(
                parsed, mode,
                "Roundtrip fallito per {mode:?} con stringa '{s}'"
            );
        }

        // Varianti case-insensitive e alias italiani
        assert_eq!(
            AppearanceMode::from_str_lossy("System"),
            AppearanceMode::System
        );
        assert_eq!(
            AppearanceMode::from_str_lossy("SYSTEM"),
            AppearanceMode::System
        );
        assert_eq!(
            AppearanceMode::from_str_lossy("Light"),
            AppearanceMode::Light
        );
        assert_eq!(
            AppearanceMode::from_str_lossy("LIGHT"),
            AppearanceMode::Light
        );
        assert_eq!(
            AppearanceMode::from_str_lossy("chiaro"),
            AppearanceMode::Light
        );
        assert_eq!(
            AppearanceMode::from_str_lossy("Chiaro"),
            AppearanceMode::Light
        );
        assert_eq!(AppearanceMode::from_str_lossy("Dark"), AppearanceMode::Dark);
        assert_eq!(AppearanceMode::from_str_lossy("DARK"), AppearanceMode::Dark);
        assert_eq!(
            AppearanceMode::from_str_lossy("scuro"),
            AppearanceMode::Dark
        );
        assert_eq!(
            AppearanceMode::from_str_lossy("Scuro"),
            AppearanceMode::Dark
        );

        // Stringhe ignote o vuote ricadono su System
        assert_eq!(
            AppearanceMode::from_str_lossy("unknown"),
            AppearanceMode::System
        );
        assert_eq!(AppearanceMode::from_str_lossy(""), AppearanceMode::System);
        assert_eq!(
            AppearanceMode::from_str_lossy("   "),
            AppearanceMode::System
        );
        assert_eq!(
            AppearanceMode::from_str_lossy("xyz"),
            AppearanceMode::System
        );
        assert_eq!(
            AppearanceMode::from_str_lossy("123"),
            AppearanceMode::System
        );
    }

    #[test]
    fn test_appearance_mode_cycle_and_menu_titles() {
        // Verifica ciclo a tre stati: Sistema -> Chiaro -> Scuro -> Sistema
        let s0 = AppearanceMode::System;
        let s1 = s0.cycle();
        assert_eq!(s1, AppearanceMode::Light);
        let s2 = s1.cycle();
        assert_eq!(s2, AppearanceMode::Dark);
        let s3 = s2.cycle();
        assert_eq!(s3, AppearanceMode::System);

        // Verifica titoli della voce di menu nei tre stati
        assert_eq!(AppearanceMode::System.menu_title(), "Aspetto: Sistema");
        assert_eq!(AppearanceMode::Light.menu_title(), "Aspetto: Chiaro");
        assert_eq!(AppearanceMode::Dark.menu_title(), "Aspetto: Scuro");
    }

    #[test]
    fn test_appearance_menu_item_attributes() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let title = NSString::from_str(AppearanceMode::System.menu_title());
        let item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                &title,
                Some(sel!(toggleAppearance:)),
                ns_string!("t"),
            )
        };
        item.setKeyEquivalentModifierMask(
            NSEventModifierFlags::Command | NSEventModifierFlags::Shift,
        );

        assert_eq!(item.title().to_string(), "Aspetto: Sistema");
        assert_eq!(item.keyEquivalent().to_string(), "t");
        let mask = item.keyEquivalentModifierMask();
        assert!(mask.contains(NSEventModifierFlags::Command));
        assert!(mask.contains(NSEventModifierFlags::Shift));
        assert_eq!(item.action(), Some(sel!(toggleAppearance:)));
    }

    #[test]
    fn test_second_button_active_color_differs_by_appearance() {
        let aqua =
            unsafe { NSAppearance::appearanceNamed(NSAppearanceNameAqua) }.expect("apparenza Aqua");
        let dark_aqua = unsafe { NSAppearance::appearanceNamed(NSAppearanceNameDarkAqua) }
            .expect("apparenza DarkAqua");

        let color_light = second_button_active_color_for_appearance(&aqua)
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("sRGB per apparenza chiara");
        let color_dark = second_button_active_color_for_appearance(&dark_aqua)
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("sRGB per apparenza scura");

        let r_light = color_light.redComponent();
        let r_dark = color_dark.redComponent();
        let g_light = color_light.greenComponent();
        let g_dark = color_dark.greenComponent();
        let b_light = color_light.blueComponent();
        let b_dark = color_dark.blueComponent();

        // Verifica che il colore calcolato sotto le due apparenze differisca
        assert!(
            (r_light - r_dark).abs() > 0.05
                || (g_light - g_dark).abs() > 0.05
                || (b_light - b_dark).abs() > 0.05,
            "Il colore scelto per il 2º attivo deve differire fra apparenza chiara ({r_light}) e scura ({r_dark})"
        );

        // Verifica corrispondenza componenti della variante scura (#1e1e1e)
        assert!((r_dark - DARK_SECOND_RED).abs() < 1e-3);
        assert!((g_dark - DARK_SECOND_GREEN).abs() < 1e-3);
        assert!((b_dark - DARK_SECOND_BLUE).abs() < 1e-3);

        // Verifica corrispondenza componenti della variante chiara (#424242)
        assert!((r_light - LIGHT_SECOND_ACTIVE_RED).abs() < 1e-3);
        assert!((g_light - LIGHT_SECOND_ACTIVE_GREEN).abs() < 1e-3);
        assert!((b_light - LIGHT_SECOND_ACTIVE_BLUE).abs() < 1e-3);
    }

    #[test]
    fn test_second_label_color_differs_by_appearance() {
        let aqua =
            unsafe { NSAppearance::appearanceNamed(NSAppearanceNameAqua) }.expect("apparenza Aqua");
        let dark_aqua = unsafe { NSAppearance::appearanceNamed(NSAppearanceNameDarkAqua) }
            .expect("apparenza DarkAqua");

        let color_light = second_label_color_for_appearance(&aqua)
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("sRGB etichetta secondaria per apparenza chiara");
        let color_dark = second_label_color_for_appearance(&dark_aqua)
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("sRGB etichetta secondaria per apparenza scura");

        let r_light = color_light.redComponent();
        let r_dark = color_dark.redComponent();
        let g_light = color_light.greenComponent();
        let g_dark = color_dark.greenComponent();
        let b_light = color_light.blueComponent();
        let b_dark = color_dark.blueComponent();

        // Verifica che il colore calcolato sotto le due apparenze differisca
        assert!(
            (r_light - r_dark).abs() > 0.05
                || (g_light - g_dark).abs() > 0.05
                || (b_light - b_dark).abs() > 0.05,
            "Il colore scelto per l'etichetta 2º deve differire fra apparenza chiara ({r_light}) e scura ({r_dark})"
        );

        // Verifica corrispondenza componenti della variante chiara (#856900)
        assert!((r_light - LIGHT_SECOND_LABEL_RED).abs() < 1e-3);
        assert!((g_light - LIGHT_SECOND_LABEL_GREEN).abs() < 1e-3);
        assert!((b_light - LIGHT_SECOND_LABEL_BLUE).abs() < 1e-3);
    }

    #[test]
    fn test_controller_appearance_toggle_cycle() {
        with_prefs(|| {
            let mtm = unsafe { MainThreadMarker::new_unchecked() };
            let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
            let font = NSFont::monospacedSystemFontOfSize_weight(22.0, weight);
            let display_x = create_display_row(
                NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(100.0, 31.0)),
                &font,
                mtm,
            );
            let display_y = create_display_row(
                NSRect::new(NSPoint::new(0.0, 31.0), NSSize::new(100.0, 31.0)),
                &font,
                mtm,
            );
            let display_z = create_display_row(
                NSRect::new(NSPoint::new(0.0, 62.0), NSSize::new(100.0, 31.0)),
                &font,
                mtm,
            );
            let display_t = create_display_row(
                NSRect::new(NSPoint::new(0.0, 93.0), NSSize::new(100.0, 31.0)),
                &font,
                mtm,
            );

            let controller = RpnController::new(
                [display_x, display_y, display_z, display_t],
                ViewMode::Standard,
                AngleMode::Deg,
                Base::Dec,
                AppearanceMode::System,
                DisplayStyle::default(),
                mtm,
            );

            let menu_item = NSMenuItem::new(mtm);
            menu_item.setTitle(&NSString::from_str(AppearanceMode::System.menu_title()));
            let dummy_btn = NSButton::new(mtm);
            controller.attach_views(AttachedViews {
                window: None,
                toggle_button: dummy_btn.clone(),
                second_button: dummy_btn.clone(),
                angle_button: dummy_btn.clone(),
                scientific_buttons: Vec::new(),
                keypad_buttons: Vec::new(),
                capsule_buttons: Vec::new(),
                separators: Vec::new(),
                programmer_hex_buttons: Vec::new(),
                programmer_bit_op_buttons: Vec::new(),
                programmer_base_buttons: Vec::new(),
                programmer_bit_buttons: Vec::new(),
                view_mode_menu_item: None,
                appearance_menu_item: Some(menu_item.clone()),
            });

            // Assicura lo stato iniziale per il test (ripristinato poi da with_prefs)
            save_pref_appearance(AppearanceMode::System);

            // 1. Iniziale: Sistema
            assert_eq!(controller.appearance_mode(), AppearanceMode::System);
            assert_eq!(menu_item.title().to_string(), "Aspetto: Sistema");
            assert_eq!(load_pref_appearance(), AppearanceMode::System);

            // 2. Primo toggle: Chiaro
            controller.toggle_appearance();
            assert_eq!(controller.appearance_mode(), AppearanceMode::Light);
            assert_eq!(menu_item.title().to_string(), "Aspetto: Chiaro");
            assert_eq!(load_pref_appearance(), AppearanceMode::Light);

            // 3. Secondo toggle: Scuro
            controller.toggle_appearance();
            assert_eq!(controller.appearance_mode(), AppearanceMode::Dark);
            assert_eq!(menu_item.title().to_string(), "Aspetto: Scuro");
            assert_eq!(load_pref_appearance(), AppearanceMode::Dark);

            // 4. Terzo toggle: torna a Sistema
            controller.toggle_appearance();
            assert_eq!(controller.appearance_mode(), AppearanceMode::System);
            assert_eq!(menu_item.title().to_string(), "Aspetto: Sistema");
            assert_eq!(load_pref_appearance(), AppearanceMode::System);
        });
    }

    #[test]
    fn test_compute_display_rows_biting_case_lift_disabled_vs_enabled() {
        // Test che morde: con [5, 5], buffer "3" e sollevamento disabilitato (es. dopo ENTER),
        // le 4 righe visibili devono essere "3", "5", "", "" — NON "3", "5", "5".
        let mut e_dis = Engine::new();
        e_dis.eval_line("5 enter").expect("5 enter");
        assert_eq!(e_dis.stack(), &[Value::Real(5.0), Value::Real(5.0)]);
        assert!(!e_dis.lift_enabled());
        let (x, y, z, t) = compute_display_rows(&e_dis, "3", PendingState::None);
        assert_eq!(x, "3");
        assert_eq!(y, "5");
        assert_eq!(z, "");
        assert_eq!(t, "");

        // Con sollevamento abilitato e stack [5] con buffer "3",
        // le 4 righe visibili sono ugualmente "3", "5", "", "" (qui il 3 impila davvero).
        let mut e_en = Engine::new();
        e_en.eval_line("5").expect("5");
        assert_eq!(e_en.stack(), &[Value::Real(5.0)]);
        assert!(e_en.lift_enabled());
        let (x, y, z, t) = compute_display_rows(&e_en, "3", PendingState::None);
        assert_eq!(x, "3");
        assert_eq!(y, "5");
        assert_eq!(z, "");
        assert_eq!(t, "");

        // Con stack profondo [10, 20, 30, 30] (dopo 10 20 30 enter) e buffer "7" con lift disabilitato:
        // la riga X è "7", sotto ci sono "30", "20", "10" (la vista è shiftata di 1).
        let mut e_deep = Engine::new();
        e_deep.eval_line("10 20 30 enter").expect("10 20 30 enter");
        assert_eq!(e_deep.stack().len(), 4);
        assert!(!e_deep.lift_enabled());
        let (x, y, z, t) = compute_display_rows(&e_deep, "7", PendingState::None);
        assert_eq!(x, "7");
        assert_eq!(y, "30");
        assert_eq!(z, "20");
        assert_eq!(t, "10");
    }

    #[test]
    fn test_compute_display_rows_store_op() {
        let mut engine = Engine::new();
        engine.eval_line("10 20 30").expect("setup");
        let (x, y, z, t) = compute_display_rows(&engine, "", PendingState::StoreOp(Op::Add));
        assert_eq!(x, "STO+ _");
        assert_eq!(y, "30");
        assert_eq!(z, "20");
        assert_eq!(t, "10");

        let (x, _, _, _) = compute_display_rows(&engine, "", PendingState::StoreOp(Op::Sub));
        assert_eq!(x, "STO- _");

        let (x, _, _, _) = compute_display_rows(&engine, "", PendingState::StoreOp(Op::Mul));
        assert_eq!(x, "STO* _");

        let (x, _, _, _) = compute_display_rows(&engine, "", PendingState::StoreOp(Op::Div));
        assert_eq!(x, "STO/ _");
    }

    #[test]
    fn test_toggle_button_fits_prog_text_width() {
        let prog_w = measured_prog_width();
        assert!(
            prog_w > 20.0 && prog_w < 30.0,
            "Larghezza testo 'Prog': {}",
            prog_w
        );

        let btn_w = toggle_button_width();
        assert!(
            btn_w >= prog_w + TOGGLE_BUTTON_MARGIN,
            "Larghezza pulsante ({}) deve coprire larghezza testo ({}) + margine ({})",
            btn_w,
            prog_w,
            TOGGLE_BUTTON_MARGIN
        );
        assert!(
            btn_w >= prog_w + 12.0,
            "Pulsante commutatore ({}) deve contenere 'Prog' ({}) per intero con margine",
            btn_w,
            prog_w
        );

        // Verifica le etichette per vista corrente
        let std_spec = toggle_button_spec(ViewMode::Standard);
        assert_eq!(std_spec.title, "Std");
        assert_eq!(std_spec.x, 72.0);
        assert_eq!(std_spec.y, 484.0);
        assert_eq!(std_spec.height, 24.0);
        assert_eq!(std_spec.width, btn_w);

        let sci_spec = toggle_button_spec(ViewMode::Scientific);
        assert_eq!(sci_spec.title, "Sci");
        assert_eq!(sci_spec.x, 72.0);
        assert_eq!(sci_spec.y, 568.0);
        assert_eq!(sci_spec.height, 24.0);
        assert_eq!(sci_spec.width, btn_w);

        let prog_spec = toggle_button_spec(ViewMode::Programmer);
        assert_eq!(prog_spec.title, "Prog");
        assert_eq!(prog_spec.x, 72.0);
        assert_eq!(prog_spec.y, 664.0);
        assert_eq!(prog_spec.height, 24.0);
        assert_eq!(prog_spec.width, btn_w);
    }

    #[test]
    fn test_capsule_row_has_lstx_not_dup() {
        for scientific in [false, true] {
            let specs = capsule_button_specs(scientific);
            assert_eq!(specs.len(), 5);
            assert!(
                specs.iter().any(|b| b.title == "LSTx"),
                "La riga delle capsule deve contenere 'LSTx' (scientific: {scientific})"
            );
            assert!(
                !specs.iter().any(|b| b.title == "dup"),
                "La riga delle capsule non deve contenere 'dup' (scientific: {scientific})"
            );
            assert!(
                !specs.iter().any(|b| b.title == "R↓"),
                "La riga delle capsule non deve contenere 'R↓' (scientific: {scientific})"
            );
            assert!(
                !specs.iter().any(|b| b.title == "R↑"),
                "La riga delle capsule non deve contenere 'R↑' (scientific: {scientific})"
            );
            let titles: Vec<&str> = specs.iter().map(|b| b.title).collect();
            assert_eq!(titles, ["x⇄y", "LSTx", "drop", "STO", "RCL"]);

            let lstx = specs.iter().find(|b| b.title == "LSTx").unwrap();
            assert_eq!(lstx.width, 40.0);
            assert_eq!(lstx.height, 28.0);
            assert_eq!(lstx.shortcut, "L");
            assert!(
                lstx.tooltip.contains("richiama l'ultimo X — L"),
                "Tooltip LSTx: {}",
                lstx.tooltip
            );
        }

        // Verifica che le capsule non si sovrappongano al tasto 2º della vista base
        let base_caps = capsule_button_specs(false);
        let sec_spec = second_button_spec_for_mode(ViewMode::Standard);
        for cap in &base_caps {
            let overlap_x = cap.x < sec_spec.x + sec_spec.width && cap.x + cap.width > sec_spec.x;
            let overlap_y = cap.y < sec_spec.y + sec_spec.height && cap.y + cap.height > sec_spec.y;
            assert!(
                !(overlap_x && overlap_y),
                "La capsula '{}' si sovrappone al tasto 2º",
                cap.title
            );
        }

        assert_eq!(action_to_op("LSTx"), Some(Op::LastX));
        assert_eq!(action_to_op("lastx"), Some(Op::LastX));
        assert_eq!(key_to_action("l"), Some("LSTx"));
        assert_eq!(key_to_action("L"), Some("LSTx"));
        assert_eq!(key_to_action("d"), None);
    }

    #[test]
    fn test_backspace_and_clx_four_behavior_rows() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [
                display_x.clone(),
                display_y.clone(),
                display_z.clone(),
                display_t.clone(),
            ],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );
        let dummy_btn = NSButton::new(mtm);
        controller.attach_views(AttachedViews {
            window: None,
            toggle_button: dummy_btn.clone(),
            second_button: dummy_btn.clone(),
            angle_button: dummy_btn.clone(),
            scientific_buttons: Vec::new(),
            keypad_buttons: Vec::new(),
            capsule_buttons: Vec::new(),
            separators: Vec::new(),
            programmer_hex_buttons: Vec::new(),
            programmer_bit_op_buttons: Vec::new(),
            programmer_base_buttons: Vec::new(),
            programmer_bit_buttons: Vec::new(),
            view_mode_menu_item: None,
            appearance_menu_item: None,
        });

        // Riga 1: numero in corso con cifre ("12")
        // Caso A: ⌫ normale -> toglie l'ultima cifra ("1")
        controller.handle_action("1");
        controller.handle_action("2");
        assert_eq!(controller.ivars().buffer.borrow().as_str(), "12");
        controller.handle_action("⌫");
        assert_eq!(controller.ivars().buffer.borrow().as_str(), "1");
        assert_eq!(display_x.stringValue().to_string(), "1");

        // Caso B: con 2º armato (CLX) -> X = 0 e cancella il numero
        controller.handle_action("2º");
        assert!(*controller.ivars().second_function.borrow());
        controller.handle_action("⌫");
        assert!(controller.ivars().buffer.borrow().is_empty());
        assert_eq!(display_x.stringValue().to_string(), "0");
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(0.0))
        );
        // Disarma 2º
        controller.handle_action("2º");
        assert!(!*controller.ivars().second_function.borrow());

        // Riga 2 e 3: nessun numero in corso / senza cifre (buffer vuoto)
        // Caso C: stack con valore [42.0], ⌫ normale -> X = 0
        controller.handle_action("4");
        controller.handle_action("2");
        controller.handle_action("enter");
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(42.0))
        );
        controller.handle_action("⌫");
        assert_eq!(display_x.stringValue().to_string(), "0");
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(0.0))
        );

        // Caso D: stack con valore [99.0], 2º armato (CLX) -> X = 0
        controller.handle_action("9");
        controller.handle_action("9");
        controller.handle_action("enter");
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(99.0))
        );
        controller.handle_action("2º");
        controller.handle_action("⌫");
        assert_eq!(display_x.stringValue().to_string(), "0");
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(0.0))
        );

        // Caso E: azione diretta CLX con buffer -> azzera e X = 0
        controller.handle_action("7");
        controller.handle_action("CLX");
        assert!(controller.ivars().buffer.borrow().is_empty());
        assert_eq!(display_x.stringValue().to_string(), "0");
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(0.0))
        );
    }

    #[test]
    fn test_enter_produces_op_enter() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [display_x, display_y, display_z, display_t],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );
        let dummy_btn = NSButton::new(mtm);
        controller.attach_views(AttachedViews {
            window: None,
            toggle_button: dummy_btn.clone(),
            second_button: dummy_btn.clone(),
            angle_button: dummy_btn.clone(),
            scientific_buttons: Vec::new(),
            keypad_buttons: Vec::new(),
            capsule_buttons: Vec::new(),
            separators: Vec::new(),
            programmer_hex_buttons: Vec::new(),
            programmer_bit_op_buttons: Vec::new(),
            programmer_base_buttons: Vec::new(),
            programmer_bit_buttons: Vec::new(),
            view_mode_menu_item: None,
            appearance_menu_item: None,
        });

        controller.handle_action("5");
        controller.handle_action("enter");
        assert_eq!(
            controller.ivars().engine.borrow().stack(),
            &[Value::Real(5.0), Value::Real(5.0)]
        );
        assert!(!controller.ivars().engine.borrow().lift_enabled());
    }

    #[test]
    fn test_display_workflow_enter_number_op() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [
                display_x.clone(),
                display_y.clone(),
                display_z.clone(),
                display_t.clone(),
            ],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );
        let dummy_btn = NSButton::new(mtm);
        controller.attach_views(AttachedViews {
            window: None,
            toggle_button: dummy_btn.clone(),
            second_button: dummy_btn.clone(),
            angle_button: dummy_btn.clone(),
            scientific_buttons: Vec::new(),
            keypad_buttons: Vec::new(),
            capsule_buttons: Vec::new(),
            separators: Vec::new(),
            programmer_hex_buttons: Vec::new(),
            programmer_bit_op_buttons: Vec::new(),
            programmer_base_buttons: Vec::new(),
            programmer_bit_buttons: Vec::new(),
            view_mode_menu_item: None,
            appearance_menu_item: None,
        });

        // 1. Inserimento '5' nel buffer
        controller.handle_action("5");
        assert_eq!(display_x.stringValue().to_string(), "5");
        assert_eq!(display_y.stringValue().to_string(), "");
        assert_eq!(display_z.stringValue().to_string(), "");
        assert_eq!(display_t.stringValue().to_string(), "");

        // 2. ENTER -> stack [5, 5], lift disabilitato, buffer vuoto
        controller.handle_action("enter");
        assert_eq!(display_x.stringValue().to_string(), "5");
        assert_eq!(display_y.stringValue().to_string(), "5");
        assert_eq!(display_z.stringValue().to_string(), "");
        assert_eq!(display_t.stringValue().to_string(), "");
        assert!(!controller.ivars().engine.borrow().lift_enabled());

        // 3. Digitando '3' -> X="3", Y="5", Z="", T="" (NON "3, 5, 5")
        controller.handle_action("3");
        assert_eq!(display_x.stringValue().to_string(), "3");
        assert_eq!(display_y.stringValue().to_string(), "5");
        assert_eq!(display_z.stringValue().to_string(), "");
        assert_eq!(display_t.stringValue().to_string(), "");

        // 4. Operazione '+' -> 5 + 3 = 8
        controller.handle_action("+");
        assert_eq!(display_x.stringValue().to_string(), "8");
        assert_eq!(display_y.stringValue().to_string(), "");
        assert_eq!(display_z.stringValue().to_string(), "");
        assert_eq!(display_t.stringValue().to_string(), "");
        assert_eq!(controller.current_display_text(), "8");
        assert_eq!(
            controller.ivars().engine.borrow().stack(),
            &[Value::Real(8.0)]
        );
        assert!(controller.ivars().engine.borrow().lift_enabled());
    }

    #[test]
    fn test_scientific_twelve_inverse_pairs_actions() {
        // Verifica per ognuno dei 12 tasti la coppia (azione di 1º, azione di 2º)
        // controllando l'effettiva operazione RPN associata (Op)
        let expected_pairs = [
            (Op::Square, Op::Sqrt),   // 1: x² / √x
            (Op::Cube, Op::Cbrt),     // 2: x³ / ∛x
            (Op::Pow, Op::NthRoot),   // 3: xʸ / ʸ√x
            (Op::Exp10, Op::Log10),   // 4: 10ˣ / log
            (Op::Exp, Op::Ln),        // 5: eˣ / ln
            (Op::Sin, Op::Asin),      // 6: sin / sin⁻¹
            (Op::Cos, Op::Acos),      // 7: cos / cos⁻¹
            (Op::Tan, Op::Atan),      // 8: tan / tan⁻¹
            (Op::Sinh, Op::Asinh),    // 9: sinh / sinh⁻¹
            (Op::Cosh, Op::Acosh),    // 10: cosh / cosh⁻¹
            (Op::Tanh, Op::Atanh),    // 11: tanh / tanh⁻¹
            (Op::Inv, Op::Factorial), // 12: 1/x / x!
        ];

        for (idx, &(expected_op1, expected_op2)) in expected_pairs.iter().enumerate() {
            let op1 = scientific_op_for_slot(idx, false)
                .unwrap_or_else(|| panic!("Slot {idx} livello 1 deve avere un'operazione"));
            let op2 = scientific_op_for_slot(idx, true)
                .unwrap_or_else(|| panic!("Slot {idx} livello 2 deve avere un'operazione"));

            assert_eq!(
                op1,
                expected_op1,
                "Slot {} livello 1: {:?} != {:?}",
                idx + 1,
                op1,
                expected_op1
            );
            assert_eq!(
                op2,
                expected_op2,
                "Slot {} livello 2: {:?} != {:?}",
                idx + 1,
                op2,
                expected_op2
            );
        }
    }

    #[test]
    fn test_display_labels_and_stack_counter() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [
                display_x.clone(),
                display_y.clone(),
                display_z.clone(),
                display_t.clone(),
            ],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );

        // Verifica le quattro etichette con il nome giusto nell'ordine dall'alto in basso: T:, Z:, Y:, X:
        let labels = controller.display_labels();
        assert_eq!(labels[0].stringValue().to_string(), "T:");
        assert_eq!(labels[1].stringValue().to_string(), "Z:");
        assert_eq!(labels[2].stringValue().to_string(), "Y:");
        assert_eq!(labels[3].stringValue().to_string(), "X:");

        // Verifica STACK: n a stack vuoto (0)
        assert_eq!(
            controller.stack_label().stringValue().to_string(),
            "STACK: 0"
        );

        // Impila 1 valore -> STACK: 1
        controller.handle_action("1");
        controller.handle_action("enter");
        controller.handle_action("drop");
        assert_eq!(controller.ivars().engine.borrow().stack().len(), 1);
        assert_eq!(
            controller.stack_label().stringValue().to_string(),
            "STACK: 1"
        );

        // Duplica con 4 enter per portare lo stack esattamente a 5 elementi -> STACK: 5
        controller.handle_action("enter"); // 2
        controller.handle_action("enter"); // 3
        controller.handle_action("enter"); // 4
        controller.handle_action("enter"); // 5
        assert_eq!(controller.ivars().engine.borrow().stack().len(), 5);
        assert_eq!(
            controller.stack_label().stringValue().to_string(),
            "STACK: 5"
        );
    }

    #[test]
    fn test_base_keypad_five_columns_and_ee_placement() {
        // Verifica 5 colonne: x = 16, 100, 184, 268, 352
        assert_eq!(KEYPAD_COLS_STANDARD, [16.0, 100.0, 184.0, 268.0, 352.0]);

        let keypad = keypad_button_specs(false);
        assert_eq!(
            keypad.len(),
            25,
            "Il tastierino base deve avere 25 tasti (20 standard + 5 nella quinta colonna)"
        );

        // Verifica posizione del tasto EE a (352, 268)
        let ee = keypad
            .iter()
            .find(|b| b.title == "EE")
            .expect("Tasto EE deve essere presente nel tastierino base");
        assert_eq!(ee.x, 352.0, "Coordinata x di EE");
        assert_eq!(ee.y, 268.0, "Coordinata y di EE");
        assert_eq!(ee.width, 76.0);
        assert_eq!(ee.height, 76.0);

        // Verifica posizione dei quattro nuovi tasti della quinta colonna (Fase 8q)
        let expected_col5_keys = [
            ("MOD", 16.0, "resto con il segno del divisore — m", "m"),
            ("nPr", 100.0, "disposizioni di Y su X — ⇧P", "⇧P"),
            ("nCr", 184.0, "combinazioni di Y su X — ⇧C", "⇧C"),
            ("EE", 268.0, "notazione scientifica — ⌥N", "⌥N"),
            ("Δ%", 352.0, "variazione percentuale — ⌥%", "⌥%"),
        ];
        for (title, exp_y, exp_tooltip, exp_shortcut) in expected_col5_keys {
            let btn = keypad
                .iter()
                .find(|b| b.title == title)
                .unwrap_or_else(|| panic!("Tasto {title} non trovato nella quinta colonna"));
            assert_eq!(btn.x, 352.0, "Coordinata x del tasto {title}");
            assert_eq!(btn.y, exp_y, "Coordinata y del tasto {title}");
            assert_eq!(btn.width, 76.0);
            assert_eq!(btn.height, 76.0);
            assert_eq!(btn.tooltip, exp_tooltip, "Tooltip errato per {title}");
            assert_eq!(btn.shortcut, exp_shortcut, "Scorciatoia errata per {title}");
            assert!(!btn.is_orange, "Tasto {title} non deve essere arancione");
            assert!(
                action_to_op(btn.title).is_some(),
                "Azione valida per {title}"
            );
        }

        // Verifica che tutte le 25 coordinate (x, y) siano distinte (nessuna sovrapposizione)
        let mut coords = HashSet::new();
        for btn in &keypad {
            let key = (btn.x as i32, btn.y as i32);
            assert!(
                coords.insert(key),
                "Sovrapposizione di tasti alla coordinata ({}, {}) con tasto '{}'",
                btn.x,
                btn.y,
                btn.title
            );
        }
        assert_eq!(coords.len(), 25);

        // Verifica che i numeri 0..9 non si siano mossi
        let expected_digit_coords = [
            ("0", 100.0, 16.0),
            ("1", 16.0, 100.0),
            ("2", 100.0, 100.0),
            ("3", 184.0, 100.0),
            ("4", 16.0, 184.0),
            ("5", 100.0, 184.0),
            ("6", 184.0, 184.0),
            ("7", 16.0, 268.0),
            ("8", 100.0, 268.0),
            ("9", 184.0, 268.0),
        ];
        for (digit, exp_x, exp_y) in expected_digit_coords {
            let btn = keypad
                .iter()
                .find(|b| b.title == digit)
                .unwrap_or_else(|| panic!("Cifra {digit} non trovata"));
            assert_eq!(btn.x, exp_x, "Coordinata x della cifra {digit}");
            assert_eq!(btn.y, exp_y, "Coordinata y della cifra {digit}");
        }
    }

    #[test]
    fn test_pi_and_e_as_second_function_of_digits_1_and_2() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [
                display_x.clone(),
                display_y.clone(),
                display_z.clone(),
                display_t.clone(),
            ],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );

        let tol = 1e-12;

        // Caso 1: cifra 1 senza 2º inserisce "1" nel buffer
        controller.handle_action("1");
        assert_eq!(controller.ivars().buffer.borrow().as_str(), "1");
        controller.handle_action("C");

        // Caso 2: 2º armato + cifra 1 inserisce π nello stack
        controller.handle_action("2º");
        assert!(*controller.ivars().second_function.borrow());
        controller.handle_action("1");
        assert!(controller.ivars().buffer.borrow().is_empty());
        let top_pi = controller
            .ivars()
            .engine
            .borrow()
            .top()
            .expect("top pi")
            .as_f64();
        assert!((top_pi - std::f64::consts::PI).abs() < tol);

        // Disarma 2º e azzera
        controller.handle_action("2º");
        controller.handle_action("C");

        // Caso 3: cifra 2 senza 2º inserisce "2" nel buffer
        controller.handle_action("2");
        assert_eq!(controller.ivars().buffer.borrow().as_str(), "2");
        controller.handle_action("C");

        // Caso 4: 2º armato + cifra 2 inserisce e nello stack
        controller.handle_action("2º");
        assert!(*controller.ivars().second_function.borrow());
        controller.handle_action("2");
        assert!(controller.ivars().buffer.borrow().is_empty());
        let top_e = controller
            .ivars()
            .engine
            .borrow()
            .top()
            .expect("top e")
            .as_f64();
        assert!((top_e - std::f64::consts::E).abs() < tol);
    }

    #[test]
    fn test_format_menu_and_checkmarks() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [display_x, display_y, display_z, display_t],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );

        let (_format_menu_item, format_menu) = create_format_menu(&controller, mtm);
        assert_eq!(format_menu.title().to_string(), "Formato numerico");

        // Voci attese nel sottomenu
        let item_norm = format_menu
            .itemWithTitle(ns_string!("Norm"))
            .expect("Norm item");
        let item_fix = format_menu
            .itemWithTitle(ns_string!("Fix"))
            .expect("Fix item");
        let item_sci = format_menu
            .itemWithTitle(ns_string!("Sci"))
            .expect("Sci item");
        let item_eng = format_menu
            .itemWithTitle(ns_string!("Eng"))
            .expect("Eng item");

        // Voci di conversione (Fase 8t)
        assert!(format_menu.itemWithTitle(ns_string!("→HMS")).is_some());
        assert!(format_menu.itemWithTitle(ns_string!("→H")).is_some());

        // Cifre decimali 0..=9
        for d in 0..=9 {
            let title = NSString::from_str(&d.to_string());
            assert!(
                format_menu.itemWithTitle(&title).is_some(),
                "Voce decimale '{d}' mancante nel menu"
            );
        }

        // Stato iniziale: Norm 4
        assert_eq!(item_norm.state(), NSControlStateValueOn);
        assert_eq!(item_fix.state(), NSControlStateValueOff);
        assert_eq!(item_sci.state(), NSControlStateValueOff);
        assert_eq!(item_eng.state(), NSControlStateValueOff);

        let item_dec4 = format_menu.itemWithTitle(ns_string!("4")).unwrap();
        assert_eq!(item_dec4.state(), NSControlStateValueOn);
        let item_dec2 = format_menu.itemWithTitle(ns_string!("2")).unwrap();
        assert_eq!(item_dec2.state(), NSControlStateValueOff);

        // Seleziona Fix
        controller.select_format_fix();
        assert_eq!(controller.display_style().format, DisplayFormat::Fix);
        assert_eq!(item_norm.state(), NSControlStateValueOff);
        assert_eq!(item_fix.state(), NSControlStateValueOn);
        assert_eq!(item_sci.state(), NSControlStateValueOff);
        assert_eq!(item_eng.state(), NSControlStateValueOff);

        // Seleziona 2 decimali
        controller.select_decimals(2);
        assert_eq!(controller.display_style().decimals, 2);
        assert_eq!(item_dec2.state(), NSControlStateValueOn);
        assert_eq!(item_dec4.state(), NSControlStateValueOff);

        // Seleziona Sci
        controller.select_format_sci();
        assert_eq!(controller.display_style().format, DisplayFormat::Sci);
        assert_eq!(item_sci.state(), NSControlStateValueOn);
        assert_eq!(item_fix.state(), NSControlStateValueOff);

        // Seleziona Eng
        controller.select_format_eng();
        assert_eq!(controller.display_style().format, DisplayFormat::Eng);
        assert_eq!(item_eng.state(), NSControlStateValueOn);
        assert_eq!(item_sci.state(), NSControlStateValueOff);

        // Ritorna a Norm (i decimali 2 rimangono salvati)
        controller.select_format_norm();
        assert_eq!(controller.display_style().format, DisplayFormat::Norm);
        assert_eq!(controller.display_style().decimals, 2);
        assert_eq!(item_norm.state(), NSControlStateValueOn);
        assert_eq!(item_eng.state(), NSControlStateValueOff);
        assert_eq!(item_dec2.state(), NSControlStateValueOn);
    }

    #[test]
    fn test_format_indicator_visibility_and_label() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [display_x, display_y, display_z, display_t],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );

        // 1. Stato iniziale: Norm -> indicatore nascosto e stringa vuota
        assert!(controller.format_indicator_label().isHidden());
        assert_eq!(
            controller
                .format_indicator_label()
                .stringValue()
                .to_string(),
            ""
        );
        assert_eq!(
            controller.stack_label().stringValue().to_string(),
            "STACK: 0"
        );

        // 2. Fix 2 -> indicatore compare con FIX 2
        controller.select_format_fix();
        controller.select_decimals(2);
        assert!(!controller.format_indicator_label().isHidden());
        assert_eq!(
            controller
                .format_indicator_label()
                .stringValue()
                .to_string(),
            "FIX 2"
        );
        assert_eq!(
            controller.stack_label().stringValue().to_string(),
            "STACK: 0"
        );

        // 3. Sci 3 -> indicatore compare con SCI 3
        controller.select_format_sci();
        controller.select_decimals(3);
        assert!(!controller.format_indicator_label().isHidden());
        assert_eq!(
            controller
                .format_indicator_label()
                .stringValue()
                .to_string(),
            "SCI 3"
        );

        // 4. Eng 6 -> indicatore compare con ENG 6
        controller.select_format_eng();
        controller.select_decimals(6);
        assert!(!controller.format_indicator_label().isHidden());
        assert_eq!(
            controller
                .format_indicator_label()
                .stringValue()
                .to_string(),
            "ENG 6"
        );

        // 5. Ritorno a Norm -> indicatore si nasconde e non mostra nulla
        controller.select_format_norm();
        assert!(controller.format_indicator_label().isHidden());
        assert_eq!(
            controller
                .format_indicator_label()
                .stringValue()
                .to_string(),
            ""
        );
    }

    #[test]
    fn test_display_style_persistence_and_unknown_fallback() {
        with_prefs(|| {
            // Default da suite vuota -> Norm 4
            let initial = load_pref_display_style();
            assert_eq!(
                initial,
                DisplayStyle {
                    format: DisplayFormat::Norm,
                    decimals: 4
                }
            );

            // Salvataggio e lettura Fix 2
            let fix2 = DisplayStyle {
                format: DisplayFormat::Fix,
                decimals: 2,
            };
            save_pref_display_style(fix2);
            assert_eq!(load_pref_display_style(), fix2);

            // Salvataggio e lettura Sci 5
            let sci5 = DisplayStyle {
                format: DisplayFormat::Sci,
                decimals: 5,
            };
            save_pref_display_style(sci5);
            assert_eq!(load_pref_display_style(), sci5);

            // Salvataggio e lettura Eng 0
            let eng0 = DisplayStyle {
                format: DisplayFormat::Eng,
                decimals: 0,
            };
            save_pref_display_style(eng0);
            assert_eq!(load_pref_display_style(), eng0);

            // Valori sconosciuti in preferenze -> ripiego su Norm 4
            let defaults = prefs_store();
            let key_fmt = NSString::from_str(PREF_KEY_DISPLAY_FORMAT);
            let val_unknown = NSString::from_str("corrotto_boh");
            let key_dec = NSString::from_str(PREF_KEY_DISPLAY_DECIMALS);
            let val_bad_dec = NSString::from_str("999");
            unsafe {
                defaults.setObject_forKey(Some(&val_unknown), &key_fmt);
                defaults.setObject_forKey(Some(&val_bad_dec), &key_dec);
            }
            assert_eq!(
                load_pref_display_style(),
                DisplayStyle {
                    format: DisplayFormat::Norm,
                    decimals: 4
                }
            );

            // Parsing con fallback da stringa
            assert_eq!(
                display_style_from_str_lossy("unknown"),
                DisplayStyle {
                    format: DisplayFormat::Norm,
                    decimals: 4
                }
            );
            assert_eq!(
                display_style_from_str_lossy(""),
                DisplayStyle {
                    format: DisplayFormat::Norm,
                    decimals: 4
                }
            );
            assert_eq!(
                display_style_from_str_lossy("fix 2"),
                DisplayStyle {
                    format: DisplayFormat::Fix,
                    decimals: 2
                }
            );
            assert_eq!(
                display_style_from_str_lossy("sci 9"),
                DisplayStyle {
                    format: DisplayFormat::Sci,
                    decimals: 9
                }
            );
            assert_eq!(
                display_style_from_str_lossy("eng 3"),
                DisplayStyle {
                    format: DisplayFormat::Eng,
                    decimals: 3
                }
            );
            assert_eq!(
                display_style_from_str_lossy("fix 10"),
                DisplayStyle {
                    format: DisplayFormat::Norm,
                    decimals: 4
                }
            );
        });
    }

    #[test]
    fn test_phase_8t_action_to_op() {
        assert_eq!(action_to_op("→HMS"), Some(Op::ToHms));
        assert_eq!(action_to_op("->HMS"), Some(Op::ToHms));
        assert_eq!(action_to_op("hms"), Some(Op::ToHms));
        assert_eq!(action_to_op("HMS"), Some(Op::ToHms));

        assert_eq!(action_to_op("→H"), Some(Op::ToH));
        assert_eq!(action_to_op("->H"), Some(Op::ToH));
        assert_eq!(action_to_op("h"), Some(Op::ToH));
        assert_eq!(action_to_op("H"), Some(Op::ToH));
    }

    #[test]
    fn test_phase_8t_hms_and_h_menu_and_controller() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [display_x, display_y, display_z, display_t],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );

        let (_format_menu_item, format_menu) = create_format_menu(&controller, mtm);

        // Voci di menu →HMS e →H
        let item_hms = format_menu
            .itemWithTitle(ns_string!("→HMS"))
            .expect("voce →HMS presente nel menu");
        assert_eq!(item_hms.keyEquivalent().to_string(), "m");
        assert_eq!(
            item_hms.keyEquivalentModifierMask(),
            NSEventModifierFlags::Command | NSEventModifierFlags::Shift
        );
        assert_eq!(item_hms.action(), Some(sel!(convertToHms:)));

        let item_h = format_menu
            .itemWithTitle(ns_string!("→H"))
            .expect("voce →H presente nel menu");
        assert_eq!(item_h.keyEquivalent().to_string(), "h");
        assert_eq!(
            item_h.keyEquivalentModifierMask(),
            NSEventModifierFlags::Command | NSEventModifierFlags::Shift
        );
        assert_eq!(item_h.action(), Some(sel!(convertToH:)));

        // Test esecuzione action su controller:
        // Inserimento 1.5 tramite tasti/buffer
        controller.handle_action("1");
        controller.handle_action(".");
        controller.handle_action("5");
        // Esecuzione convert_to_hms
        controller.convert_to_hms();
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(1.30))
        );
        assert_eq!(
            controller.ivars().display_x.stringValue().to_string(),
            "1.3"
        );

        // Esecuzione convert_to_h
        controller.convert_to_h();
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(1.5))
        );
        assert_eq!(
            controller.ivars().display_x.stringValue().to_string(),
            "1.5"
        );
    }

    #[test]
    fn test_phase_8u_percent_button_tooltip_and_controller() {
        // 1. Verifica specifiche tasto % nel tastierino standard
        let std_keypad = keypad_button_specs(false);
        let pct_btn = std_keypad
            .iter()
            .find(|b| b.title == "%")
            .expect("Tasto % presente nel tastierino base");
        assert_eq!(pct_btn.tooltip, "percentuale di un valore — %");
        assert_eq!(pct_btn.shortcut, "%");
        assert_eq!(pct_btn.title, "%");
        assert_eq!(pct_btn.width, 76.0);
        assert_eq!(pct_btn.height, 76.0);

        // Verifica anche nel tastierino scientifico
        let sci_keypad = keypad_button_specs(true);
        let sci_pct_btn = sci_keypad
            .iter()
            .find(|b| b.title == "%")
            .expect("Tasto % presente nel tastierino scientifico");
        assert_eq!(sci_pct_btn.tooltip, "percentuale di un valore — %");
        assert_eq!(sci_pct_btn.shortcut, "%");

        // 2. Mappatura action e tastiera
        assert_eq!(action_to_op("%"), Some(Op::Percent));
        assert_eq!(key_to_action("%"), Some("%"));

        // 3. Controller: 200 enter 10 % -> 20
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [display_x, display_y, display_z, display_t],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );

        // Digita 200
        controller.handle_action("2");
        controller.handle_action("0");
        controller.handle_action("0");
        controller.handle_action("enter");

        // Digita 10
        controller.handle_action("1");
        controller.handle_action("0");

        // Applica % (Fase 8u2: legge Y senza consumarlo: 200 * 10 / 100 = 20, Y resta 200)
        controller.handle_action("%");

        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(20.0))
        );
        assert_eq!(
            controller.ivars().engine.borrow().stack(),
            &[Value::Real(200.0), Value::Real(20.0)]
        );
        assert_eq!(controller.ivars().display_x.stringValue().to_string(), "20");
        assert_eq!(
            controller.ivars().display_y.stringValue().to_string(),
            "200"
        );
        assert_eq!(
            controller.ivars().engine.borrow().last_x(),
            Value::Real(10.0)
        );

        // Idioma dell'aumento: applicando + su [200, 20] si ottiene 220
        controller.handle_action("+");
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(220.0))
        );
        assert_eq!(
            controller.ivars().display_x.stringValue().to_string(),
            "220"
        );
        assert_eq!(controller.ivars().display_y.stringValue().to_string(), "");
    }
}
