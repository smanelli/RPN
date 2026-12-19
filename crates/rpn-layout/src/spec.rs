//! Specifiche dei pulsanti e posizionamento obiettivo dei widget.

use rpn_core::{AngleMode, Op};

use crate::action::action_to_op;
use crate::cycle::ViewMode;
use crate::geometry::*;
use crate::scale::{Rect, Scale};

/// Specifica di configurazione e geometria per un pulsante dell'interfaccia.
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

impl ButtonSpec {
    /// Restituisce una copia della specifica scalata per il fattore dato.
    ///
    /// Posizione (`x`, `y`), dimensioni (`width`, `height`) e corpo del carattere (`font_size`)
    /// vengono moltiplicati per il fattore di scala.
    /// Testi (`title`, `tooltip`, `shortcut`) e flag stilistici (`is_orange`) rimangono invariati.
    #[must_use]
    pub fn scaled(self, scale: Scale) -> Self {
        Self {
            title: self.title,
            tooltip: self.tooltip,
            shortcut: self.shortcut,
            is_orange: self.is_orange,
            font_size: scale.apply(self.font_size),
            x: scale.apply(self.x),
            y: scale.apply(self.y),
            width: scale.apply(self.width),
            height: scale.apply(self.height),
        }
    }

    /// Alias di [`scaled`](Self::scaled) per comodità.
    #[must_use]
    pub fn scale(self, scale: Scale) -> Self {
        self.scaled(scale)
    }

    /// Restituisce il rettangolo geometrico del pulsante.
    #[must_use]
    pub const fn rect(&self) -> Rect {
        Rect {
            x: self.x,
            y: self.y,
            width: self.width,
            height: self.height,
        }
    }
}

