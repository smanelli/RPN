//! Geometria della tavola obiettivo (costanti e coordinate di riferimento).
//!
//! Questi valori rappresentano la geometria canonica della calcolatrice RPN:
//! già utilizzata nativamente dalla UI macOS, fungerà da obiettivo per l'allineamento
//! della UI GTK in Fase 8v e per la futura interfaccia Windows.

// Dimensioni delle finestre per le tre viste
pub const WINDOW_WIDTH_STANDARD: f64 = 528.0;
pub const WINDOW_WIDTH_SCIENTIFIC: f64 = 528.0;
pub const WINDOW_WIDTH_PROGRAMMER: f64 = 528.0;
pub const WINDOW_HEIGHT_STANDARD: f64 = 660.0;
pub const WINDOW_HEIGHT_SCIENTIFIC: f64 = 744.0;
pub const WINDOW_HEIGHT_PROGRAMMER: f64 = 840.0;
pub const WINDOW_HEIGHT: f64 = 660.0;

// Colonne del tastierino
pub const KEYPAD_COLS_STANDARD: [f64; 6] = [16.0, 100.0, 184.0, 268.0, 352.0, 436.0];
pub const KEYPAD_COLS_SCIENTIFIC: [f64; 6] = [16.0, 100.0, 184.0, 268.0, 352.0, 436.0];

// Tasti tastierino standard
pub const KEYPAD_BUTTON_WIDTH: f64 = 76.0;
pub const KEYPAD_BUTTON_HEIGHT: f64 = 76.0;
pub const KEYPAD_ROW_BASE_Y: f64 = 16.0;
pub const KEYPAD_ROW_STEP: f64 = 84.0;
pub const KEYPAD_ROWS_Y: [f64; 5] = [16.0, 100.0, 184.0, 268.0, 352.0];
pub const DIGIT_1_BUTTON_INDEX: usize = 4;
pub const DIGIT_2_BUTTON_INDEX: usize = 5;
pub const BACKSPACE_BUTTON_INDEX: usize = 16;
pub const EE_BUTTON_INDEX: usize = 20;
pub const MOD_BUTTON_INDEX: usize = 21;
pub const NPR_BUTTON_INDEX: usize = 22;
pub const NCR_BUTTON_INDEX: usize = 23;
pub const DPCT_BUTTON_INDEX: usize = 24;

// Tasti scientifici fascia superiore (Fase 9n: 2 righe x 6 colonne, stile RealCalc)
pub const SCI_BUTTON_WIDTH: f64 = 76.0;
pub const SCI_BUTTON_HEIGHT: f64 = 36.0;
pub const SCI_ROW_1_Y: f64 = 436.0;
pub const SCI_ROW_2_Y: f64 = 476.0;
pub const SCI_ENTER_BUTTON_WIDTH: f64 = 160.0;

// Riga delle capsule
pub const CAPSULE_WIDTH: f64 = 40.0;
pub const CAPSULE_HEIGHT: f64 = 28.0;
pub const CAPSULE_FONT_SIZE: f64 = 12.0;
pub const CAPSULE_SPACING: f64 = 8.0;
pub const CAPSULE_Y_STANDARD: f64 = 440.0;
pub const CAPSULE_Y_SCIENTIFIC: f64 = 524.0;
pub const CAPSULE_Y_PROGRAMMER: f64 = 524.0;
pub const CAPSULE_START_X_STANDARD: f64 = 184.0;
pub const CAPSULE_START_X_SCIENTIFIC: f64 = 184.0;
pub const CAPSULE_START_X_PROGRAMMER: f64 = 184.0;

// Commutatore della vista (Std / Sci / Prog)
pub const TOGGLE_BUTTON_X: f64 = 64.0;
pub const TOGGLE_BUTTON_HEIGHT: f64 = 28.0;
pub const TOGGLE_BUTTON_FONT_SIZE: f64 = 11.0;
pub const TOGGLE_BUTTON_MARGIN: f64 = 15.0;
pub const TOGGLE_WIDTH: f64 = 40.0;
pub const TOGGLE_HEIGHT: f64 = 28.0;
pub const TOGGLE_SIZE: (f64, f64) = (TOGGLE_WIDTH, TOGGLE_HEIGHT);

// Tasto seconda funzione (2º)
// Sempre primo tasto a sinistra (x = 16.0), sulla stessa riga di LSTx e delle capsule
pub const SECOND_BUTTON_X: f64 = 16.0;
pub const SECOND_BUTTON_Y: f64 = 524.0;
pub const SECOND_BUTTON_WIDTH: f64 = 40.0;
pub const SECOND_BUTTON_HEIGHT: f64 = 28.0;

// Valori retrocompatibili per la vista standard
pub const BASE_SECOND_BUTTON_X: f64 = 16.0;
pub const BASE_SECOND_BUTTON_Y: f64 = 440.0;
pub const BASE_SECOND_BUTTON_WIDTH: f64 = 40.0;
pub const BASE_SECOND_BUTTON_HEIGHT: f64 = 28.0;

// Display e separatori
pub const DISPLAY_WIDTH_STANDARD: f64 = 496.0;
pub const DISPLAY_WIDTH_SCIENTIFIC: f64 = 496.0;
pub const DISPLAY_BASE_Y_STANDARD: f64 = 480.0;
pub const DISPLAY_BASE_Y_SCIENTIFIC: f64 = 564.0;
pub const DISPLAY_BASE_Y_PROGRAMMER: f64 = 660.0;

// Commutatore unità angolare (deg / rad / grad) sulla riga delle capsule
pub const ANGLE_BUTTON_X: f64 = 112.0;
pub const ANGLE_BUTTON_Y: f64 = 524.0;
pub const ANGLE_BUTTON_WIDTH: f64 = 64.0;
pub const ANGLE_BUTTON_HEIGHT: f64 = 28.0;

// Vista programmatore: tasti esadecimali A-F in colonna 1 (x = 100.0)
pub const HEX_BUTTON_WIDTH: f64 = 76.0;
pub const HEX_BUTTON_HEIGHT: f64 = 76.0;
pub const HEX_BUTTON_X: f64 = 100.0;
pub const HEX_ROWS_Y: [f64; 6] = [436.0, 352.0, 268.0, 184.0, 100.0, 16.0];

// Vista programmatore: operazioni sui bit in colonna 0 (x = 16.0)
pub const BIT_OP_BUTTON_WIDTH: f64 = 76.0;
pub const BIT_OP_BUTTON_HEIGHT: f64 = 42.0;
pub const BIT_OP_BUTTON_X: f64 = 16.0;
pub const BIT_OP_ROWS_Y: [f64; 9] = [466.0, 416.0, 366.0, 316.0, 266.0, 216.0, 166.0, 116.0, 66.0];

// Vista programmatore: tasti selezione base (HEX, DEC, OCT, BIN, y = 620.0)
pub const BASE_BUTTON_WIDTH: f64 = 118.0;
pub const BASE_BUTTON_HEIGHT: f64 = 28.0;
pub const BASE_BUTTON_Y: f64 = 620.0;
pub const BASE_BUTTON_STEP: f64 = 126.0;

// Vista programmatore: riga dei 64 bit (y = 564.0)
pub const BIT_ROW_Y: f64 = 564.0;
pub const BIT_BUTTON_WIDTH: f64 = 6.0;
pub const BIT_BUTTON_HEIGHT: f64 = 44.0;
