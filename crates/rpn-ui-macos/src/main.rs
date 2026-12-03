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
    use rpn_core::{AngleMode, Base, Command, Engine, NumberMode, Op, Value, format_value};

    pub const WINDOW_WIDTH_STANDARD: f64 = 360.0;
    pub const WINDOW_WIDTH_SCIENTIFIC: f64 = 444.0;
    pub const WINDOW_WIDTH_PROGRAMMER: f64 = 528.0;
    pub const WINDOW_HEIGHT_STANDARD: f64 = 660.0;
    pub const WINDOW_HEIGHT_SCIENTIFIC: f64 = 880.0;
    pub const WINDOW_HEIGHT_PROGRAMMER: f64 = 840.0;
    #[cfg_attr(not(test), allow(dead_code))]
    pub const WINDOW_HEIGHT: f64 = 660.0;

    pub const KEYPAD_COLS_STANDARD: [f64; 4] = [16.0, 100.0, 184.0, 268.0];
    pub const KEYPAD_COLS_SCIENTIFIC: [f64; 6] = [16.0, 100.0, 184.0, 268.0, 352.0, 436.0];

    /// Colonne della griglia scientifica HP-41CX (5 colonne da 76 con passo 84).
    #[allow(dead_code)]
    pub const HP41_COLS: [f64; 5] = [16.0, 100.0, 184.0, 268.0, 352.0];
    /// Coordinate Y dal basso delle 8 righe scientifiche HP-41CX (riga 8 a 16 fino a riga 1 a 604).
    #[allow(dead_code)]
    pub const HP41_ROWS_Y: [f64; 8] = [604.0, 520.0, 436.0, 352.0, 268.0, 184.0, 100.0, 16.0];

    pub const CAPSULE_WIDTH: f64 = 40.0;
    pub const CAPSULE_HEIGHT: f64 = 28.0;
    pub const CAPSULE_FONT_SIZE: f64 = 12.0;

    /// Posizione orizzontale e dimensioni del nuovo pulsante commutatore accanto a Deg/Rad.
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

    /// Larghezza del pulsante commutatore vista calcolata dinamicamente sulla larghezza di «Prog» più margine.
    #[must_use]
    pub fn toggle_button_width() -> f64 {
        (measured_prog_width() + TOGGLE_BUTTON_MARGIN).ceil()
    }

    /// Elenco completo e centralizzato dei 29 tasti/funzioni inerti HP-41CX non ancora disponibili.
    pub const PLACEHOLDER_KEYS: [&str; 29] = [
        // Griglia HP-41CX (26 funzioni inerti)
        "Σ+", "Σ−", "CLΣ", "XEQ", "ASN", "LBL", "GTO", "SST", "BST", "ISG", "RTN", "x=y?", "SF",
        "CF", "FS?", "x≤y?", "BEEP", "P→R", "R→P", "x>y?", "FIX", "SCI", "ENG", "x=0?", "R/S",
        "VIEW", // Riga modi HP-41 (3 tasti inerti)
        "USER", "PRGM", "ALPHA",
    ];

    /// Verifica se un'azione testuale corrisponde a un tasto inerte segnaposto.
    #[must_use]
    pub fn is_placeholder_key(action: &str) -> bool {
        PLACEHOLDER_KEYS.contains(&action)
    }

    #[allow(dead_code)]
    pub const SECOND_BUTTON_WIDTH: f64 = 76.0;
    #[allow(dead_code)]
    pub const SECOND_BUTTON_HEIGHT: f64 = 76.0;
    #[allow(dead_code)]
    pub const SECOND_BUTTON_Y: f64 = 436.0;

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
    pub const ANGLE_BUTTON_Y: f64 = 704.0;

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
                Self::Scientific => 700.0,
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

    #[must_use]
    pub const fn angle_mode_as_str(mode: AngleMode) -> &'static str {
        match mode {
            AngleMode::Deg => "deg",
            AngleMode::Rad => "rad",
        }
    }

    #[must_use]
    pub fn angle_mode_from_str_lossy(s: &str) -> AngleMode {
        match s.trim().to_ascii_lowercase().as_str() {
            "rad" | "radianti" => AngleMode::Rad,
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

    /// Salva la modalità della vista in `NSUserDefaults`.
    pub fn save_pref_view_mode(mode: ViewMode) {
        let defaults = NSUserDefaults::standardUserDefaults();
        let key = NSString::from_str(PREF_KEY_VIEW_MODE);
        let val = NSString::from_str(mode.as_str());
        unsafe { defaults.setObject_forKey(Some(&val), &key) };
    }

    /// Rilegge la modalità della vista da `NSUserDefaults` con fallback sicuro a `Standard`.
    #[must_use]
    pub fn load_pref_view_mode() -> ViewMode {
        let defaults = NSUserDefaults::standardUserDefaults();
        let key = NSString::from_str(PREF_KEY_VIEW_MODE);
        defaults.stringForKey(&key).map_or(ViewMode::Standard, |s| {
            ViewMode::from_str_lossy(&s.to_string())
        })
    }

    /// Salva l'unità di misura degli angoli in `NSUserDefaults`.
    pub fn save_pref_angle_mode(mode: AngleMode) {
        let defaults = NSUserDefaults::standardUserDefaults();
        let key = NSString::from_str(PREF_KEY_ANGLE_MODE);
        let val = NSString::from_str(angle_mode_as_str(mode));
        unsafe { defaults.setObject_forKey(Some(&val), &key) };
    }

    /// Rilegge l'unità di misura degli angoli da `NSUserDefaults` con fallback sicuro a `Deg`.
    #[must_use]
    pub fn load_pref_angle_mode() -> AngleMode {
        let defaults = NSUserDefaults::standardUserDefaults();
        let key = NSString::from_str(PREF_KEY_ANGLE_MODE);
        defaults.stringForKey(&key).map_or(AngleMode::Deg, |s| {
            angle_mode_from_str_lossy(&s.to_string())
        })
    }

    /// Salva la base di calcolo della vista programmatore in `NSUserDefaults`.
    pub fn save_pref_programmer_base(base: Base) {
        let defaults = NSUserDefaults::standardUserDefaults();
        let key = NSString::from_str(PREF_KEY_PROGRAMMER_BASE);
        let val = NSString::from_str(base_as_str(base));
        unsafe { defaults.setObject_forKey(Some(&val), &key) };
    }

    /// Rilegge la base della vista programmatore da `NSUserDefaults` con fallback sicuro a `Hex`.
    #[must_use]
    pub fn load_pref_programmer_base() -> Base {
        let defaults = NSUserDefaults::standardUserDefaults();
        let key = NSString::from_str(PREF_KEY_PROGRAMMER_BASE);
        defaults
            .stringForKey(&key)
            .map_or(Base::Hex, |s| base_from_str_lossy(&s.to_string()))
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
        let defaults = NSUserDefaults::standardUserDefaults();
        let key = NSString::from_str(PREF_KEY_APPEARANCE);
        let val = NSString::from_str(mode.as_str());
        unsafe { defaults.setObject_forKey(Some(&val), &key) };
    }

    /// Rilegge la modalità dell'aspetto da `NSUserDefaults` con fallback sicuro a `System`.
    #[must_use]
    pub fn load_pref_appearance() -> AppearanceMode {
        let defaults = NSUserDefaults::standardUserDefaults();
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

    /// Stato di attesa per i comandi con argomento (STO e RCL) in due tempi.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum PendingState {
        None,
        Store,
        Recall,
    }

    /// Esito della pressione di un tasto durante l'attesa di un registro.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum PendingOutcome {
        Execute(Command),
        CancelAndClear,
        CancelAndIgnore,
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

    /// Specifica di uno dei 35 slot della tastiera scientifica HP-41CX (5 colonne x 8 righe).
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct SciKeySlot {
        pub slot: usize,
        pub row: usize,
        pub col: usize,
        pub x: f64,
        pub y: f64,
        pub width: f64,
        pub height: f64,
        pub level1_title: &'static str,
        pub level1_desc: &'static str,
        pub level1_shortcut: &'static str,
        pub level2_title: &'static str,
        pub level2_desc: &'static str,
        pub level2_shortcut: &'static str,
        pub tooltip: &'static str,
    }

    /// Tabella delle 35 posizioni della tastiera scientifica HP-41CX.
    pub const SCI_SLOTS: [SciKeySlot; 35] = [
        // Riga 1 (y = 604.0)
        SciKeySlot {
            slot: 0,
            row: 1,
            col: 1,
            x: 16.0,
            y: 604.0,
            width: 76.0,
            height: 76.0,
            level1_title: "Σ+",
            level1_desc: "somma statistica",
            level1_shortcut: "non ancora disponibile",
            level2_title: "Σ−",
            level2_desc: "sottrazione statistica",
            level2_shortcut: "non ancora disponibile",
            tooltip: "somma statistica — non ancora disponibile · con 2º: sottrazione statistica (non ancora disponibile)",
        },
        SciKeySlot {
            slot: 1,
            row: 1,
            col: 2,
            x: 100.0,
            y: 604.0,
            width: 76.0,
            height: 76.0,
            level1_title: "1/x",
            level1_desc: "reciproco",
            level1_shortcut: "⌥I",
            level2_title: "yˣ",
            level2_desc: "y elevato a x",
            level2_shortcut: "⌥W",
            tooltip: "reciproco (1/x) — ⌥I · con 2º: y elevato a x (⌥W)",
        },
        SciKeySlot {
            slot: 2,
            row: 1,
            col: 3,
            x: 184.0,
            y: 604.0,
            width: 76.0,
            height: 76.0,
            level1_title: "√x",
            level1_desc: "radice quadrata",
            level1_shortcut: "⌥Q",
            level2_title: "x²",
            level2_desc: "quadrato",
            level2_shortcut: "⌥U",
            tooltip: "radice quadrata — ⌥Q · con 2º: quadrato (⌥U)",
        },
        SciKeySlot {
            slot: 3,
            row: 1,
            col: 4,
            x: 268.0,
            y: 604.0,
            width: 76.0,
            height: 76.0,
            level1_title: "LOG",
            level1_desc: "logaritmo in base 10",
            level1_shortcut: "⌥G",
            level2_title: "10ˣ",
            level2_desc: "10 elevato a x",
            level2_shortcut: "⌥D",
            tooltip: "logaritmo in base 10 — ⌥G · con 2º: 10 elevato a x (⌥D)",
        },
        SciKeySlot {
            slot: 4,
            row: 1,
            col: 5,
            x: 352.0,
            y: 604.0,
            width: 76.0,
            height: 76.0,
            level1_title: "LN",
            level1_desc: "logaritmo naturale",
            level1_shortcut: "⌥L",
            level2_title: "eˣ",
            level2_desc: "esponenziale naturale",
            level2_shortcut: "⌥X",
            tooltip: "logaritmo naturale — ⌥L · con 2º: esponenziale naturale (⌥X)",
        },
        // Riga 2 (y = 520.0)
        SciKeySlot {
            slot: 5,
            row: 2,
            col: 1,
            x: 16.0,
            y: 520.0,
            width: 76.0,
            height: 76.0,
            level1_title: "x⇄y",
            level1_desc: "scambia X e Y",
            level1_shortcut: "x",
            level2_title: "CLΣ",
            level2_desc: "cancella registri statistici",
            level2_shortcut: "non ancora disponibile",
            tooltip: "scambia X e Y — x · con 2º: cancella registri statistici (non ancora disponibile)",
        },
        SciKeySlot {
            slot: 6,
            row: 2,
            col: 2,
            x: 100.0,
            y: 520.0,
            width: 76.0,
            height: 76.0,
            level1_title: "R↓",
            level1_desc: "rotola lo stack in giù",
            level1_shortcut: "r",
            level2_title: "%",
            level2_desc: "percento",
            level2_shortcut: "%",
            tooltip: "rotola lo stack in giù — r · con 2º: percento (%)",
        },
        SciKeySlot {
            slot: 7,
            row: 2,
            col: 3,
            x: 184.0,
            y: 520.0,
            width: 76.0,
            height: 76.0,
            level1_title: "SIN",
            level1_desc: "seno",
            level1_shortcut: "⌥S",
            level2_title: "SIN⁻¹",
            level2_desc: "arcoseno",
            level2_shortcut: "⌥J",
            tooltip: "seno — ⌥S · con 2º: arcoseno (⌥J)",
        },
        SciKeySlot {
            slot: 8,
            row: 2,
            col: 4,
            x: 268.0,
            y: 520.0,
            width: 76.0,
            height: 76.0,
            level1_title: "COS",
            level1_desc: "coseno",
            level1_shortcut: "⌥C",
            level2_title: "COS⁻¹",
            level2_desc: "arcocoseno",
            level2_shortcut: "⌥K",
            tooltip: "coseno — ⌥C · con 2º: arcocoseno (⌥K)",
        },
        SciKeySlot {
            slot: 9,
            row: 2,
            col: 5,
            x: 352.0,
            y: 520.0,
            width: 76.0,
            height: 76.0,
            level1_title: "TAN",
            level1_desc: "tangente",
            level1_shortcut: "⌥T",
            level2_title: "TAN⁻¹",
            level2_desc: "arcotangente",
            level2_shortcut: "⌥V",
            tooltip: "tangente — ⌥T · con 2º: arcotangente (⌥V)",
        },
        // Riga 3 (y = 436.0)
        SciKeySlot {
            slot: 10,
            row: 3,
            col: 1,
            x: 16.0,
            y: 436.0,
            width: 76.0,
            height: 76.0,
            level1_title: "2º",
            level1_desc: "seconda funzione",
            level1_shortcut: "⌥2",
            level2_title: "2º",
            level2_desc: "seconda funzione",
            level2_shortcut: "⌥2",
            tooltip: "seconda funzione: attiva le funzioni dorate — ⌥2",
        },
        SciKeySlot {
            slot: 11,
            row: 3,
            col: 2,
            x: 100.0,
            y: 436.0,
            width: 76.0,
            height: 76.0,
            level1_title: "XEQ",
            level1_desc: "esegui funzione",
            level1_shortcut: "non ancora disponibile",
            level2_title: "ASN",
            level2_desc: "assegna funzione a tasto",
            level2_shortcut: "non ancora disponibile",
            tooltip: "esegui funzione (XEQ) — non ancora disponibile · con 2º: assegna funzione a tasto (non ancora disponibile)",
        },
        SciKeySlot {
            slot: 12,
            row: 3,
            col: 3,
            x: 184.0,
            y: 436.0,
            width: 76.0,
            height: 76.0,
            level1_title: "STO",
            level1_desc: "memorizza registro",
            level1_shortcut: "⌥M",
            level2_title: "LBL",
            level2_desc: "etichetta programma",
            level2_shortcut: "non ancora disponibile",
            tooltip: "memorizza registro — ⌥M · con 2º: etichetta programma (non ancora disponibile)",
        },
        SciKeySlot {
            slot: 13,
            row: 3,
            col: 4,
            x: 268.0,
            y: 436.0,
            width: 76.0,
            height: 76.0,
            level1_title: "RCL",
            level1_desc: "richiama registro",
            level1_shortcut: "⌥R",
            level2_title: "GTO",
            level2_desc: "salta a etichetta",
            level2_shortcut: "non ancora disponibile",
            tooltip: "richiama registro — ⌥R · con 2º: salta a etichetta (non ancora disponibile)",
        },
        SciKeySlot {
            slot: 14,
            row: 3,
            col: 5,
            x: 352.0,
            y: 436.0,
            width: 76.0,
            height: 76.0,
            level1_title: "SST",
            level1_desc: "passo avanti",
            level1_shortcut: "non ancora disponibile",
            level2_title: "BST",
            level2_desc: "passo indietro",
            level2_shortcut: "non ancora disponibile",
            tooltip: "passo avanti (SST) — non ancora disponibile · con 2º: passo indietro (non ancora disponibile)",
        },
        // Riga 4 (y = 352.0)
        SciKeySlot {
            slot: 15,
            row: 4,
            col: 1, // Larga 2 colonne (160.0 pt): copre colonna 1 e 2
            x: 16.0,
            y: 352.0,
            width: 160.0,
            height: 76.0,
            level1_title: "ENTER↑",
            level1_desc: "duplica cima dello stack",
            level1_shortcut: "Return / Enter",
            level2_title: "ENTER↑",
            level2_desc: "duplica cima dello stack",
            level2_shortcut: "Return / Enter",
            tooltip: "impila e duplica cima — Return / Enter",
        },
        SciKeySlot {
            slot: 16,
            row: 4,
            col: 3,
            x: 184.0,
            y: 352.0,
            width: 76.0,
            height: 76.0,
            level1_title: "CHS",
            level1_desc: "cambia segno",
            level1_shortcut: "n",
            level2_title: "ISG",
            level2_desc: "incrementa e salta se maggiore",
            level2_shortcut: "non ancora disponibile",
            tooltip: "cambia segno (CHS) — n · con 2º: incrementa e salta se maggiore (non ancora disponibile)",
        },
        SciKeySlot {
            slot: 17,
            row: 4,
            col: 4,
            x: 268.0,
            y: 352.0,
            width: 76.0,
            height: 76.0,
            level1_title: "EEX",
            level1_desc: "notazione scientifica esponente",
            level1_shortcut: "⌥N",
            level2_title: "RTN",
            level2_desc: "ritorno da subroutine",
            level2_shortcut: "non ancora disponibile",
            tooltip: "notazione scientifica esponente (EEX) — ⌥N · con 2º: ritorno da subroutine (non ancora disponibile)",
        },
        SciKeySlot {
            slot: 18,
            row: 4,
            col: 5,
            x: 352.0,
            y: 352.0,
            width: 76.0,
            height: 76.0,
            level1_title: "←",
            level1_desc: "cancella ultima cifra o cima",
            level1_shortcut: "Backspace",
            level2_title: "CLx",
            level2_desc: "azzera registro X",
            level2_shortcut: "Esc",
            tooltip: "cancella ultima cifra o cima — Backspace · con 2º: azzera registro X (Esc)",
        },
        // Riga 5 (y = 268.0)
        SciKeySlot {
            slot: 19,
            row: 5,
            col: 1,
            x: 16.0,
            y: 268.0,
            width: 76.0,
            height: 76.0,
            level1_title: "−",
            level1_desc: "sottrazione",
            level1_shortcut: "-",
            level2_title: "x=y?",
            level2_desc: "confronto uguaglianza X e Y",
            level2_shortcut: "non ancora disponibile",
            tooltip: "sottrazione — - · con 2º: confronto uguaglianza X e Y (non ancora disponibile)",
        },
        SciKeySlot {
            slot: 20,
            row: 5,
            col: 2,
            x: 100.0,
            y: 268.0,
            width: 76.0,
            height: 76.0,
            level1_title: "7",
            level1_desc: "cifra 7",
            level1_shortcut: "7",
            level2_title: "SF",
            level2_desc: "imposta flag",
            level2_shortcut: "non ancora disponibile",
            tooltip: "cifra 7 — 7 · con 2º: imposta flag (non ancora disponibile)",
        },
        SciKeySlot {
            slot: 21,
            row: 5,
            col: 3,
            x: 184.0,
            y: 268.0,
            width: 76.0,
            height: 76.0,
            level1_title: "8",
            level1_desc: "cifra 8",
            level1_shortcut: "8",
            level2_title: "CF",
            level2_desc: "azzera flag",
            level2_shortcut: "non ancora disponibile",
            tooltip: "cifra 8 — 8 · con 2º: azzera flag (non ancora disponibile)",
        },
        SciKeySlot {
            slot: 22,
            row: 5,
            col: 4,
            x: 268.0,
            y: 268.0,
            width: 76.0,
            height: 76.0,
            level1_title: "9",
            level1_desc: "cifra 9",
            level1_shortcut: "9",
            level2_title: "FS?",
            level2_desc: "verifica flag",
            level2_shortcut: "non ancora disponibile",
            tooltip: "cifra 9 — 9 · con 2º: verifica flag (non ancora disponibile)",
        },
        // Riga 6 (y = 184.0)
        SciKeySlot {
            slot: 23,
            row: 6,
            col: 1,
            x: 16.0,
            y: 184.0,
            width: 76.0,
            height: 76.0,
            level1_title: "+",
            level1_desc: "addizione",
            level1_shortcut: "+",
            level2_title: "x≤y?",
            level2_desc: "confronto minore o uguale",
            level2_shortcut: "non ancora disponibile",
            tooltip: "addizione — + · con 2º: confronto minore o uguale (non ancora disponibile)",
        },
        SciKeySlot {
            slot: 24,
            row: 6,
            col: 2,
            x: 100.0,
            y: 184.0,
            width: 76.0,
            height: 76.0,
            level1_title: "4",
            level1_desc: "cifra 4",
            level1_shortcut: "4",
            level2_title: "BEEP",
            level2_desc: "segnale acustico",
            level2_shortcut: "non ancora disponibile",
            tooltip: "cifra 4 — 4 · con 2º: segnale acustico (non ancora disponibile)",
        },
        SciKeySlot {
            slot: 25,
            row: 6,
            col: 3,
            x: 184.0,
            y: 184.0,
            width: 76.0,
            height: 76.0,
            level1_title: "5",
            level1_desc: "cifra 5",
            level1_shortcut: "5",
            level2_title: "P→R",
            level2_desc: "coordinate polari a rettangolari",
            level2_shortcut: "non ancora disponibile",
            tooltip: "cifra 5 — 5 · con 2º: coordinate polari a rettangolari (non ancora disponibile)",
        },
        SciKeySlot {
            slot: 26,
            row: 6,
            col: 4,
            x: 268.0,
            y: 184.0,
            width: 76.0,
            height: 76.0,
            level1_title: "6",
            level1_desc: "cifra 6",
            level1_shortcut: "6",
            level2_title: "R→P",
            level2_desc: "coordinate rettangolari a polari",
            level2_shortcut: "non ancora disponibile",
            tooltip: "cifra 6 — 6 · con 2º: coordinate rettangolari a polari (non ancora disponibile)",
        },
        // Riga 7 (y = 100.0)
        SciKeySlot {
            slot: 27,
            row: 7,
            col: 1,
            x: 16.0,
            y: 100.0,
            width: 76.0,
            height: 76.0,
            level1_title: "×",
            level1_desc: "moltiplicazione",
            level1_shortcut: "*",
            level2_title: "x>y?",
            level2_desc: "confronto maggiore",
            level2_shortcut: "non ancora disponibile",
            tooltip: "moltiplicazione — * · con 2º: confronto maggiore (non ancora disponibile)",
        },
        SciKeySlot {
            slot: 28,
            row: 7,
            col: 2,
            x: 100.0,
            y: 100.0,
            width: 76.0,
            height: 76.0,
            level1_title: "1",
            level1_desc: "cifra 1",
            level1_shortcut: "1",
            level2_title: "FIX",
            level2_desc: "formato decimale fisso",
            level2_shortcut: "non ancora disponibile",
            tooltip: "cifra 1 — 1 · con 2º: formato decimale fisso (non ancora disponibile)",
        },
        SciKeySlot {
            slot: 29,
            row: 7,
            col: 3,
            x: 184.0,
            y: 100.0,
            width: 76.0,
            height: 76.0,
            level1_title: "2",
            level1_desc: "cifra 2",
            level1_shortcut: "2",
            level2_title: "SCI",
            level2_desc: "notazione scientifica",
            level2_shortcut: "non ancora disponibile",
            tooltip: "cifra 2 — 2 · con 2º: notazione scientifica (non ancora disponibile)",
        },
        SciKeySlot {
            slot: 30,
            row: 7,
            col: 4,
            x: 268.0,
            y: 100.0,
            width: 76.0,
            height: 76.0,
            level1_title: "3",
            level1_desc: "cifra 3",
            level1_shortcut: "3",
            level2_title: "ENG",
            level2_desc: "notazione ingegneristica",
            level2_shortcut: "non ancora disponibile",
            tooltip: "cifra 3 — 3 · con 2º: notazione ingegneristica (non ancora disponibile)",
        },
        // Riga 8 (y = 16.0)
        SciKeySlot {
            slot: 31,
            row: 8,
            col: 1,
            x: 16.0,
            y: 16.0,
            width: 76.0,
            height: 76.0,
            level1_title: "÷",
            level1_desc: "divisione",
            level1_shortcut: "/",
            level2_title: "x=0?",
            level2_desc: "confronto con zero",
            level2_shortcut: "non ancora disponibile",
            tooltip: "divisione — / · con 2º: confronto con zero (non ancora disponibile)",
        },
        SciKeySlot {
            slot: 32,
            row: 8,
            col: 2,
            x: 100.0,
            y: 16.0,
            width: 76.0,
            height: 76.0,
            level1_title: "0",
            level1_desc: "cifra 0",
            level1_shortcut: "0",
            level2_title: "π",
            level2_desc: "pi greco",
            level2_shortcut: "⌥P",
            tooltip: "cifra 0 — 0 · con 2º: pi greco (⌥P)",
        },
        SciKeySlot {
            slot: 33,
            row: 8,
            col: 3,
            x: 184.0,
            y: 16.0,
            width: 76.0,
            height: 76.0,
            level1_title: ".",
            level1_desc: "separatore decimale",
            level1_shortcut: ".",
            level2_title: "LASTx",
            level2_desc: "richiamo LAST X",
            level2_shortcut: "⌥X",
            tooltip: "separatore decimale — . · con 2º: richiamo LAST X (⌥X)",
        },
        SciKeySlot {
            slot: 34,
            row: 8,
            col: 4,
            x: 268.0,
            y: 16.0,
            width: 76.0,
            height: 76.0,
            level1_title: "R/S",
            level1_desc: "esegui o arresta programma",
            level1_shortcut: "non ancora disponibile",
            level2_title: "VIEW",
            level2_desc: "visualizza registro",
            level2_shortcut: "non ancora disponibile",
            tooltip: "esegui o arresta programma (R/S) — non ancora disponibile · con 2º: visualizza registro (non ancora disponibile)",
        },
    ];

    /// Risolve l'azione testuale per uno slot scientifico (0..35) e un livello (1 se false, 2 se true),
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

    /// Specifiche dei 35 tasti della tastiera scientifica HP-41CX in base al livello attivo (1 o 2).
    #[must_use]
    pub fn scientific_button_specs_level(is_second: bool) -> [ButtonSpec; 35] {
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
        }; 35];

        for i in 0..35 {
            let slot = &SCI_SLOTS[i];
            let (title, shortcut) = if i == 10 {
                ("2º", slot.level1_shortcut)
            } else if i == 15 {
                ("ENTER↑", slot.level1_shortcut)
            } else if is_second {
                (slot.level2_title, slot.level2_shortcut)
            } else {
                (slot.level1_title, slot.level1_shortcut)
            };
            let font_size = if i == 10 {
                13.0
            } else if i == 15 {
                18.0
            } else {
                21.0
            };
            specs[i] = ButtonSpec {
                title,
                tooltip: slot.tooltip,
                shortcut,
                is_orange: false,
                font_size,
                x: slot.x,
                y: slot.y,
                width: slot.width,
                height: slot.height,
            };
        }

        specs
    }

    /// Specifiche dei 35 tasti scientifici al livello base (livello 1).
    #[must_use]
    pub fn scientific_button_specs() -> [ButtonSpec; 35] {
        scientific_button_specs_level(false)
    }

    /// Specifiche dei 3 tasti della riga dei modi HP-41 (USER, PRGM, ALPHA, a y = 682).
    #[must_use]
    pub fn mode_button_specs() -> [ButtonSpec; 3] {
        [
            ButtonSpec {
                title: "USER",
                tooltip: "modalità utente — non ancora disponibile",
                shortcut: "non ancora disponibile",
                is_orange: false,
                font_size: 11.0,
                x: 100.0,
                y: 682.0,
                width: 76.0,
                height: 16.0,
            },
            ButtonSpec {
                title: "PRGM",
                tooltip: "modalità programma — non ancora disponibile",
                shortcut: "non ancora disponibile",
                is_orange: false,
                font_size: 11.0,
                x: 184.0,
                y: 682.0,
                width: 76.0,
                height: 16.0,
            },
            ButtonSpec {
                title: "ALPHA",
                tooltip: "modalità alfabetica — non ancora disponibile",
                shortcut: "non ancora disponibile",
                is_orange: false,
                font_size: 11.0,
                x: 268.0,
                y: 682.0,
                width: 76.0,
                height: 16.0,
            },
        ]
    }

    /// Specifica del tasto per commutare la seconda funzione (2º, y = 436 in riga 3 colonna 1).
    #[allow(dead_code)]
    #[must_use]
    pub fn second_button_spec(scientific: bool) -> ButtonSpec {
        let _ = scientific;
        ButtonSpec {
            title: "2º",
            tooltip: "seconda funzione: attiva le funzioni dorate — ⌥2",
            shortcut: "⌥2",
            is_orange: false,
            font_size: 13.0,
            x: 16.0,
            y: SECOND_BUTTON_Y,
            width: SECOND_BUTTON_WIDTH,
            height: SECOND_BUTTON_HEIGHT,
        }
    }

    /// Specifica del tasto commutatore gradi/radianti (nel display a sinistra, y = 568).
    #[must_use]
    pub fn angle_button_spec(deg: bool) -> ButtonSpec {
        let (title, tooltip) = if deg {
            ("Deg", "unità degli angoli: gradi — ⌥A")
        } else {
            ("Rad", "unità degli angoli: radianti — ⌥A")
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

    /// Specifiche dei 20 tasti del tastierino standard (4 colonne x 5 righe).
    #[must_use]
    pub fn keypad_button_specs(scientific: bool) -> [ButtonSpec; 20] {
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
                    tooltip: "cifra 1 — 1",
                    shortcut: "1",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "2",
                    tooltip: "cifra 2 — 2",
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
                    tooltip: "cancella l'ultima cifra — ⌫",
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
                    tooltip: "percento: divide per 100 — %",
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
            KEYPAD_COLS_STANDARD
        };

        let mut specs = [ButtonSpec {
            title: "",
            tooltip: "",
            shortcut: "",
            is_orange: false,
            font_size: 0.0,
            x: 0.0,
            y: 0.0,
            width: 76.0,
            height: 76.0,
        }; 20];

        let mut idx = 0;
        for (row_idx, row) in KEYPAD_DEFS.iter().enumerate() {
            let y = 16.0 + row_idx as f64 * 84.0;
            for (col_idx, def) in row.iter().enumerate() {
                let x = cols[col_idx];
                specs[idx] = ButtonSpec {
                    title: def.title,
                    tooltip: def.tooltip,
                    shortcut: def.shortcut,
                    is_orange: def.is_orange,
                    font_size: def.font_size,
                    x,
                    y,
                    width: 76.0,
                    height: 76.0,
                };
                idx += 1;
            }
        }

        specs
    }

    /// Specifiche delle 7 capsule di gestione stack e registri (y = 440 in base, y = 524 in scientifica/programmatore).
    #[must_use]
    pub fn capsule_button_specs(scientific: bool) -> [ButtonSpec; 7] {
        const CAPSULE_DEFS: [(&str, &str, &str); 7] = [
            ("x↔y", "scambia X e Y — x", "x"),
            ("dup", "duplica la cima — d", "d"),
            ("R↓", "rotola lo stack in giù — r", "r"),
            ("R↑", "rotola lo stack in su — ⇧R", "⇧R"),
            ("drop", "elimina la cima — ⇧D", "⇧D"),
            (
                "STO",
                "memorizza X in un registro: premi e poi la cifra — ⌥M",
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
        }; 7];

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
                "vista corrente: standard · clicca per scientifica — ⌘K",
            ),
            ViewMode::Scientific => (
                "Sci",
                "vista corrente: scientifica · clicca per programmatore — ⌘K",
            ),
            ViewMode::Programmer => (
                "Prog",
                "vista corrente: programmatore · clicca per base — ⌘K",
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
                let mut v = Vec::with_capacity(28);
                v.extend(keypad_button_specs(false));
                v.extend(capsule_button_specs(false));
                v.push(toggle_button_spec(mode));
                v
            }
            ViewMode::Scientific => {
                let mut v = Vec::with_capacity(39);
                v.extend(scientific_button_specs());
                v.extend(mode_button_specs());
                v.push(toggle_button_spec(mode));
                v
            }
            ViewMode::Programmer => {
                let mut v = Vec::with_capacity(111);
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

    /// Restituisce le specifiche di tutti i 149 pulsanti creati nell'applicazione.
    #[must_use]
    pub fn all_button_specs() -> Vec<ButtonSpec> {
        let mut specs = Vec::with_capacity(149);
        for k in keypad_button_specs(false) {
            specs.push(k);
        }
        for c in capsule_button_specs(false) {
            specs.push(c);
        }
        for s in scientific_button_specs() {
            specs.push(s);
        }
        for m in mode_button_specs() {
            specs.push(m);
        }
        specs.push(toggle_button_spec(ViewMode::Standard));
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
            "+/−" | "neg" | "CHS" | "chs" => Some(Op::Neg),
            "x↔y" | "x⇄y" | "swap" => Some(Op::Swap),
            "dup" => Some(Op::Dup),
            "drop" => Some(Op::Drop),
            "R↓" | "rd" => Some(Op::RollDown),
            "R↑" | "ru" => Some(Op::RollUp),
            "enter" | "ENTER" | "ENTER↑" => Some(Op::Enter),
            "lastx" | "LASTx" | "LAST X" => Some(Op::LastX),
            "clx" | "CLx" | "CLX" => Some(Op::ClearX),
            // Scientifici Livello 1
            "x²" | "sq" => Some(Op::Square),
            "x³" | "cube" => Some(Op::Cube),
            "xʸ" | "yˣ" | "pow" => Some(Op::Pow),
            "10ˣ" | "exp10" => Some(Op::Exp10),
            "EE" | "ee" | "EEX" | "eex" => Some(Op::Ee),
            "√" | "√x" | "sqrt" => Some(Op::Sqrt),
            "∛" | "cbrt" => Some(Op::Cbrt),
            "ln" | "LN" => Some(Op::Ln),
            "log" | "LOG" => Some(Op::Log10),
            "sin" | "SIN" => Some(Op::Sin),
            "cos" | "COS" => Some(Op::Cos),
            "tan" | "TAN" => Some(Op::Tan),
            // Scientifici Livello 2
            "1/x" | "inv" => Some(Op::Inv),
            "e^x" | "eˣ" | "exp" => Some(Op::Exp),
            "ʸ√x" | "yroot" => Some(Op::NthRoot),
            "π" | "pi" => Some(Op::Pi),
            "e" => Some(Op::E),
            "x!" | "fact" | "!" => Some(Op::Factorial),
            "sinh" => Some(Op::Sinh),
            "cosh" => Some(Op::Cosh),
            "tanh" => Some(Op::Tanh),
            "sin⁻¹" | "SIN⁻¹" | "asin" => Some(Op::Asin),
            "cos⁻¹" | "COS⁻¹" | "acos" => Some(Op::Acos),
            "tan⁻¹" | "TAN⁻¹" | "atan" => Some(Op::Atan),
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
            _ => None,
        }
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
        pub(crate) window: RefCell<Option<Retained<NSWindow>>>,
        pub(crate) toggle_button: RefCell<Option<Retained<NSButton>>>,
        pub(crate) second_button: RefCell<Option<Retained<NSButton>>>,
        pub(crate) angle_button: RefCell<Option<Retained<NSButton>>>,
        pub(crate) scientific_buttons: RefCell<Vec<Retained<NSButton>>>,
        pub(crate) mode_buttons: RefCell<Vec<Retained<NSButton>>>,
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
        }
    );

    /// Insieme dei riferimenti alle viste gestite per il ridimensionamento dinamico.
    pub struct AttachedViews {
        pub window: Option<Retained<NSWindow>>,
        pub toggle_button: Retained<NSButton>,
        pub second_button: Retained<NSButton>,
        pub angle_button: Retained<NSButton>,
        pub scientific_buttons: Vec<Retained<NSButton>>,
        pub mode_buttons: Vec<Retained<NSButton>>,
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
        let base = engine.base();
        let stack = engine.stack();
        let len = stack.len();

        match pending {
            PendingState::Store => {
                let x = "STO _".to_string();
                let y = if len >= 1 {
                    format_value(&stack[len - 1], base)
                } else {
                    String::new()
                };
                let z = if len >= 2 {
                    format_value(&stack[len - 2], base)
                } else {
                    String::new()
                };
                let t = if len >= 3 {
                    format_value(&stack[len - 3], base)
                } else {
                    String::new()
                };
                (x, y, z, t)
            }
            PendingState::Recall => {
                let x = "RCL _".to_string();
                let y = if len >= 1 {
                    format_value(&stack[len - 1], base)
                } else {
                    String::new()
                };
                let z = if len >= 2 {
                    format_value(&stack[len - 2], base)
                } else {
                    String::new()
                };
                let t = if len >= 3 {
                    format_value(&stack[len - 3], base)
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
                            format_value(&stack[len - 1], base)
                        } else {
                            String::new()
                        };
                        let z = if len >= 2 {
                            format_value(&stack[len - 2], base)
                        } else {
                            String::new()
                        };
                        let t = if len >= 3 {
                            format_value(&stack[len - 3], base)
                        } else {
                            String::new()
                        };
                        (y, z, t)
                    } else {
                        let y = if len >= 2 {
                            format_value(&stack[len - 2], base)
                        } else {
                            String::new()
                        };
                        let z = if len >= 3 {
                            format_value(&stack[len - 3], base)
                        } else {
                            String::new()
                        };
                        let t = if len >= 4 {
                            format_value(&stack[len - 4], base)
                        } else {
                            String::new()
                        };
                        (y, z, t)
                    };
                    (x, y, z, t)
                } else {
                    let x = if len >= 1 {
                        format_value(&stack[len - 1], base)
                    } else {
                        String::new()
                    };
                    let y = if len >= 2 {
                        format_value(&stack[len - 2], base)
                    } else {
                        String::new()
                    };
                    let z = if len >= 3 {
                        format_value(&stack[len - 3], base)
                    } else {
                        String::new()
                    };
                    let t = if len >= 4 {
                        format_value(&stack[len - 4], base)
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
            mtm: MainThreadMarker,
        ) -> Retained<Self> {
            let [display_x, display_y, display_z, display_t] = display_rows;
            let mut engine = Engine::new();
            engine.set_angle_mode(initial_angle);
            if initial_mode == ViewMode::Programmer {
                engine.set_number_mode(NumberMode::Integer);
                engine.set_base(initial_base);
            }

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
                window: RefCell::new(None),
                toggle_button: RefCell::new(None),
                second_button: RefCell::new(None),
                angle_button: RefCell::new(None),
                scientific_buttons: RefCell::new(Vec::new()),
                mode_buttons: RefCell::new(Vec::new()),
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
            *self.ivars().mode_buttons.borrow_mut() = views.mode_buttons;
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

            // 2. Mostra/nascondi i 35 tasti scientifici HP-41CX, i 3 tasti modi e il tasto 2º
            for btn in self.ivars().scientific_buttons.borrow().iter() {
                btn.setHidden(!is_sci);
            }
            for btn in self.ivars().mode_buttons.borrow().iter() {
                btn.setHidden(!is_sci);
            }
            if let Some(ref btn) = *self.ivars().second_button.borrow() {
                btn.setHidden(!is_sci);
            }

            // 3. Sposta i 20 tasti del tastierino (nascosti in Scientifica)
            let keypad_btns = self.ivars().keypad_buttons.borrow();
            for (idx, btn) in keypad_btns.iter().enumerate() {
                btn.setHidden(is_sci);
                if !is_sci {
                    let keypad_cols = if new_mode == ViewMode::Standard {
                        KEYPAD_COLS_STANDARD
                    } else {
                        [
                            KEYPAD_COLS_SCIENTIFIC[2],
                            KEYPAD_COLS_SCIENTIFIC[3],
                            KEYPAD_COLS_SCIENTIFIC[4],
                            KEYPAD_COLS_SCIENTIFIC[5],
                        ]
                    };
                    let col = idx % 4;
                    let row = idx / 4;
                    let y = 16.0 + row as f64 * 84.0;
                    let x = keypad_cols[col];
                    btn.setFrame(NSRect::new(NSPoint::new(x, y), NSSize::new(76.0, 76.0)));
                }
            }

            // 4. Sposta le 7 capsule (nascoste in Scientifica)
            let capsule_btns = self.ivars().capsule_buttons.borrow();
            for (idx, btn) in capsule_btns.iter().enumerate() {
                btn.setHidden(is_sci);
                if !is_sci {
                    let capsule_x_start = if new_mode == ViewMode::Standard {
                        16.0
                    } else {
                        184.0
                    };
                    let capsule_y = new_mode.capsule_y();
                    let x = capsule_x_start + idx as f64 * (CAPSULE_WIDTH + 8.0);
                    btn.setFrame(NSRect::new(
                        NSPoint::new(x, capsule_y),
                        NSSize::new(CAPSULE_WIDTH, CAPSULE_HEIGHT),
                    ));
                }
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
            let display_width = match new_mode {
                ViewMode::Standard => 328.0,
                ViewMode::Scientific => 412.0,
                ViewMode::Programmer => 496.0,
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

        /// Aggiorna l'enfasi visiva delle due etichette nei 35 tasti scientifici HP-41CX.
        fn update_scientific_titles(&self, is_second: bool) {
            let sci_btns = self.ivars().scientific_buttons.borrow();
            for (idx, btn) in sci_btns.iter().enumerate() {
                if idx < SCI_SLOTS.len() {
                    if idx == 10 {
                        update_second_button_appearance(btn, is_second);
                    } else if idx == 15 {
                        // ENTER↑ non cambia titolo tra i livelli
                    } else {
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

            // Aggiorna l'enfasi visiva (colore e peso) delle due etichette nei 12 tasti scientifici
            self.update_scientific_titles(new_state);
        }

        /// Commuta tra gradi (Deg) e radianti (Rad) nel motore, memorizza la scelta e aggiorna l'etichetta del tasto.
        fn toggle_angle_mode(&self) {
            let next_mode = {
                let mut engine = self.ivars().engine.borrow_mut();
                let current = engine.angle_mode();
                let next = match current {
                    AngleMode::Rad => AngleMode::Deg,
                    AngleMode::Deg => AngleMode::Rad,
                };
                engine.set_angle_mode(next);
                next
            };
            save_pref_angle_mode(next_mode);
            self.update_angle_button_display(next_mode);
        }

        /// Aggiorna titolo e tooltip del tasto del commutatore gradi/radianti.
        fn update_angle_button_display(&self, mode: AngleMode) {
            let is_deg = mode == AngleMode::Deg;
            let spec = angle_button_spec(is_deg);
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

        /// Gestione centralizzata dell'input (condivisa tra tastierino a video e tastiera fisica).
        pub(crate) fn handle_action(&self, action: &str) {
            let mut pending = self.ivars().pending.borrow_mut();
            let mut engine = self.ivars().engine.borrow_mut();
            let mut buffer = self.ivars().buffer.borrow_mut();

            // 0. Tasti inerti HP-41CX: mostrano messaggio su stderr senza panic
            if is_placeholder_key(action) {
                eprintln!("rpn: '{action}': non ancora disponibile");
                self.update_display_with(&engine, &buffer, *pending);
                return;
            }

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
                }
                self.update_display_with(&engine, &buffer, *pending);
                return;
            }

            // 2. Azioni standard a riposo (nessuna attesa)
            match action {
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "A" | "B" | "D"
                | "E" | "F" | "," | "." => {
                    buffer.push_str(action);
                }
                "C_hex" => {
                    buffer.push('C');
                }
                "ENTER↑" | "enter" | "Enter" => {
                    if !buffer.is_empty() {
                        let normalized = buffer.replace(',', ".");
                        if let Err(err) = engine.eval_line(&normalized) {
                            eprintln!("rpn: {err}");
                        }
                        buffer.clear();
                    }
                    if let Err(err) = engine.apply(Op::Enter) {
                        eprintln!("rpn: {err}");
                    }
                }
                "C" => {
                    engine.clear();
                    buffer.clear();
                }
                "←" => {
                    if !buffer.is_empty() {
                        buffer.pop();
                    } else if let Err(err) = engine.apply(Op::ClearX) {
                        eprintln!("rpn: {err}");
                    }
                }
                "CLx" | "clx" => {
                    buffer.clear();
                    if let Err(err) = engine.apply(Op::ClearX) {
                        eprintln!("rpn: {err}");
                    }
                }
                "⌫" | "Backspace" => {
                    if !buffer.is_empty() {
                        buffer.pop();
                    } else if let Err(err) = engine.apply(Op::ClearX) {
                        eprintln!("rpn: {err}");
                    }
                }
                "STO" => {
                    if !buffer.is_empty() {
                        let normalized = buffer.replace(',', ".");
                        if let Err(err) = engine.eval_line(&normalized) {
                            eprintln!("rpn: {err}");
                        }
                        buffer.clear();
                    }
                    *pending = PendingState::Store;
                }
                "RCL" => {
                    if !buffer.is_empty() {
                        let normalized = buffer.replace(',', ".");
                        if let Err(err) = engine.eval_line(&normalized) {
                            eprintln!("rpn: {err}");
                        }
                        buffer.clear();
                    }
                    *pending = PendingState::Recall;
                }
                "2º" => {
                    self.toggle_second_function();
                }
                "deg_rad_toggle" | "Deg" | "Rad" => {
                    self.toggle_angle_mode();
                }
                _ => {
                    if let Some(op) = action_to_op(action) {
                        let mut can_apply_op = true;
                        if !buffer.is_empty() {
                            let normalized = buffer.replace(',', ".");
                            if let Err(err) = engine.eval_line(&normalized) {
                                eprintln!("rpn: {err}");
                                can_apply_op = false;
                            }
                            buffer.clear();
                        }
                        if can_apply_op && let Err(err) = engine.apply(op) {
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
            // Funzioni scientifiche Livello 1
            "q" | "Q" => Some("√"),
            "l" | "L" => Some("ln"),
            "g" | "G" => Some("log"),
            "s" | "S" => Some("sin"),
            "c" | "C" => Some("cos"),
            "t" | "T" => Some("tan"),
            "u" | "U" => Some("x²"),
            "3" => Some("x³"),
            "w" | "W" => Some("xʸ"),
            "d" | "D" => Some("10ˣ"),
            "n" | "N" => Some("EE"),
            "b" | "B" => Some("∛"),
            // Funzioni scientifiche Livello 2
            "i" | "I" => Some("1/x"),
            "x" | "X" => Some("e^x"),
            "p" | "P" => Some("π"),
            "e" | "E" => Some("e"),
            "y" | "Y" => Some("ʸ√x"),
            "f" | "F" => Some("x!"),
            "h" | "H" => Some("sinh"),
            "o" | "O" => Some("cosh"),
            "z" | "Z" => Some("tanh"),
            "j" | "J" => Some("sin⁻¹"),
            "k" | "K" => Some("cos⁻¹"),
            "v" | "V" => Some("tan⁻¹"),
            // Comandi registri di memoria
            "m" | "M" => Some("STO"),
            "r" | "R" => Some("RCL"),
            // Tasto seconda funzione (2º)
            "2" => Some("2º"),
            // Commutatore angolare gradi/radianti
            "a" | "A" => Some("deg_rad_toggle"),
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
            "d" => Some("dup"),
            "D" => Some("drop"),
            "r" => Some("R↓"),
            "R" => Some("R↑"),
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

        // Barra dei menu completa con menu RPN, Modifica, Vista e Finestra.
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

        // 4. Menu Finestra (Riduci e Zoom)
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

        // Carica la configurazione salvata (o valori di default Standard / Deg / Hex)
        let saved_mode = load_pref_view_mode();
        let saved_angle = load_pref_angle_mode();
        let saved_base = load_pref_programmer_base();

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

        // Display: 4 righe alte 31, allineate a destra, margine interno 16,
        // font monospaziato di sistema a 22 punti.
        let weight = unsafe { NSFontWeightRegular };
        let display_font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);

        let initial_base_y = saved_mode.display_base_y();
        let display_width = match saved_mode {
            ViewMode::Standard => 328.0,
            ViewMode::Scientific => 412.0,
            ViewMode::Programmer => 496.0,
        };
        let display_rows = saved_mode.display_rows();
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
            mtm,
        );
        unsafe { appearance_item.setTarget(Some(&controller)) };
        app.setDelegate(Some(ProtocolObject::from_ref(&*controller)));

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

        // Commutatore gradi/radianti (nel display, angolo in basso a sinistra)
        let is_deg = saved_angle == AngleMode::Deg;
        let angle_spec = angle_button_spec(is_deg);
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
        let mut keypad_buttons = Vec::with_capacity(20);
        let mut capsule_buttons = Vec::with_capacity(7);
        let mut scientific_buttons = Vec::with_capacity(35);
        let mut mode_buttons = Vec::with_capacity(3);
        let mut toggle_button_opt = None;
        let mut second_button_opt = None;
        let mut programmer_hex_buttons = Vec::with_capacity(6);
        let mut programmer_bit_op_buttons = Vec::with_capacity(9);
        let mut programmer_base_buttons = Vec::with_capacity(4);
        let mut programmer_bit_buttons = Vec::with_capacity(64);

        for (idx, spec) in all_button_specs().iter().enumerate() {
            let btn_title = NSString::from_str(spec.title);
            if idx < 20 {
                // Keypad (20 tasti)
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
                content_view.addSubview(&button);
                keypad_buttons.push(button);
            } else if idx < 27 {
                // Capsule (7 tasti)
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
            } else if idx < 62 {
                // Scientifici HP-41CX (35 tasti: 5 colonne x 8 righe)
                let sci_idx = idx - 27;
                let slot = &SCI_SLOTS[sci_idx];
                if sci_idx == 10 {
                    // Tasto 2º (Riga 3, Colonna 1): modificatore dorato a due stati
                    let button = unsafe {
                        NSButton::buttonWithTitle_target_action(
                            ns_string!(""),
                            Some(&controller),
                            Some(sel!(toggleSecondFunction:)),
                            mtm,
                        )
                    };
                    button.setTag(sci_idx as isize);
                    button.setFrame(NSRect::new(
                        NSPoint::new(spec.x, spec.y),
                        NSSize::new(spec.width, spec.height),
                    ));
                    button.setBezelStyle(NSBezelStyle::FlexiblePush);
                    button.setButtonType(NSButtonType::PushOnPushOff);
                    button.setState(NSControlStateValueOff);
                    update_second_button_appearance(&button, false);
                    button.setToolTip(Some(&NSString::from_str(spec.tooltip)));
                    button.setHidden(true);
                    content_view.addSubview(&button);
                    second_button_opt = Some(button.clone());
                    scientific_buttons.push(button);
                } else if sci_idx == 15 {
                    // Tasto ENTER↑ (Riga 4, Colonna 1-2): larga 2 colonne (160 pt)
                    let button = unsafe {
                        NSButton::buttonWithTitle_target_action(
                            ns_string!("ENTER↑"),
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
                    let font = NSFont::boldSystemFontOfSize(18.0);
                    button.setFont(Some(&font));
                    button.setToolTip(Some(&NSString::from_str(spec.tooltip)));
                    button.setHidden(true);
                    content_view.addSubview(&button);
                    scientific_buttons.push(button);
                } else {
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
                }
            } else if idx < 65 {
                // Riga dei modi HP-41 (USER, PRGM, ALPHA, 3 tasti inerti a y = 682)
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
                mode_buttons.push(button);
            } else if idx == 65 {
                // Commutatore vista (Std/Sci/Prog, 1 tasto accanto a Deg/Rad)
                let button = unsafe {
                    NSButton::buttonWithTitle_target_action(
                        &btn_title,
                        Some(&controller),
                        Some(sel!(toggleScientific:)),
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
                toggle_button_opt = Some(button);
            } else if idx < 72 {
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
            } else if idx < 81 {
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
            } else if idx < 85 {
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
                let bit_idx = (63 - (idx - 85)) as isize;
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
            mode_buttons,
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
        NSAttributedStringNSStringDrawing, NSButton, NSColor, NSColorSpace, NSEventModifierFlags,
        NSFont, NSFontAttributeName, NSForegroundColorAttributeName, NSMenuItem,
    };
    use objc2_foundation::{
        MainThreadMarker, NSAttributedString, NSPoint, NSRect, NSSize, NSString, ns_string,
    };
    use rpn_core::{AngleMode, Base, Command, Engine, Op, Value};
    use std::collections::HashSet;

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
            "La vista scientifica deve avere esattamente 39 pulsanti (35 tasti HP-41CX + 3 tasti modi + 1 commutatore)"
        );

        let prog_buttons = buttons_for_view(ViewMode::Programmer);
        assert_eq!(
            prog_buttons.len(),
            111,
            "La vista programmatore deve avere esattamente 111 pulsanti (26 tastierino [20 std + 6 hex] + 9 operazioni bit + 7 capsule + 4 basi + 64 parola bit + 1 commutatore)"
        );

        let std_buttons = buttons_for_view(ViewMode::Standard);
        assert_eq!(
            std_buttons.len(),
            28,
            "La vista standard deve avere esattamente 28 pulsanti (20 tastierino + 7 capsule + 1 commutatore)"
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

        // Verifica che i 35 tasti scientifici portino etichette e tooltip coerenti
        assert_eq!(
            SCI_SLOTS.len(),
            35,
            "Devono esserci esattamente 35 slot scientifici HP-41CX"
        );
        for slot in &SCI_SLOTS {
            assert!(
                !slot.level1_title.is_empty(),
                "Slot {} deve avere un'etichetta per il livello 1",
                slot.slot + 1
            );
            if slot.slot == 10 || slot.slot == 15 {
                // 2º ed ENTER↑ sono a funzione singola
                assert!(
                    slot.tooltip.contains(" — "),
                    "Tooltip dello slot {} deve contenere em-dash",
                    slot.slot + 1
                );
            } else {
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
    }

    #[test]
    fn test_scientific_slot_action_resolution_independent_of_title() {
        assert_eq!(
            SCI_SLOTS.len(),
            35,
            "Devono esserci esattamente 35 slot scientifici HP-41CX"
        );
        for (slot_idx, slot) in SCI_SLOTS.iter().enumerate() {
            // Risoluzione azione livello 1
            let act1 = scientific_action_for_slot(slot_idx, false)
                .expect("Azione livello 1 deve essere definita");
            assert_eq!(act1, slot.level1_title);

            // Risoluzione azione livello 2
            let act2 = scientific_action_for_slot(slot_idx, true)
                .expect("Azione livello 2 deve essere definita");
            assert_eq!(act2, slot.level2_title);

            // Prova che il titolo multilinea a video ("sin⁻¹\nsin") NON può essere risolto
            // da action_to_op: la risoluzione del clic DEVE usare slot + livello, mai il titolo.
            if slot_idx != 10 && slot_idx != 15 {
                let displayed_multiline_title = format!("{act2}\n{act1}");
                assert!(
                    action_to_op(&displayed_multiline_title).is_none(),
                    "Il titolo visualizzato a due righe '{displayed_multiline_title}' non deve essere risolvibile da action_to_op"
                );
            }
        }

        // Verifica operazioni scientifiche principali risolte per slot
        assert_eq!(scientific_op_for_slot(1, false), Some(Op::Inv));
        assert_eq!(scientific_op_for_slot(1, true), Some(Op::Pow));
        assert_eq!(scientific_op_for_slot(2, false), Some(Op::Sqrt));
        assert_eq!(scientific_op_for_slot(2, true), Some(Op::Square));
        assert_eq!(scientific_op_for_slot(3, false), Some(Op::Log10));
        assert_eq!(scientific_op_for_slot(3, true), Some(Op::Exp10));
        assert_eq!(scientific_op_for_slot(4, false), Some(Op::Ln));
        assert_eq!(scientific_op_for_slot(4, true), Some(Op::Exp));
        assert_eq!(scientific_op_for_slot(7, false), Some(Op::Sin));
        assert_eq!(scientific_op_for_slot(7, true), Some(Op::Asin));
        assert_eq!(scientific_op_for_slot(8, false), Some(Op::Cos));
        assert_eq!(scientific_op_for_slot(8, true), Some(Op::Acos));
        assert_eq!(scientific_op_for_slot(9, false), Some(Op::Tan));
        assert_eq!(scientific_op_for_slot(9, true), Some(Op::Atan));
        assert_eq!(scientific_op_for_slot(32, true), Some(Op::Pi));
        assert_eq!(scientific_op_for_slot(33, true), Some(Op::LastX));
    }

    #[test]
    fn test_second_button_yellow_and_spec() {
        let spec = second_button_spec(true);
        assert_eq!(spec.title, "2º");
        assert_eq!(spec.shortcut, "⌥2");
        assert!(spec.tooltip.contains("seconda funzione"));
        assert_eq!(spec.x, 16.0);
        assert_eq!(spec.y, SECOND_BUTTON_Y);
        assert_eq!(spec.width, SECOND_BUTTON_WIDTH);
        assert_eq!(spec.height, SECOND_BUTTON_HEIGHT);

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

        // 1. Verifica che il frame coincida esattamente con il rettangolo 76x76 a y = 436 (Riga 3, Col 1)
        let frame = button.frame();
        assert_eq!(frame.origin.x, 16.0);
        assert_eq!(frame.origin.y, SECOND_BUTTON_Y);
        assert_eq!(frame.size.width, 76.0);
        assert_eq!(frame.size.height, 76.0);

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

        assert_eq!(l1.len(), 35, "Livello 1 deve avere esattamente 35 tasti");
        assert_eq!(l2.len(), 35, "Livello 2 deve avere esattamente 35 tasti");

        for i in 0..35 {
            let b1 = &l1[i];
            let b2 = &l2[i];

            // Posizioni fisiche identiche tra i due livelli
            assert_eq!(
                (b1.x, b1.y, b1.width, b1.height),
                (b2.x, b2.y, b2.width, b2.height),
                "La posizione fisica del tasto {} deve coincidere tra i due livelli",
                i + 1
            );

            // Per i tasti a due funzioni, i titoli devono differire tra i livelli
            if i != 10 && i != 15 {
                assert_ne!(
                    b1.title,
                    b2.title,
                    "Il titolo del tasto {} deve cambiare tra i livelli",
                    i + 1
                );
            }

            // Tooltip nel formato richiesto con em-dash
            assert!(b1.tooltip.contains(" — "));
            assert!(b2.tooltip.contains(" — "));
        }

        // Verifica unicità globale di tutte le scorciatoie Option registrate nell'app
        let all_option_keys = [
            "u", "3", "w", "d", "n", "q", "b", "l", "g", "s", "c", "t", "i", "x", "y", "p", "e",
            "f", "h", "o", "z", "j", "k", "v", "m", "r", "2", "a",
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
            28,
            "Devono esserci esattamente 28 scorciatoie Option distinte"
        );
    }

    #[test]
    fn test_angle_button_exists_and_tooltip() {
        let deg_spec = angle_button_spec(true);
        assert_eq!(deg_spec.title, "Deg");
        assert!(deg_spec.tooltip.contains("unità degli angoli: gradi — ⌥A"));
        assert_eq!(deg_spec.shortcut, "⌥A");
        assert_eq!(deg_spec.x, 20.0);
        assert_eq!(deg_spec.y, 704.0);
        assert_eq!(deg_spec.width, 44.0);
        assert_eq!(deg_spec.height, 24.0);

        let rad_spec = angle_button_spec(false);
        assert_eq!(rad_spec.title, "Rad");
        assert!(
            rad_spec
                .tooltip
                .contains("unità degli angoli: radianti — ⌥A")
        );
        assert_eq!(rad_spec.shortcut, "⌥A");
        assert_eq!(rad_spec.x, 20.0);
        assert_eq!(rad_spec.y, 704.0);
        assert_eq!(rad_spec.width, 44.0);
        assert_eq!(rad_spec.height, 24.0);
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
        assert_eq!(action_to_op("EE"), Some(Op::Ee));
        assert_eq!(action_to_op("ee"), Some(Op::Ee));
        assert_eq!(action_to_op("√"), Some(Op::Sqrt));
        assert_eq!(action_to_op("sqrt"), Some(Op::Sqrt));
        assert_eq!(action_to_op("∛"), Some(Op::Cbrt));
        assert_eq!(action_to_op("cbrt"), Some(Op::Cbrt));
        assert_eq!(action_to_op("ln"), Some(Op::Ln));
        assert_eq!(action_to_op("log"), Some(Op::Log10));
        assert_eq!(action_to_op("sin"), Some(Op::Sin));
        assert_eq!(action_to_op("cos"), Some(Op::Cos));
        assert_eq!(action_to_op("tan"), Some(Op::Tan));

        // 12 funzioni scientifiche Livello 2
        assert_eq!(action_to_op("1/x"), Some(Op::Inv));
        assert_eq!(action_to_op("inv"), Some(Op::Inv));
        assert_eq!(action_to_op("e^x"), Some(Op::Exp));
        assert_eq!(action_to_op("exp"), Some(Op::Exp));
        assert_eq!(action_to_op("ʸ√x"), Some(Op::NthRoot));
        assert_eq!(action_to_op("yroot"), Some(Op::NthRoot));
        assert_eq!(action_to_op("π"), Some(Op::Pi));
        assert_eq!(action_to_op("pi"), Some(Op::Pi));
        assert_eq!(action_to_op("e"), Some(Op::E));
        assert_eq!(action_to_op("x!"), Some(Op::Factorial));
        assert_eq!(action_to_op("fact"), Some(Op::Factorial));
        assert_eq!(action_to_op("!"), Some(Op::Factorial));
        assert_eq!(action_to_op("sinh"), Some(Op::Sinh));
        assert_eq!(action_to_op("cosh"), Some(Op::Cosh));
        assert_eq!(action_to_op("tanh"), Some(Op::Tanh));
        assert_eq!(action_to_op("sin⁻¹"), Some(Op::Asin));
        assert_eq!(action_to_op("asin"), Some(Op::Asin));
        assert_eq!(action_to_op("cos⁻¹"), Some(Op::Acos));
        assert_eq!(action_to_op("acos"), Some(Op::Acos));
        assert_eq!(action_to_op("tan⁻¹"), Some(Op::Atan));
        assert_eq!(action_to_op("atan"), Some(Op::Atan));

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

        assert_eq!(action_to_op("enter"), Some(Op::Enter));
        assert_eq!(action_to_op("ENTER↑"), Some(Op::Enter));
        assert_eq!(action_to_op("lastx"), Some(Op::LastX));
        assert_eq!(action_to_op("LASTx"), Some(Op::LastX));
        assert_eq!(action_to_op("clx"), Some(Op::ClearX));
        assert_eq!(action_to_op("CLx"), Some(Op::ClearX));
        assert_eq!(action_to_op("CHS"), Some(Op::Neg));
        assert_eq!(action_to_op("EEX"), Some(Op::Ee));
        assert_eq!(action_to_op("yˣ"), Some(Op::Pow));
        assert_eq!(action_to_op("eˣ"), Some(Op::Exp));
        assert_eq!(action_to_op("√x"), Some(Op::Sqrt));
        assert_eq!(action_to_op("x⇄y"), Some(Op::Swap));

        assert_eq!(action_to_op("0"), None);
        assert_eq!(action_to_op("C"), None);
        assert_eq!(action_to_op("⌫"), None);
        assert_eq!(action_to_op("←"), None);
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
        assert_eq!(WINDOW_WIDTH_STANDARD, 360.0);
        assert_eq!(WINDOW_WIDTH_SCIENTIFIC, 444.0);
        assert_eq!(WINDOW_WIDTH_PROGRAMMER, 528.0);
        assert_eq!(WINDOW_HEIGHT_STANDARD, 660.0);
        assert_eq!(WINDOW_HEIGHT_SCIENTIFIC, 880.0);
        assert_eq!(WINDOW_HEIGHT_PROGRAMMER, 840.0);
        assert_eq!(WINDOW_HEIGHT, 660.0);

        // Colonne tastierino
        assert_eq!(KEYPAD_COLS_STANDARD, [16.0, 100.0, 184.0, 268.0]);
        assert_eq!(
            KEYPAD_COLS_SCIENTIFIC,
            [16.0, 100.0, 184.0, 268.0, 352.0, 436.0]
        );

        // Dimensioni tastierino
        let keypad = keypad_button_specs(false);
        assert_eq!(keypad.len(), 20);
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
        assert_eq!(std_caps.len(), 7);
        for cap in &std_caps {
            assert_eq!(cap.width, 40.0);
            assert_eq!(cap.height, 28.0);
            assert_eq!(cap.font_size, 12.0);
            assert_eq!(cap.y, 440.0);
            assert!(!cap.is_orange);
        }
        assert_eq!(std_caps[0].x, 16.0);
        assert_eq!(std_caps[6].x, 304.0);

        let sci_caps = capsule_button_specs(true);
        assert_eq!(sci_caps.len(), 7);
        for cap in &sci_caps {
            assert_eq!(cap.width, 40.0);
            assert_eq!(cap.height, 28.0);
            assert_eq!(cap.font_size, 12.0);
            assert_eq!(cap.y, 524.0);
        }
        assert_eq!(sci_caps[0].x, 184.0);
        assert_eq!(sci_caps[6].x, 472.0);

        // Commutatore vista accanto a Deg/Rad (x = 72, altezza 24)
        let toggle_std = toggle_button_spec(ViewMode::Standard);
        assert_eq!(toggle_std.title, "Std");
        assert_eq!(toggle_std.width, toggle_button_width());
        assert_eq!(toggle_std.height, 24.0);
        assert_eq!(toggle_std.y, 484.0);
        assert_eq!(toggle_std.x, 72.0);

        let toggle_sci = toggle_button_spec(ViewMode::Scientific);
        assert_eq!(toggle_sci.title, "Sci");
        assert_eq!(toggle_sci.width, toggle_button_width());
        assert_eq!(toggle_sci.height, 24.0);
        assert_eq!(toggle_sci.y, 704.0);
        assert_eq!(toggle_sci.x, 72.0);

        let toggle_prog = toggle_button_spec(ViewMode::Programmer);
        assert_eq!(toggle_prog.title, "Prog");
        assert_eq!(toggle_prog.width, toggle_button_width());
        assert_eq!(toggle_prog.height, 24.0);
        assert_eq!(toggle_prog.y, 664.0);
        assert_eq!(toggle_prog.x, 72.0);

        // Tasto 2º (Riga 3, Colonna 1 a y = 436)
        let second_btn = second_button_spec(false);
        assert_eq!(second_btn.title, "2º");
        assert_eq!(second_btn.x, 16.0);
        assert_eq!(second_btn.y, 436.0);
        assert_eq!(second_btn.width, 76.0);
        assert_eq!(second_btn.height, 76.0);

        // 35 Tasti scientifici HP-41CX (5 colonne x 8 righe)
        let sci_btns = scientific_button_specs();
        assert_eq!(sci_btns.len(), 35);
        for btn in &sci_btns {
            if btn.title == "ENTER↑" {
                assert_eq!(btn.width, 160.0);
            } else {
                assert_eq!(btn.width, 76.0);
            }
            assert_eq!(btn.height, 76.0);
            assert!(HP41_COLS.contains(&btn.x));
            assert!(HP41_ROWS_Y.contains(&btn.y));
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
        assert_eq!(key_to_action("d"), Some("dup"));
        assert_eq!(key_to_action("D"), Some("drop"));
        assert_eq!(key_to_action("r"), Some("R↓"));
        assert_eq!(key_to_action("R"), Some("R↑"));

        assert_eq!(key_to_action("q"), None);
        assert_eq!(key_to_action("a"), None);
    }

    #[test]
    fn test_option_key_mappings() {
        // 12 funzioni scientifiche Livello 1
        assert_eq!(option_key_to_action("q"), Some("√"));
        assert_eq!(option_key_to_action("Q"), Some("√"));
        assert_eq!(option_key_to_action("l"), Some("ln"));
        assert_eq!(option_key_to_action("L"), Some("ln"));
        assert_eq!(option_key_to_action("g"), Some("log"));
        assert_eq!(option_key_to_action("G"), Some("log"));
        assert_eq!(option_key_to_action("s"), Some("sin"));
        assert_eq!(option_key_to_action("S"), Some("sin"));
        assert_eq!(option_key_to_action("c"), Some("cos"));
        assert_eq!(option_key_to_action("C"), Some("cos"));
        assert_eq!(option_key_to_action("t"), Some("tan"));
        assert_eq!(option_key_to_action("T"), Some("tan"));
        assert_eq!(option_key_to_action("u"), Some("x²"));
        assert_eq!(option_key_to_action("U"), Some("x²"));
        assert_eq!(option_key_to_action("3"), Some("x³"));
        assert_eq!(option_key_to_action("w"), Some("xʸ"));
        assert_eq!(option_key_to_action("W"), Some("xʸ"));
        assert_eq!(option_key_to_action("d"), Some("10ˣ"));
        assert_eq!(option_key_to_action("D"), Some("10ˣ"));
        assert_eq!(option_key_to_action("n"), Some("EE"));
        assert_eq!(option_key_to_action("N"), Some("EE"));
        assert_eq!(option_key_to_action("b"), Some("∛"));
        assert_eq!(option_key_to_action("B"), Some("∛"));

        // 12 funzioni scientifiche Livello 2
        assert_eq!(option_key_to_action("i"), Some("1/x"));
        assert_eq!(option_key_to_action("I"), Some("1/x"));
        assert_eq!(option_key_to_action("x"), Some("e^x"));
        assert_eq!(option_key_to_action("X"), Some("e^x"));
        assert_eq!(option_key_to_action("y"), Some("ʸ√x"));
        assert_eq!(option_key_to_action("Y"), Some("ʸ√x"));
        assert_eq!(option_key_to_action("p"), Some("π"));
        assert_eq!(option_key_to_action("P"), Some("π"));
        assert_eq!(option_key_to_action("e"), Some("e"));
        assert_eq!(option_key_to_action("E"), Some("e"));
        assert_eq!(option_key_to_action("f"), Some("x!"));
        assert_eq!(option_key_to_action("F"), Some("x!"));
        assert_eq!(option_key_to_action("h"), Some("sinh"));
        assert_eq!(option_key_to_action("H"), Some("sinh"));
        assert_eq!(option_key_to_action("o"), Some("cosh"));
        assert_eq!(option_key_to_action("O"), Some("cosh"));
        assert_eq!(option_key_to_action("z"), Some("tanh"));
        assert_eq!(option_key_to_action("Z"), Some("tanh"));
        assert_eq!(option_key_to_action("j"), Some("sin⁻¹"));
        assert_eq!(option_key_to_action("J"), Some("sin⁻¹"));
        assert_eq!(option_key_to_action("k"), Some("cos⁻¹"));
        assert_eq!(option_key_to_action("K"), Some("cos⁻¹"));
        assert_eq!(option_key_to_action("v"), Some("tan⁻¹"));
        assert_eq!(option_key_to_action("V"), Some("tan⁻¹"));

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

        // Tasti non mappati
        assert_eq!(option_key_to_action("1"), None);
        assert_eq!(option_key_to_action("4"), None);
    }

    #[test]
    fn test_pending_state_machine() {
        // STO -> cifra -> Command::Store(n)
        for digit in 0..=9 {
            let key = digit.to_string();
            let (outcome, next) = PendingState::Store.handle_key(&key).expect("gestito");
            assert_eq!(next, PendingState::None);
            assert_eq!(outcome, PendingOutcome::Execute(Command::Store(digit)));
        }

        // RCL -> cifra -> Command::Recall(n)
        for digit in 0..=9 {
            let key = digit.to_string();
            let (outcome, next) = PendingState::Recall.handle_key(&key).expect("gestito");
            assert_eq!(next, PendingState::None);
            assert_eq!(outcome, PendingOutcome::Execute(Command::Recall(digit)));
        }

        // STO -> Esc ("C") -> annullata con azzeramento
        let (outcome, next) = PendingState::Store.handle_key("C").expect("gestito");
        assert_eq!(next, PendingState::None);
        assert_eq!(outcome, PendingOutcome::CancelAndClear);

        // RCL -> Esc ("C") -> annullata con azzeramento
        let (outcome, next) = PendingState::Recall.handle_key("C").expect("gestito");
        assert_eq!(next, PendingState::None);
        assert_eq!(outcome, PendingOutcome::CancelAndClear);

        // STO -> altro tasto -> annullata e tasto ignorato
        for other in &[
            "+", "−", "×", "÷", "enter", "x↔y", "dup", "drop", "invalid", "q",
        ] {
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
        assert_eq!(mode.window_width(), 360.0);
        assert_eq!(mode.window_height(), 660.0);
        assert_eq!(toggle_button_spec(mode).title, "Std");

        mode = mode.cycle();
        assert!(mode.is_scientific());
        assert!(!mode.is_programmer());
        assert_eq!(mode.window_width(), 444.0);
        assert_eq!(mode.window_height(), 880.0);
        assert_eq!(toggle_button_spec(mode).title, "Sci");

        mode = mode.cycle();
        assert!(!mode.is_scientific());
        assert!(mode.is_programmer());
        assert_eq!(mode.window_width(), 528.0);
        assert_eq!(mode.window_height(), 840.0);
        assert_eq!(toggle_button_spec(mode).title, "Prog");

        mode = mode.cycle();
        assert_eq!(mode, ViewMode::Standard);
        assert_eq!(mode.window_width(), 360.0);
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
            // 1. Per Standard e Programmer: capsule_y == top_del_gruppo_piu_alto + 12
            // Nella vista scientifica HP-41CX le capsule sono rimosse dalla superficie
            if mode != ViewMode::Scientific {
                let top_keypad = match mode {
                    ViewMode::Standard => {
                        let k = keypad_button_specs(false);
                        k.iter().map(|b| b.y + b.height).fold(0.0, f64::max)
                    }
                    ViewMode::Programmer => {
                        let h = hex_button_specs();
                        h.iter().map(|b| b.y + b.height).fold(0.0, f64::max)
                    }
                    ViewMode::Scientific => unreachable!(),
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

                // 2. Per Standard e Programmer: display_y_bottom == top_del_gruppo_sotto + 12
                let expected_display_bottom = match mode {
                    ViewMode::Standard => mode.capsule_y() + CAPSULE_HEIGHT + 12.0,
                    ViewMode::Programmer => {
                        let base_specs = base_button_specs();
                        let base_top = base_specs
                            .iter()
                            .map(|b| b.y + b.height)
                            .fold(0.0, f64::max);
                        base_top + 12.0
                    }
                    ViewMode::Scientific => unreachable!(),
                };
                assert_eq!(
                    mode.display_base_y(),
                    expected_display_bottom,
                    "Regola 2 fallita in {:?}: display_base_y ({}) != atteso ({})",
                    mode,
                    mode.display_base_y(),
                    expected_display_bottom
                );
            } else {
                // In Scientifica (HP-41CX) il display sta a display_base_y = 700.0 (top tastiera a 680, gap 20 con riga modi a 682)
                assert_eq!(mode.display_base_y(), 700.0);
            }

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
                    assert!(
                        sz.width <= slot.width,
                        "Etichetta '{} / {}' (second={}, dark={}) eccede larghezza {}: {:.1}",
                        slot.level2_title,
                        slot.level1_title,
                        is_second,
                        is_dark,
                        slot.width,
                        sz.width
                    );
                    assert!(
                        sz.height <= slot.height,
                        "Etichetta '{} / {}' (second={}, dark={}) eccede altezza {}: {:.1}",
                        slot.level2_title,
                        slot.level1_title,
                        is_second,
                        is_dark,
                        slot.height,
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
        for mode in [AngleMode::Deg, AngleMode::Rad] {
            let s = angle_mode_as_str(mode);
            let parsed = angle_mode_from_str_lossy(s);
            assert_eq!(parsed, mode);
        }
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

    #[test]
    fn test_nsuserdefaults_persistence_roundtrip() {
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
        for angle in [AngleMode::Deg, AngleMode::Rad] {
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

        // Ripristina stato pulito di default
        save_pref_view_mode(ViewMode::Standard);
        save_pref_angle_mode(AngleMode::Deg);
        save_pref_programmer_base(Base::Hex);
        save_pref_appearance(AppearanceMode::System);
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
            mode_buttons: Vec::new(),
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

        // 1. Iniziale: Sistema
        assert_eq!(controller.appearance_mode(), AppearanceMode::System);
        assert_eq!(menu_item.title().to_string(), "Aspetto: Sistema");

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
    }

    #[test]
    fn test_hp41_layout_grid_structure() {
        assert_eq!(
            SCI_SLOTS.len(),
            35,
            "La griglia HP-41CX deve avere esattamente 35 tasti fisici"
        );
        assert_eq!(WINDOW_WIDTH_SCIENTIFIC, 444.0);
        assert_eq!(WINDOW_HEIGHT_SCIENTIFIC, 880.0);

        // 5 colonne da 76 con passo 84: x = 16, 100, 184, 268, 352
        assert_eq!(HP41_COLS, [16.0, 100.0, 184.0, 268.0, 352.0]);
        // 8 righe dal basso: y = 16 a y = 604
        assert_eq!(
            HP41_ROWS_Y,
            [604.0, 520.0, 436.0, 352.0, 268.0, 184.0, 100.0, 16.0]
        );

        // Verifica che ogni tasto appartenga alla riga e colonna attese
        for slot in &SCI_SLOTS {
            assert!(slot.row >= 1 && slot.row <= 8);
            assert!(slot.col >= 1 && slot.col <= 5);
            assert_eq!(slot.y, HP41_ROWS_Y[slot.row - 1]);
            assert_eq!(slot.x, HP41_COLS[slot.col - 1]);
            assert_eq!(slot.height, 76.0);
            if slot.slot == 15 {
                // ENTER↑ è largo 2 colonne (160 pt)
                assert_eq!(slot.width, 160.0);
                assert_eq!(slot.level1_title, "ENTER↑");
            } else {
                assert_eq!(slot.width, 76.0);
            }
        }

        // Il turno dorato (2º) è un tasto proprio nella riga sopra ENTER↑ (riga 3, colonna 1)
        let second_slot = &SCI_SLOTS[10];
        assert_eq!(second_slot.row, 3);
        assert_eq!(second_slot.col, 1);
        assert_eq!(second_slot.x, 16.0);
        assert_eq!(second_slot.y, 436.0);
        assert_eq!(second_slot.level1_title, "2º");

        // Tasto ENTER↑ è in riga 4, colonna 1-2
        let enter_slot = &SCI_SLOTS[15];
        assert_eq!(enter_slot.row, 4);
        assert_eq!(enter_slot.col, 1);
        assert_eq!(enter_slot.width, 160.0);
        assert_eq!(enter_slot.y, 352.0);

        // Verifica riga 4: ENTER↑ (1-2), CHS (3), EEX (4), ← (5)
        assert_eq!(SCI_SLOTS[16].col, 3);
        assert_eq!(SCI_SLOTS[16].level1_title, "CHS");
        assert_eq!(SCI_SLOTS[17].col, 4);
        assert_eq!(SCI_SLOTS[17].level1_title, "EEX");
        assert_eq!(SCI_SLOTS[18].col, 5);
        assert_eq!(SCI_SLOTS[18].level1_title, "←");

        // Verifica righe 5-8: colonne 1..4
        for r in 5..=8 {
            let row_slots: Vec<&SciKeySlot> = SCI_SLOTS.iter().filter(|s| s.row == r).collect();
            assert_eq!(
                row_slots.len(),
                4,
                "Riga {} deve avere 4 tasti (colonne 1..4)",
                r
            );
            assert_eq!(row_slots[0].col, 1);
            assert_eq!(row_slots[1].col, 2);
            assert_eq!(row_slots[2].col, 3);
            assert_eq!(row_slots[3].col, 4);
        }
    }

    #[test]
    fn test_hp41_action_to_command_mappings() {
        // 1. π ha LASTx come dorata nella riga 8:
        // Slot 32 (cifra 0) ha π come dorata -> Op::Pi
        assert_eq!(SCI_SLOTS[32].level1_title, "0");
        assert_eq!(SCI_SLOTS[32].level2_title, "π");
        assert_eq!(action_to_op("π"), Some(Op::Pi));

        // Slot 33 (punto decimale) ha LASTx come dorata -> Op::LastX
        assert_eq!(SCI_SLOTS[33].level1_title, ".");
        assert_eq!(SCI_SLOTS[33].level2_title, "LASTx");
        assert_eq!(action_to_op("LASTx"), Some(Op::LastX));

        // 2. ← ha CLx come dorata nella riga 4:
        assert_eq!(SCI_SLOTS[18].level1_title, "←");
        assert_eq!(SCI_SLOTS[18].level2_title, "CLx");
        assert_eq!(action_to_op("CLx"), Some(Op::ClearX));

        // Verifica semantica con il motore
        let mut engine = Engine::new();
        engine.eval_line("10 20 +").expect("eval");
        assert_eq!(engine.top(), Some(Value::Real(30.0)));
        assert_eq!(engine.last_x(), Value::Real(20.0));

        // LASTx ricarica 20 nello stack
        engine.apply(Op::LastX).expect("lastx");
        assert_eq!(engine.top(), Some(Value::Real(20.0)));

        // CLx azzera la cima
        engine.apply(Op::ClearX).expect("clx");
        assert_eq!(engine.top(), Some(Value::Real(0.0)));

        // ENTER↑ duplica la cima
        engine.apply(Op::Enter).expect("enter");
        assert_eq!(engine.top(), Some(Value::Real(0.0)));
    }

    fn is_mapped_action(action: &str) -> bool {
        action_to_op(action).is_some()
            || matches!(
                action,
                "0" | "1"
                    | "2"
                    | "3"
                    | "4"
                    | "5"
                    | "6"
                    | "7"
                    | "8"
                    | "9"
                    | "."
                    | ","
                    | "STO"
                    | "RCL"
                    | "2º"
                    | "ENTER↑"
                    | "←"
            )
    }

    #[test]
    fn test_all_grid_keys_mapped_or_placeholder() {
        for slot in &SCI_SLOTS {
            let p = slot.level1_title;
            assert!(
                is_mapped_action(p) ^ is_placeholder_key(p),
                "Tasto primario '{}' dello slot {} deve essere o mappato o in PLACEHOLDER_KEYS (esclusivo)",
                p,
                slot.slot
            );

            if slot.slot != 10 && slot.slot != 15 {
                let g = slot.level2_title;
                assert!(
                    is_mapped_action(g) ^ is_placeholder_key(g),
                    "Tasto dorato '{}' dello slot {} deve essere o mappato o in PLACEHOLDER_KEYS (esclusivo)",
                    g,
                    slot.slot
                );
            }
        }

        // Anche i 3 tasti di modo USER, PRGM, ALPHA devono essere inerti
        for mode_key in &["USER", "PRGM", "ALPHA"] {
            assert!(is_placeholder_key(mode_key));
            assert!(!is_mapped_action(mode_key));
        }
    }

    #[test]
    fn test_placeholder_keys_not_mapped() {
        assert_eq!(PLACEHOLDER_KEYS.len(), 29);
        for key in &PLACEHOLDER_KEYS {
            assert!(
                !is_mapped_action(key),
                "Il tasto inerte '{}' non deve essere mappato nel motore o controller",
                key
            );
            assert_eq!(
                action_to_op(key),
                None,
                "Il tasto inerte '{}' non deve mappare su alcuna Op",
                key
            );
        }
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
        assert_eq!(sci_spec.y, 704.0);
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
    fn test_display_workflow_enter_number_op() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedSystemFontOfSize_weight(22.0, weight);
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
            mtm,
        );
        let dummy_btn = NSButton::new(mtm);
        controller.attach_views(AttachedViews {
            window: None,
            toggle_button: dummy_btn.clone(),
            second_button: dummy_btn.clone(),
            angle_button: dummy_btn.clone(),
            scientific_buttons: Vec::new(),
            mode_buttons: Vec::new(),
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
        controller.handle_action("ENTER↑");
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
}