/// Definizione statica di un tasto nel tastierino numerico base.
#[derive(Debug, Clone, Copy)]
pub struct KeyDef {
    pub title: &'static str,
    pub tooltip: &'static str,
    pub shortcut: &'static str,
    pub is_orange: bool,
    pub font_size: f64,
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
/// Disposte a fascia orizzontale su 2 righe x 6 colonne (Fase 9n):
/// - Riga 6 (y = 484): slot 0..5 (x²..sin)
/// - Riga 5 (y = 436): slot 6..11 (cos..1/x)
pub const SCI_SLOTS: [SciKeySlot; 12] = [
    // Pos 1 (Row 6, Col 0: x = 16.0, y = 484.0)
    SciKeySlot {
        slot: 0,
        x: SCI_COLS[0],
        y: SCI_ROW_2_Y,
        level1_title: "x²",
        level1_desc: "quadrato",
        level1_shortcut: "⌥U",
        level2_title: "√x",
        level2_desc: "radice quadrata",
        level2_shortcut: "⌥Q",
        tooltip: "quadrato — ⌥U · con 2º: radice quadrata (⌥Q)",
    },
    // Pos 2 (Row 6, Col 1: x = 100.0, y = 484.0)
    SciKeySlot {
        slot: 1,
        x: SCI_COLS[1],
        y: SCI_ROW_2_Y,
        level1_title: "x³",
        level1_desc: "cubo",
        level1_shortcut: "⌥3",
        level2_title: "∛x",
        level2_desc: "radice cubica",
        level2_shortcut: "⌥B",
        tooltip: "cubo — ⌥3 · con 2º: radice cubica (⌥B)",
    },
    // Pos 3 (Row 6, Col 2: x = 184.0, y = 484.0)
    SciKeySlot {
        slot: 2,
        x: SCI_COLS[2],
        y: SCI_ROW_2_Y,
        level1_title: "xʸ",
        level1_desc: "x elevato a y",
        level1_shortcut: "⌥W",
        level2_title: "ʸ√x",
        level2_desc: "radice y-esima di x",
        level2_shortcut: "⌥Y",
        tooltip: "x elevato a y — ⌥W · con 2º: radice y-esima di x (⌥Y)",
    },
    // Pos 4 (Row 6, Col 3: x = 268.0, y = 484.0)
    SciKeySlot {
        slot: 3,
        x: SCI_COLS[3],
        y: SCI_ROW_2_Y,
        level1_title: "10ˣ",
        level1_desc: "10 elevato a x",
        level1_shortcut: "⌥D",
        level2_title: "log",
        level2_desc: "logaritmo in base 10",
        level2_shortcut: "⌥G",
        tooltip: "10 elevato a x — ⌥D · con 2º: logaritmo in base 10 (⌥G)",
    },
    // Pos 5 (Row 6, Col 4: x = 352.0, y = 484.0)
    SciKeySlot {
        slot: 4,
        x: SCI_COLS[4],
        y: SCI_ROW_2_Y,
        level1_title: "eˣ",
        level1_desc: "e elevato a x",
        level1_shortcut: "⌥X",
        level2_title: "ln",
        level2_desc: "logaritmo naturale",
        level2_shortcut: "⌥L",
        tooltip: "e elevato a x — ⌥X · con 2º: logaritmo naturale (⌥L)",
    },
    // Pos 6 (Row 6, Col 5: x = 436.0, y = 484.0)
    SciKeySlot {
        slot: 5,
        x: SCI_COLS[5],
        y: SCI_ROW_2_Y,
        level1_title: "sin",
        level1_desc: "seno",
        level1_shortcut: "⌥S",
        level2_title: "sin⁻¹",
        level2_desc: "arcoseno",
        level2_shortcut: "⌥J",
        tooltip: "seno — ⌥S · con 2º: arcoseno (⌥J)",
    },
    // Pos 7 (Row 5, Col 0: x = 16.0, y = 436.0)
    SciKeySlot {
        slot: 6,
        x: SCI_COLS[0],
        y: SCI_ROW_1_Y,
        level1_title: "cos",
        level1_desc: "coseno",
        level1_shortcut: "⌥C",
        level2_title: "cos⁻¹",
        level2_desc: "arcocoseno",
        level2_shortcut: "⌥K",
        tooltip: "coseno — ⌥C · con 2º: arcocoseno (⌥K)",
    },
    // Pos 8 (Row 5, Col 1: x = 100.0, y = 436.0)
    SciKeySlot {
        slot: 7,
        x: SCI_COLS[1],
        y: SCI_ROW_1_Y,
        level1_title: "tan",
        level1_desc: "tangente",
        level1_shortcut: "⌥T",
        level2_title: "tan⁻¹",
        level2_desc: "arcotangente",
        level2_shortcut: "⌥V",
        tooltip: "tangente — ⌥T · con 2º: arcotangente (⌥V)",
    },
    // Pos 9 (Row 5, Col 2: x = 184.0, y = 436.0)
    SciKeySlot {
        slot: 8,
        x: SCI_COLS[2],
        y: SCI_ROW_1_Y,
        level1_title: "sinh",
        level1_desc: "seno iperbolico",
        level1_shortcut: "⌥H",
        level2_title: "sinh⁻¹",
        level2_desc: "arcoseno iperbolico",
        level2_shortcut: "⌥4",
        tooltip: "seno iperbolico — ⌥H · con 2º: arcoseno iperbolico (⌥4)",
    },
    // Pos 10 (Row 5, Col 3: x = 268.0, y = 436.0)
    SciKeySlot {
        slot: 9,
        x: SCI_COLS[3],
        y: SCI_ROW_1_Y,
        level1_title: "cosh",
        level1_desc: "coseno iperbolico",
        level1_shortcut: "⌥O",
        level2_title: "cosh⁻¹",
        level2_desc: "arcocoseno iperbolico",
        level2_shortcut: "⌥5",
        tooltip: "coseno iperbolico — ⌥O · con 2º: arcocoseno iperbolico (⌥5)",
    },
    // Pos 11 (Row 5, Col 4: x = 352.0, y = 436.0)
    SciKeySlot {
        slot: 10,
        x: SCI_COLS[4],
        y: SCI_ROW_1_Y,
        level1_title: "tanh",
        level1_desc: "tangente iperbolica",
        level1_shortcut: "⌥Z",
        level2_title: "tanh⁻¹",
        level2_desc: "arcotangente iperbolica",
        level2_shortcut: "⌥6",
        tooltip: "tangente iperbolica — ⌥Z · con 2º: arcotangente iperbolica (⌥6)",
    },
    // Pos 12 (Row 5, Col 5: x = 436.0, y = 436.0)
    SciKeySlot {
        slot: 11,
        x: SCI_COLS[5],
        y: SCI_ROW_1_Y,
        level1_title: "1/x",
        level1_desc: "uno su X",
        level1_shortcut: "⌥I",
        level2_title: "x!",
        level2_desc: "fattoriale",
        level2_shortcut: "⌥F",
        tooltip: "uno su X — ⌥I · con 2º: fattoriale (⌥F)",
    },
];

/// Risolve l'azione testuale per uno slot scientifico (0..12) e un livello (1 se false, 2 se true).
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
#[must_use]
pub fn scientific_op_for_slot(slot: usize, is_second: bool) -> Option<Op> {
    scientific_action_for_slot(slot, is_second).and_then(action_to_op)
}

/// Specifiche dei 12 tasti scientifici (2 righe x 6 colonne) in base al livello attivo (1 o 2).
#[must_use]
pub fn scientific_button_specs_level(is_second: bool) -> [ButtonSpec; 12] {
    let mut specs = [ButtonSpec {
        title: "",
        tooltip: "",
        shortcut: "",
        is_orange: false,
        font_size: 16.0,
        x: 0.0,
        y: 0.0,
        width: SCI_BUTTON_WIDTH,
        height: SCI_BUTTON_HEIGHT,
    }; 12];

    for (i, spec) in specs.iter_mut().enumerate() {
        let slot = &SCI_SLOTS[i];
        let (title, shortcut) = if is_second {
            (slot.level2_title, slot.level2_shortcut)
        } else {
            (slot.level1_title, slot.level1_shortcut)
        };
        *spec = ButtonSpec {
            title,
            tooltip: slot.tooltip,
            shortcut,
            is_orange: false,
            font_size: 16.0,
            x: slot.x,
            y: slot.y,
            width: SCI_BUTTON_WIDTH,
            height: SCI_BUTTON_HEIGHT,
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
    let y = mode.capsule_y();
    let tooltip = match mode {
        ViewMode::Standard | ViewMode::Programmer => "seconda funzione: attiva CLX — ⌥2",
        ViewMode::Scientific => "seconda funzione: inverte i tasti scientifici — ⌥2",
    };
    ButtonSpec {
        title: "2º",
        tooltip,
        shortcut: "⌥2",
        is_orange: false,
        font_size: 13.0,
        x: SECOND_BUTTON_X,
        y,
        width: SECOND_BUTTON_WIDTH,
        height: SECOND_BUTTON_HEIGHT,
    }
}

/// Titolo sintetico dell'angolo a tre stati («deg», «rad», «grad») con quello attivo evidenziato in maiuscolo.
#[must_use]
pub fn angle_button_title(mode: AngleMode) -> &'static str {
    // Solo lo stato attuale, come il commutatore di modalita' della calcolatrice:
    // indicazione di Stefano dell'8/12/2026. Le tre parole insieme, con quella attiva in
    // maiuscolo, non entravano nel tasto a una misura leggibile.
    match mode {
        AngleMode::Deg => "DEG",
        AngleMode::Rad => "RAD",
        AngleMode::Grad => "GRAD",
    }
}

/// Specifica del tasto commutatore gradi/radianti/gradi centesimali sulla riga delle capsule.
#[must_use]
pub fn angle_button_spec_for_mode(view: ViewMode, mode: AngleMode) -> ButtonSpec {
    let title = angle_button_title(mode);
    let tooltip = match mode {
        AngleMode::Deg => "unità angolare: gradi (DEG) — clicca o premi ⌥A per radianti",
        AngleMode::Rad => {
            "unità angolare: radianti (RAD) — clicca o premi ⌥A per gradi centesimali"
        }
        AngleMode::Grad => "unità angolare: gradi centesimali (GRAD) — clicca o premi ⌥A per gradi",
    };
    ButtonSpec {
        title,
        tooltip,
        shortcut: "⌥A",
        is_orange: false,
        font_size: ANGLE_BUTTON_FONT_SIZE,
        x: ANGLE_BUTTON_X,
        y: view.capsule_y(),
        width: ANGLE_BUTTON_WIDTH,
        height: ANGLE_BUTTON_HEIGHT,
    }
}

/// Specifica del tasto commutatore gradi/radianti/gradi centesimali (retrocompatibilità).
#[must_use]
pub fn angle_button_spec(mode: AngleMode) -> ButtonSpec {
    angle_button_spec_for_mode(ViewMode::Scientific, mode)
}

/// Specifiche dei tasti del tastierino per una determinata modalità.
#[must_use]
pub fn keypad_button_specs_for_mode(mode: ViewMode) -> Vec<ButtonSpec> {
    match mode {
        ViewMode::Standard => keypad_button_specs_standard(),
        ViewMode::Scientific => keypad_button_specs_scientific(),
        ViewMode::Programmer => keypad_button_specs_programmer(),
    }
}

/// Specifiche dei tasti del tastierino (25 in base/scientifica, 20 in programmatore).
#[must_use]
pub fn keypad_button_specs(scientific: bool) -> Vec<ButtonSpec> {
    if scientific {
        keypad_button_specs_scientific()
    } else {
        keypad_button_specs_standard()
    }
}

fn keypad_button_specs_standard() -> Vec<ButtonSpec> {
    // Nella vista Standard allineata alla scientifica (Fase 9r, stile RealCalc):
    // il tastierino a 25 tasti condivide la stessa identica disposizione della scientifica.
    keypad_button_specs_scientific()
}

fn keypad_button_specs_programmer() -> Vec<ButtonSpec> {
    // 20 tasti del tastierino programmatore (Fase 9r, stile RealCalc):
    // - enter in basso a destra su 2 celle adiacenti (x = 352.0, w = 160.0, y = 16.0)
    // - ⌫/CLX in ultima colonna a destra, prima riga (x = 436.0, y = 436.0, allineato ad Hex A)
    // - 18 tasti rimanenti distribuiti ordinatamente sulle 4 colonne (x = 184, 268, 352, 436)
    vec![
        // Riga 4 (y = 352.0)
        // 0: +/− — spostato da x = 184 a x = 268 (fase 9z2): la cella liberata dalle etichette
        // resta cosi' nell'angolo in basso a sinistra, insieme alle altre due, invece di
        // lasciare un buco isolato nella riga di +/− % ÷.
        ButtonSpec {
            title: "+/−",
            tooltip: "cambia segno — n",
            shortcut: "n",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_PROGRAMMER[3], // 268.0
            y: 352.0,
            width: KEYPAD_BUTTON_WIDTH_PROGRAMMER,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // Riga 0 (y = 16.0)
        // 1: 0
        ButtonSpec {
            title: "0",
            tooltip: "cifra 0 — 0",
            shortcut: "0",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_PROGRAMMER[2], // 184.0
            y: 16.0,
            width: KEYPAD_BUTTON_WIDTH_PROGRAMMER,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 2: ,
        ButtonSpec {
            title: ",",
            tooltip: "separatore decimale — , oppure .",
            shortcut: ", oppure .",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_PROGRAMMER[3], // 268.0
            y: 16.0,
            width: KEYPAD_BUTTON_WIDTH_PROGRAMMER,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 3: Enter in basso a destra su 2 celle adiacenti (x = 352.0, w = 160.0)
        ButtonSpec {
            title: "Enter",
            tooltip: "impila il numero — ↩",
            shortcut: "Return / Enter",
            is_orange: true,
            font_size: 18.0,
            x: KEYPAD_COLS_PROGRAMMER[4], // 352.0
            y: 16.0,
            width: SCI_ENTER_BUTTON_WIDTH, // 160.0
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // Riga 1 (y = 100.0)
        // 4: 1
        ButtonSpec {
            title: "1",
            tooltip: "cifra 1 — 1 · con 2º: pi greco (π)",
            shortcut: "1",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_PROGRAMMER[2], // 184.0
            y: 100.0,
            width: KEYPAD_BUTTON_WIDTH_PROGRAMMER,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 5: 2
        ButtonSpec {
            title: "2",
            tooltip: "cifra 2 — 2 · con 2º: costante e (e)",
            shortcut: "2",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_PROGRAMMER[3], // 268.0
            y: 100.0,
            width: KEYPAD_BUTTON_WIDTH_PROGRAMMER,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 6: 3
        ButtonSpec {
            title: "3",
            tooltip: "cifra 3 — 3",
            shortcut: "3",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_PROGRAMMER[4], // 352.0
            y: 100.0,
            width: KEYPAD_BUTTON_WIDTH_PROGRAMMER,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 7: +
        ButtonSpec {
            title: "+",
            tooltip: "più — +",
            shortcut: "+",
            is_orange: true,
            font_size: 24.0,
            x: KEYPAD_COLS_PROGRAMMER[5], // 436.0
            y: 100.0,
            width: KEYPAD_BUTTON_WIDTH_PROGRAMMER,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // Riga 2 (y = 184.0)
        // 8: 4
        ButtonSpec {
            title: "4",
            tooltip: "cifra 4 — 4",
            shortcut: "4",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_PROGRAMMER[2], // 184.0
            y: 184.0,
            width: KEYPAD_BUTTON_WIDTH_PROGRAMMER,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 9: 5
        ButtonSpec {
            title: "5",
            tooltip: "cifra 5 — 5",
            shortcut: "5",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_PROGRAMMER[3], // 268.0
            y: 184.0,
            width: KEYPAD_BUTTON_WIDTH_PROGRAMMER,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 10: 6
        ButtonSpec {
            title: "6",
            tooltip: "cifra 6 — 6",
            shortcut: "6",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_PROGRAMMER[4], // 352.0
            y: 184.0,
            width: KEYPAD_BUTTON_WIDTH_PROGRAMMER,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 11: −
        ButtonSpec {
            title: "−",
            tooltip: "meno — -",
            shortcut: "-",
            is_orange: true,
            font_size: 24.0,
            x: KEYPAD_COLS_PROGRAMMER[5], // 436.0
            y: 184.0,
            width: KEYPAD_BUTTON_WIDTH_PROGRAMMER,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // Riga 3 (y = 268.0)
        // 12: 7
        ButtonSpec {
            title: "7",
            tooltip: "cifra 7 — 7",
            shortcut: "7",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_PROGRAMMER[2], // 184.0
            y: 268.0,
            width: KEYPAD_BUTTON_WIDTH_PROGRAMMER,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 13: 8
        ButtonSpec {
            title: "8",
            tooltip: "cifra 8 — 8",
            shortcut: "8",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_PROGRAMMER[3], // 268.0
            y: 268.0,
            width: KEYPAD_BUTTON_WIDTH_PROGRAMMER,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 14: 9
        ButtonSpec {
            title: "9",
            tooltip: "cifra 9 — 9",
            shortcut: "9",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_PROGRAMMER[4], // 352.0
            y: 268.0,
            width: KEYPAD_BUTTON_WIDTH_PROGRAMMER,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 15: ×
        ButtonSpec {
            title: "×",
            tooltip: "moltiplicato — *",
            shortcut: "*",
            is_orange: true,
            font_size: 24.0,
            x: KEYPAD_COLS_PROGRAMMER[5], // 436.0
            y: 268.0,
            width: KEYPAD_BUTTON_WIDTH_PROGRAMMER,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // Riga 5 (y = 436.0)
        // 16: ⌫ in ultima colonna a destra, prima riga (allineato ad Hex A)
        ButtonSpec {
            title: "⌫",
            tooltip: "cancella l'ultima cifra — ⌫ · con 2º: azzera X (CLX)",
            shortcut: "Backspace / Delete",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_PROGRAMMER[5], // 436.0
            y: 436.0,
            width: KEYPAD_BUTTON_WIDTH_PROGRAMMER,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // Riga 5 (y = 436.0)
        // 17: Clear immediatamente a sinistra di ⌫
        ButtonSpec {
            title: "Clear",
            tooltip: "azzera tutto — Esc",
            shortcut: "Esc",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_PROGRAMMER[4], // 352.0
            y: 436.0,
            width: KEYPAD_BUTTON_WIDTH_PROGRAMMER,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 18: %
        ButtonSpec {
            title: "%",
            tooltip: "percentuale di un valore — %",
            shortcut: "%",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_PROGRAMMER[4], // 352.0
            y: 352.0,
            width: KEYPAD_BUTTON_WIDTH_PROGRAMMER,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 19: ÷
        ButtonSpec {
            title: "÷",
            tooltip: "diviso — /",
            shortcut: "/",
            is_orange: true,
            font_size: 24.0,
            x: KEYPAD_COLS_PROGRAMMER[5], // 436.0
            y: 352.0,
            width: KEYPAD_BUTTON_WIDTH_PROGRAMMER,
            height: KEYPAD_BUTTON_HEIGHT,
        },
    ]
}

fn keypad_button_specs_scientific() -> Vec<ButtonSpec> {
    // 25 tasti del tastierino scientifico (Fase 9n, stile RealCalc):
    // - enter in basso a destra su 2 celle adiacenti (x = 352.0, w = 160.0)
    // - ⌫/CLX in ultima colonna a destra, prima riga (x = 436.0, y = 352.0)
    // - 5 tasti quinta colonna integrati: MOD a (268, 16), nPr a (352, 100),
    //   nCr a (352, 184), EE a (352, 268), Δ% a (352, 352).
    vec![
        // Riga 0 (y = 16.0)
        // 0: +/−
        ButtonSpec {
            title: "+/−",
            tooltip: "cambia segno — n",
            shortcut: "n",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_BOTTOM_COLS[0],
            y: 16.0,
            width: KEYPAD_BOTTOM_BUTTON_WIDTH,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 1: 0
        ButtonSpec {
            title: "0",
            tooltip: "cifra 0 — 0",
            shortcut: "0",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_BOTTOM_COLS[1],
            y: 16.0,
            width: KEYPAD_BOTTOM_BUTTON_WIDTH,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 2: ,
        ButtonSpec {
            title: ",",
            tooltip: "separatore decimale — , oppure .",
            shortcut: ", oppure .",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_BOTTOM_COLS[2],
            y: 16.0,
            width: KEYPAD_BOTTOM_BUTTON_WIDTH,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 3: Enter in basso a destra su due celle adiacenti (x = 352.0, w = 160.0)
        ButtonSpec {
            title: "Enter",
            tooltip: "impila il numero — ↩",
            shortcut: "Return / Enter",
            is_orange: true,
            font_size: 18.0,
            x: KEYPAD_BOTTOM_ENTER_X, // 352.0
            y: 16.0,
            width: SCI_ENTER_BUTTON_WIDTH, // 160.0
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // Riga 1 (y = 100.0)
        // 4: 1
        ButtonSpec {
            title: "1",
            tooltip: "cifra 1 — 1 · con 2º: pi greco (π)",
            shortcut: "1",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_SCIENTIFIC[0],
            y: 100.0,
            width: KEYPAD_BUTTON_WIDTH,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 5: 2
        ButtonSpec {
            title: "2",
            tooltip: "cifra 2 — 2 · con 2º: costante e (e)",
            shortcut: "2",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_SCIENTIFIC[1],
            y: 100.0,
            width: KEYPAD_BUTTON_WIDTH,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 6: 3
        ButtonSpec {
            title: "3",
            tooltip: "cifra 3 — 3",
            shortcut: "3",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_SCIENTIFIC[2],
            y: 100.0,
            width: KEYPAD_BUTTON_WIDTH,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 7: + (Fase 9m2g: ultima colonna a destra, x = 420.0)
        ButtonSpec {
            title: "+",
            tooltip: "più — +",
            shortcut: "+",
            is_orange: true,
            font_size: 24.0,
            x: KEYPAD_COLS_SCIENTIFIC[4],
            y: 100.0,
            width: KEYPAD_BUTTON_WIDTH,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // Riga 2 (y = 184.0)
        // 8: 4
        ButtonSpec {
            title: "4",
            tooltip: "cifra 4 — 4",
            shortcut: "4",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_SCIENTIFIC[0],
            y: 184.0,
            width: KEYPAD_BUTTON_WIDTH,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 9: 5
        ButtonSpec {
            title: "5",
            tooltip: "cifra 5 — 5",
            shortcut: "5",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_SCIENTIFIC[1],
            y: 184.0,
            width: KEYPAD_BUTTON_WIDTH,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 10: 6
        ButtonSpec {
            title: "6",
            tooltip: "cifra 6 — 6",
            shortcut: "6",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_SCIENTIFIC[2],
            y: 184.0,
            width: KEYPAD_BUTTON_WIDTH,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 11: − (Fase 9m2g: ultima colonna a destra, x = 420.0)
        ButtonSpec {
            title: "−",
            tooltip: "meno — -",
            shortcut: "-",
            is_orange: true,
            font_size: 24.0,
            x: KEYPAD_COLS_SCIENTIFIC[4],
            y: 184.0,
            width: KEYPAD_BUTTON_WIDTH,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // Riga 3 (y = 268.0)
        // 12: 7
        ButtonSpec {
            title: "7",
            tooltip: "cifra 7 — 7",
            shortcut: "7",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_SCIENTIFIC[0],
            y: 268.0,
            width: KEYPAD_BUTTON_WIDTH,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 13: 8
        ButtonSpec {
            title: "8",
            tooltip: "cifra 8 — 8",
            shortcut: "8",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_SCIENTIFIC[1],
            y: 268.0,
            width: KEYPAD_BUTTON_WIDTH,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 14: 9
        ButtonSpec {
            title: "9",
            tooltip: "cifra 9 — 9",
            shortcut: "9",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_SCIENTIFIC[2],
            y: 268.0,
            width: KEYPAD_BUTTON_WIDTH,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 15: × (Fase 9m2g: ultima colonna a destra, x = 420.0)
        ButtonSpec {
            title: "×",
            tooltip: "moltiplicato — *",
            shortcut: "*",
            is_orange: true,
            font_size: 24.0,
            x: KEYPAD_COLS_SCIENTIFIC[4],
            y: 268.0,
            width: KEYPAD_BUTTON_WIDTH,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // Riga 4 (y = 352.0)
        // 16: ⌫ (Fase 9m2g: spostato a colonna 3, x = 319.0)
        ButtonSpec {
            title: "⌫",
            tooltip: "cancella l'ultima cifra — ⌫ · con 2º: azzera X (CLX)",
            shortcut: "Backspace / Delete",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_SCIENTIFIC[3],
            y: 352.0,
            width: KEYPAD_BUTTON_WIDTH,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 17: Clear (Fase 9m2g: spostato a colonna 2, x = 218.0)
        ButtonSpec {
            title: "Clear",
            tooltip: "azzera tutto — Esc",
            shortcut: "Esc",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_SCIENTIFIC[2],
            y: 352.0,
            width: KEYPAD_BUTTON_WIDTH,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 18: %
        ButtonSpec {
            title: "%",
            tooltip: "percentuale di un valore — %",
            shortcut: "%",
            is_orange: false,
            font_size: 24.0,
            x: KEYPAD_COLS_SCIENTIFIC[0],
            y: 352.0,
            width: KEYPAD_BUTTON_WIDTH,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 19: ÷ (Fase 9m2g: ultima colonna a destra, x = 420.0)
        ButtonSpec {
            title: "÷",
            tooltip: "diviso — /",
            shortcut: "/",
            is_orange: true,
            font_size: 24.0,
            x: KEYPAD_COLS_SCIENTIFIC[4],
            y: 352.0,
            width: KEYPAD_BUTTON_WIDTH,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // I 5 tasti della quinta colonna (indici 20..24 per parità perfetta):
        // 20: Exp alla riga y = 268 (Fase 9m2g: spostato a colonna 3, x = 319.0)
        ButtonSpec {
            title: "Exp",
            tooltip: "notazione scientifica — x",
            shortcut: "x",
            is_orange: false,
            font_size: 21.0,
            x: KEYPAD_COLS_SCIENTIFIC[3],
            y: 268.0,
            width: KEYPAD_BUTTON_WIDTH,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 21: Mod alla riga y = 16 (Col 3, x = 268.0)
        ButtonSpec {
            title: "Mod",
            tooltip: "resto con il segno del divisore — m",
            shortcut: "m",
            is_orange: false,
            font_size: 21.0,
            x: KEYPAD_BOTTOM_COLS[3],
            y: 16.0,
            width: KEYPAD_BOTTOM_BUTTON_WIDTH,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 22: nPr alla riga y = 100 (Fase 9m2g: spostato a colonna 3, x = 319.0)
        ButtonSpec {
            title: "nPr",
            tooltip: "disposizioni di Y su X — ⇧P",
            shortcut: "⇧P",
            is_orange: false,
            font_size: 21.0,
            x: KEYPAD_COLS_SCIENTIFIC[3],
            y: 100.0,
            width: KEYPAD_BUTTON_WIDTH,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 23: nCr alla riga y = 184 (Fase 9m2g: spostato a colonna 3, x = 319.0)
        ButtonSpec {
            title: "nCr",
            tooltip: "combinazioni di Y su X — ⇧C",
            shortcut: "⇧C",
            is_orange: false,
            font_size: 21.0,
            x: KEYPAD_COLS_SCIENTIFIC[3],
            y: 184.0,
            width: KEYPAD_BUTTON_WIDTH,
            height: KEYPAD_BUTTON_HEIGHT,
        },
        // 24: Δ% alla riga y = 352 (Fase 9m2g: spostato a colonna 1, x = 117.0)
        ButtonSpec {
            title: "Δ%",
            tooltip: "variazione percentuale — ⌥%",
            shortcut: "⌥%",
            is_orange: false,
            font_size: 21.0,
            x: KEYPAD_COLS_SCIENTIFIC[1],
            y: 352.0,
            width: KEYPAD_BUTTON_WIDTH,
            height: KEYPAD_BUTTON_HEIGHT,
        },
    ]
}

/// Specifiche delle 5 capsule di gestione stack e registri (y = 440 in base, y = 524 in scientifica/programmatore).
#[must_use]
pub fn capsule_button_specs(scientific: bool) -> [ButtonSpec; 5] {
    capsule_button_specs_for_mode(if scientific {
        ViewMode::Scientific
    } else {
        ViewMode::Standard
    })
}

/// Specifiche delle capsule in base alla modalita': il programmatore non condivide piu'
/// la riga della scientifica (la scientifica e' salita a 532 con la fascia da 42 punti,
/// il programmatore e' rimasto a 524).
#[must_use]
pub fn capsule_button_specs_for_mode(mode: ViewMode) -> [ButtonSpec; 5] {
    const CAPSULE_DEFS: [(&str, &str, &str); 5] = [
        ("x⇄y", "scambia X e Y — y", "y"),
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

    let start_x = if mode == ViewMode::Standard {
        CAPSULE_START_X_STANDARD
    } else {
        CAPSULE_START_X_SCIENTIFIC
    };
    let y = mode.capsule_y();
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
        let x = start_x + idx as f64 * (CAPSULE_WIDTH + CAPSULE_SPACING);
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

/// Definizioni dei quattro tasti di memoria (MS, MR, M+, M−).
pub const MEMORY_DEFS: [(&str, &str); 4] = [
    ("MS", "memorizza X nel registro 0 (M) — MS"),
    ("MR", "richiama il registro 0 (M) in X — MR"),
    ("M+", "somma X al registro 0 (M) — M+"),
    ("M\u{2212}", "sottrae X dal registro 0 (M) — M\u{2212}"),
];

/// Restituisce le specifiche dei quattro tasti di memoria (MS, MR, M+, M−) per la modalità specificata.
///
/// Fase 9m2g: la riga di memoria sparisce come riga a parte; i quattro tasti stanno sulla riga
/// delle capsule (y = mode.capsule_y()), a destra di RCL (x = 374..512), in tutte le viste.
#[must_use]
pub fn memory_button_specs_for_mode(mode: ViewMode) -> [ButtonSpec; 4] {
    let y = mode.capsule_y();
    let cols = MEMORY_BUTTON_COLS;
    let mut specs = [ButtonSpec {
        title: "",
        tooltip: "",
        shortcut: "",
        is_orange: false,
        font_size: CAPSULE_FONT_SIZE,
        x: 0.0,
        y,
        width: MEMORY_BUTTON_WIDTH,
        height: MEMORY_BUTTON_HEIGHT,
    }; 4];

    for (idx, &(title, tooltip)) in MEMORY_DEFS.iter().enumerate() {
        specs[idx] = ButtonSpec {
            title,
            tooltip,
            shortcut: "",
            is_orange: false,
            font_size: CAPSULE_FONT_SIZE,
            x: cols[idx],
            y,
            width: MEMORY_BUTTON_WIDTH,
            height: MEMORY_BUTTON_HEIGHT,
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
    let y = mode.capsule_y();

    ButtonSpec {
        title,
        tooltip,
        shortcut: "⌘K",
        is_orange: false,
        font_size: TOGGLE_BUTTON_FONT_SIZE,
        x,
        y,
        width: TOGGLE_WIDTH,
        height: TOGGLE_HEIGHT,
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
        x: HEX_BUTTON_X,
        y: 0.0,
        width: HEX_BUTTON_WIDTH,
        height: HEX_BUTTON_HEIGHT,
    }; 6];

    for (idx, def) in HEX_DEFS.iter().enumerate() {
        specs[idx] = ButtonSpec {
            title: def.0,
            tooltip: def.1,
            shortcut: def.2,
            is_orange: false,
            font_size: 24.0,
            x: HEX_BUTTON_X,
            y: def.3,
            width: HEX_BUTTON_WIDTH,
            height: HEX_BUTTON_HEIGHT,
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
        x: BIT_OP_BUTTON_X,
        y: 0.0,
        width: BIT_OP_BUTTON_WIDTH,
        height: BIT_OP_BUTTON_HEIGHT,
    }; 9];

    for (idx, def) in BIT_OP_DEFS.iter().enumerate() {
        specs[idx] = ButtonSpec {
            title: def.0,
            tooltip: def.1,
            shortcut: def.2,
            is_orange: false,
            font_size: 14.0,
            x: BIT_OP_BUTTON_X,
            y: def.3,
            width: BIT_OP_BUTTON_WIDTH,
            height: BIT_OP_BUTTON_HEIGHT,
        };
    }

    specs
}

/// Specifiche dei 4 tasti di selezione della base numerica (HEX, DEC, OCT, BIN, y = 612.0).
///
/// Fase 9m2g: la riga a y = 612 torna ai soli tasti base, che si riallargano a 118 pt (passo 8 pt):
/// HEX (16), DEC (142), OCT (268), BIN (394) con larghezza 118 (4*118 + 3*8 = 496, 16..512).
#[must_use]
pub fn base_button_specs() -> [ButtonSpec; 4] {
    const BASE_DEFS: [(&str, &str, &str, f64, f64); 4] = [
        (
            "HEX",
            "base esadecimale — hex",
            "hex",
            16.0,
            BASE_BUTTON_WIDTH,
        ),
        (
            "DEC",
            "base decimale — dec",
            "dec",
            142.0,
            BASE_BUTTON_WIDTH,
        ),
        ("OCT", "base ottale — oct", "oct", 268.0, BASE_BUTTON_WIDTH),
        ("BIN", "base binaria — bin", "bin", 394.0, BASE_BUTTON_WIDTH),
    ];

    let mut specs = [ButtonSpec {
        title: "",
        tooltip: "",
        shortcut: "",
        is_orange: false,
        font_size: 13.0,
        x: 0.0,
        y: BASE_BUTTON_Y,
        width: BASE_BUTTON_WIDTH,
        height: BASE_BUTTON_HEIGHT,
    }; 4];

    for (idx, def) in BASE_DEFS.iter().enumerate() {
        specs[idx] = ButtonSpec {
            title: def.0,
            tooltip: def.1,
            shortcut: def.2,
            is_orange: false,
            font_size: 13.0,
            x: def.3,
            y: BASE_BUTTON_Y,
            width: def.4,
            height: BASE_BUTTON_HEIGHT,
        };
    }

    specs
}

/// Specifiche dei 64 elementi della parola a 64 bit (y = 564.0, altezza 22.0).
#[must_use]
pub fn bit_row_specs() -> [ButtonSpec; 64] {
    let mut specs = [ButtonSpec {
        title: "0",
        tooltip: "",
        shortcut: "",
        is_orange: false,
        font_size: 9.0,
        x: 0.0,
        y: BIT_ROW_Y,
        width: BIT_BUTTON_WIDTH,
        height: BIT_BUTTON_HEIGHT,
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
            y: BIT_ROW_Y,
            width: BIT_BUTTON_WIDTH,
            height: BIT_BUTTON_HEIGHT,
        };
    }

    specs
}

/// Restituisce i pulsanti visibili per ciascuna vista specifica.
#[must_use]
pub fn buttons_for_view(mode: ViewMode) -> Vec<ButtonSpec> {
    match mode {
        ViewMode::Standard => {
            let mut v = Vec::with_capacity(37);
            v.extend(keypad_button_specs_for_mode(mode));
            v.extend(capsule_button_specs(false));
            v.extend(memory_button_specs_for_mode(mode));
            v.push(second_button_spec_for_mode(mode));
            v.push(toggle_button_spec(mode));
            v.push(angle_button_spec_for_mode(mode, AngleMode::Deg));
            v
        }
        ViewMode::Scientific => {
            let mut v = Vec::with_capacity(49);
            v.extend(keypad_button_specs_for_mode(mode));
            v.extend(capsule_button_specs(true));
            v.extend(scientific_button_specs());
            v.extend(memory_button_specs_for_mode(mode));
            v.push(second_button_spec_for_mode(mode));
            v.push(toggle_button_spec(mode));
            v.push(angle_button_spec_for_mode(mode, AngleMode::Deg));
            v
        }
        ViewMode::Programmer => {
            let mut v = Vec::with_capacity(115);
            v.extend(keypad_button_specs_for_mode(mode));
            v.extend(hex_button_specs());
            v.extend(bit_op_button_specs());
            v.extend(capsule_button_specs_for_mode(mode));
            v.extend(memory_button_specs_for_mode(mode));
            v.extend(base_button_specs());
            v.extend(bit_row_specs());
            v.push(second_button_spec_for_mode(mode));
            v.push(toggle_button_spec(mode));
            v.push(angle_button_spec_for_mode(mode, AngleMode::Deg));
            v
        }
    }
}

/// Restituisce le specifiche di tutti i 131 pulsanti creati nell'applicazione.
#[must_use]
pub fn all_button_specs() -> Vec<ButtonSpec> {
    let mut specs = Vec::with_capacity(131);
    specs.extend(keypad_button_specs(false));
    specs.extend(capsule_button_specs(false));
    specs.extend(scientific_button_specs());
    specs.push(toggle_button_spec(ViewMode::Standard));
    specs.push(second_button_spec(false));
    specs.extend(hex_button_specs());
    specs.extend(bit_op_button_specs());
    specs.extend(base_button_specs());
    specs.extend(bit_row_specs());
    specs.extend(memory_button_specs_for_mode(ViewMode::Standard));
    specs
}
