//! Geometria della tavola obiettivo (costanti e coordinate di riferimento).
//!
//! Questi valori rappresentano la geometria canonica della calcolatrice RPN:
//! già utilizzata nativamente dalla UI macOS, fungerà da obiettivo per l'allineamento
//! della UI GTK in Fase 8v e per la futura interfaccia Windows.

// Dimensioni delle finestre per le tre viste
pub const WINDOW_WIDTH_STANDARD: f64 = 528.0;
pub const WINDOW_WIDTH_SCIENTIFIC: f64 = 528.0;
pub const WINDOW_WIDTH_PROGRAMMER: f64 = 528.0;
pub const WINDOW_HEIGHT_STANDARD: f64 = 696.0;
pub const WINDOW_HEIGHT_SCIENTIFIC: f64 = 816.0;
pub const WINDOW_HEIGHT_PROGRAMMER: f64 = 840.0;
pub const WINDOW_HEIGHT: f64 = 696.0;

// Colonne del tastierino.
//
// Fase 9t (richieste di Stefano: «sopra il tasto enter ci sono 3 tasti mancanti»,
// «riempi il buco sopra il 7»): le cinque colonne coprono tutta la larghezza utile,
// da 16 a 512. Celle larghe 92 con 9 di spazio: 5*92 + 4*9 = 496 = DISPLAY_WIDTH.
// Prima erano sei colonne da 76 e le righe sopra l'enter si fermavano a 428, lasciando
// una fascia vuota che si leggeva come tre tasti mancanti.
//
// Il conto che regge la disposizione: 25 tasti, uno dei quali (enter) occupa DUE celle,
// fanno 26 celle. Quattro righe da cinque fanno 20 celle; la riga in basso ne ha sei
// (quattro tasti da 76 piu' l'enter da due celle larghe 76) e chiude il conto a 26.
pub const KEYPAD_COLS_STANDARD: [f64; 5] = [16.0, 117.0, 218.0, 319.0, 420.0];
pub const KEYPAD_COLS_SCIENTIFIC: [f64; 5] = [16.0, 117.0, 218.0, 319.0, 420.0];

// Tasti tastierino standard
pub const KEYPAD_BUTTON_WIDTH: f64 = 92.0;
pub const KEYPAD_BUTTON_HEIGHT: f64 = 76.0;
pub const KEYPAD_ROW_BASE_Y: f64 = 16.0;
pub const KEYPAD_ROW_STEP: f64 = 84.0;
pub const KEYPAD_ROWS_Y: [f64; 5] = [16.0, 100.0, 184.0, 268.0, 352.0];

// Riga in basso: quattro tasti da 76 e l'enter largo due celle.
// Tiene le coordinate storiche perche' e' l'unica riga a sei celle: allinearla alle
// cinque colonne da 92 la farebbe sbordare oltre il bordo destro della finestra.
pub const KEYPAD_BOTTOM_COLS: [f64; 4] = [16.0, 100.0, 184.0, 268.0];
pub const KEYPAD_BOTTOM_BUTTON_WIDTH: f64 = 76.0;
pub const KEYPAD_BOTTOM_ENTER_X: f64 = 352.0;

pub const DIGIT_1_BUTTON_INDEX: usize = 4;
pub const DIGIT_2_BUTTON_INDEX: usize = 5;
pub const BACKSPACE_BUTTON_INDEX: usize = 16;
pub const EE_BUTTON_INDEX: usize = 20;
pub const MOD_BUTTON_INDEX: usize = 21;
pub const NPR_BUTTON_INDEX: usize = 22;
pub const NCR_BUTTON_INDEX: usize = 23;
pub const DPCT_BUTTON_INDEX: usize = 24;

// Vista programmatore: griglia esadecimale a sei colonne storiche (invariata).
pub const KEYPAD_COLS_PROGRAMMER: [f64; 6] = [16.0, 100.0, 184.0, 268.0, 352.0, 436.0];
pub const KEYPAD_BUTTON_WIDTH_PROGRAMMER: f64 = 76.0;

// Tasti scientifici fascia superiore (Fase 9n: 2 righe x 6 colonne, stile RealCalc).
//
// Fase 9t: la finestra scientifica cresce di 12 punti (744 -> 756) e con lei la riga
// delle capsule e la base del display: la regola di progetto vuole le capsule sempre
// 12 punti sopra il gruppo piu' alto, e con la fascia piu' alta non ci stavano.
//
// Fase 9t: altezza da 36 a 42 punti. A 36 la funzione principale non entrava e sul
// tasto restava visibile solo la seconda funzione. Lo spazio fra la riga superiore del
// tastierino (che finisce a 428) e la riga delle capsule (che comincia a 524) e' 96
// punti: due righe da 42 piu' tre spazi da 4 fanno esattamente 96, quindi la fascia
// sta esattamente in mezzo senza toccare ne' i tasti ne' le capsule.
// Le due righe stanno a 432 e 478.
// Colonne della fascia scientifica: sei da 76 con 8 di spazio, 6*76 + 5*8 = 496,
// la stessa larghezza delle cinque colonne del tastierino (5*92 + 4*9). Le due griglie
// non si allineano internamente, ma i bordi coincidono: e' quello che conta a occhio.
pub const SCI_COLS: [f64; 6] = [16.0, 100.0, 184.0, 268.0, 352.0, 436.0];
pub const SCI_BUTTON_WIDTH: f64 = 76.0;
pub const SCI_BUTTON_HEIGHT: f64 = 56.0;
pub const SCI_ROW_1_Y: f64 = 432.0;
pub const SCI_ROW_2_Y: f64 = 492.0;
pub const SCI_ENTER_BUTTON_WIDTH: f64 = 160.0;

// Riga delle capsule
pub const CAPSULE_WIDTH: f64 = 40.0;
pub const CAPSULE_HEIGHT: f64 = 28.0;
pub const CAPSULE_FONT_SIZE: f64 = 12.0;
pub const CAPSULE_SPACING: f64 = 8.0;
pub const CAPSULE_Y_STANDARD: f64 = 440.0;
pub const CAPSULE_Y_SCIENTIFIC: f64 = 560.0;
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
// Il tasto 2º sta sulla riga delle capsule, che nella scientifica e' salita a 532.
pub const SECOND_BUTTON_Y: f64 = 560.0;
pub const SECOND_BUTTON_WIDTH: f64 = 40.0;
pub const SECOND_BUTTON_HEIGHT: f64 = 28.0;

// Valori retrocompatibili per la vista standard
pub const BASE_SECOND_BUTTON_X: f64 = 16.0;
pub const BASE_SECOND_BUTTON_Y: f64 = 440.0;
pub const BASE_SECOND_BUTTON_WIDTH: f64 = 40.0;
pub const BASE_SECOND_BUTTON_HEIGHT: f64 = 28.0;

/// Riga dei quattro tasti di memoria (MS, MR, M+, M−)
pub const MEMORY_BUTTON_WIDTH: f64 = 40.0;
pub const MEMORY_BUTTON_HEIGHT: f64 = 28.0;
pub const MEMORY_BUTTON_Y_STANDARD: f64 = 476.0;
pub const MEMORY_BUTTON_Y_SCIENTIFIC: f64 = 596.0;
pub const MEMORY_BUTTON_Y_PROGRAMMER: f64 = 612.0;
/// In Standard e Scientifica la riga di memoria ha una fascia propria e sta a sinistra, sotto il
/// display. Nel Programmatore condivide la fascia con i tasti base, che restano a sinistra: i quattro
/// di memoria stanno **raggruppati a destra** (richiesta di Stefano, 10/12/2026), dopo il gruppo
/// delle basi che finisce a 320.
pub const MEMORY_BUTTON_COLS: [f64; 4] = [184.0, 232.0, 280.0, 328.0];
/// Posizioni della riga di memoria nel Programmatore: raggruppata a destra, dopo i tasti base.
pub const MEMORY_BUTTON_COLS_PROGRAMMER: [f64; 4] = [328.0, 376.0, 424.0, 472.0];

// Display e separatori
pub const DISPLAY_WIDTH_STANDARD: f64 = 496.0;
pub const DISPLAY_WIDTH_SCIENTIFIC: f64 = 496.0;
pub const DISPLAY_BASE_Y_STANDARD: f64 = 516.0;
pub const DISPLAY_BASE_Y_SCIENTIFIC: f64 = 636.0;
pub const DISPLAY_BASE_Y_PROGRAMMER: f64 = 660.0;

// Commutatore unità angolare (deg / rad / grad) sulla riga delle capsule
//
// Fase 9t: la larghezza resta 64 (allargarla a 72 sposterebbe le capsule e
// romperebbe l'allineamento della riga superiore fra le tre viste), ma il carattere
// scende da 11 a 9: "DEG rad grad" a 11 punti sforava la larghezza e veniva tagliato.
pub const ANGLE_BUTTON_X: f64 = 112.0;
pub const ANGLE_BUTTON_Y: f64 = 524.0;
pub const ANGLE_BUTTON_WIDTH: f64 = 64.0;
pub const ANGLE_BUTTON_HEIGHT: f64 = 28.0;
// Misura normale: il tasto mostra solo la modalita' corrente ("DEG", "RAD", "GRAD"),
// quindi non serve rimpicciolire il carattere per far entrare tre parole.
pub const ANGLE_BUTTON_FONT_SIZE: f64 = 12.0;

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

// Vista programmatore: tasti selezione base (HEX, DEC, OCT, BIN, y = 612.0, condividono la riga con la memoria)
pub const BASE_BUTTON_WIDTH: f64 = 70.0;
pub const BASE_BUTTON_HEIGHT: f64 = 28.0;
pub const BASE_BUTTON_Y: f64 = 612.0;
pub const BASE_BUTTON_STEP: f64 = 84.0;

// Vista programmatore: riga dei 64 bit (y = 564.0)
pub const BIT_ROW_Y: f64 = 564.0;
// Più sottili su richiesta di Stefano (8/12/2026): 5 punti invece di 6. Il passo resta 7,
// quindi la disposizione a byte non cambia e la finestra del programmatore non si allarga.
pub const BIT_BUTTON_WIDTH: f64 = 5.0;
/// Altezza delle barre dei bit. Dimezzata da 44 a 22 su richiesta di Stefano (10/12/2026):
/// «la riga dei bit è troppo alta, falla la metà». Le barre restano appoggiate a y = 564, quindi
/// la loro cima scende da 608 a 586 e i 22 punti liberi restano fra la riga dei bit e la riga dei
/// tasti base + memoria (612..640).
pub const BIT_BUTTON_HEIGHT: f64 = 22.0;
