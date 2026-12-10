//! Azioni associate ai tasti e mappature verso le operazioni del motore `rpn-core`.

use rpn_core::{Base, Op};

/// Azione associata a un tasto o a una combinazione di tasti nell'interfaccia.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Operazione del motore matematico `rpn-core`.
    Op(Op),
    /// Inserimento di una cifra (0..=9 per decimale, 10..=15 per esadecimale A..=F).
    Digit(u8),
    /// Separatore decimale (virgola o punto).
    DecimalSeparator,
    /// Impilamento o conferma del numero corrente.
    Enter,
    /// Cancellazione dell'ultimo carattere del buffer di inserimento.
    Backspace,
    /// Azzeramento del buffer di inserimento.
    Clear,
    /// Cancellazione del registro X (CLX).
    ClearX,
    /// Memorizzazione di X in un registro (STO).
    Store,
    /// Richiamo di un registro in X (RCL).
    Recall,
    /// Memorizzazione immediata di X nel registro 0 (MS).
    MemoryStore,
    /// Richiamo immediato del registro 0 in X (MR).
    MemoryRecall,
    /// Somma immediata di X al registro 0 (M+).
    MemoryAdd,
    /// Sottrazione immediata di X dal registro 0 (M−).
    MemorySub,
    /// Commutazione della seconda funzione (2º).
    ToggleSecond,
    /// Commutazione ciclica della vista (Std → Sci → Prog).
    ToggleView,
    /// Commutazione ciclica dell'unità angolare (Deg → Rad → Grad).
    ToggleAngle,
    /// Capovolgimento di un bit nella parola a 64 bit (0..=63).
    ToggleBit(u8),
    /// Selezione della base di visualizzazione nella vista programmatore.
    SetBase(Base),
}

impl Action {
    /// Se l'azione corrisponde a un'operazione del motore `rpn-core`, la restituisce.
    #[must_use]
    pub const fn op(&self) -> Option<Op> {
        match self {
            Self::Op(op) => Some(*op),
            _ => None,
        }
    }

    /// Stringa identificativa o token standard per l'azione.
    #[must_use]
    pub const fn as_action_str(&self) -> &'static str {
        match self {
            Self::Op(op) => match op {
                Op::Add => "+",
                Op::Sub => "−",
                Op::Mul => "×",
                Op::Div => "÷",
                Op::Percent => "%",
                Op::Neg => "+/−",
                Op::Swap => "x⇄y",
                Op::Dup => "dup",
                Op::Drop => "drop",
                Op::RollDown => "R↓",
                Op::RollUp => "R↑",
                Op::LastX => "LSTx",
                Op::ClearX => "CLX",
                Op::Mod => "Mod",
                Op::Perm => "nPr",
                Op::Comb => "nCr",
                Op::PercentChange => "Δ%",
                Op::Square => "x²",
                Op::Cube => "x³",
                Op::Pow => "xʸ",
                Op::Exp10 => "10ˣ",
                Op::Exp => "eˣ",
                Op::Sqrt => "√x",
                Op::Cbrt => "∛x",
                Op::Ln => "ln",
                Op::Log10 => "log",
                Op::Sin => "sin",
                Op::Cos => "cos",
                Op::Tan => "tan",
                Op::Sinh => "sinh",
                Op::Cosh => "cosh",
                Op::Tanh => "tanh",
                Op::Inv => "1/x",
                Op::NthRoot => "ʸ√x",
                Op::Pi => "π",
                Op::E => "e",
                Op::Factorial => "x!",
                Op::Asin => "sin⁻¹",
                Op::Acos => "cos⁻¹",
                Op::Atan => "tan⁻¹",
                Op::Asinh => "sinh⁻¹",
                Op::Acosh => "cosh⁻¹",
                Op::Atanh => "tanh⁻¹",
                Op::BitNot => "NOT",
                Op::BitAnd => "AND",
                Op::BitOr => "OR",
                Op::BitXor => "XOR",
                Op::Shl => "<<",
                Op::Shr => ">>",
                Op::RotateLeft => "ROL",
                Op::RotateRight => "ROR",
                Op::ByteFlip => "BSWAP",
                Op::ToHms => "→HMS",
                Op::ToH => "→H",
                Op::Ee => "Exp",
                Op::Enter => "Enter",
                Op::Clear => "Clear",
                Op::Conv(_) => "conv",
                Op::Const(_) => "const",
            },
            Self::Digit(d) => match d {
                0 => "0",
                1 => "1",
                2 => "2",
                3 => "3",
                4 => "4",
                5 => "5",
                6 => "6",
                7 => "7",
                8 => "8",
                9 => "9",
                10 => "A",
                11 => "B",
                12 => "C_hex",
                13 => "D",
                14 => "E",
                15 => "F",
                _ => "?",
            },
            Self::DecimalSeparator => ",",
            Self::Enter => "Enter",
            Self::Backspace => "⌫",
            Self::Clear => "Clear",
            Self::ClearX => "CLX",
            Self::Store => "STO",
            Self::Recall => "RCL",
            Self::MemoryStore => "MS",
            Self::MemoryRecall => "MR",
            Self::MemoryAdd => "M+",
            Self::MemorySub => "M\u{2212}",
            Self::ToggleSecond => "2º",
            Self::ToggleView => "toggle_view",
            Self::ToggleAngle => "deg_rad_toggle",
            Self::ToggleBit(_) => "toggle_bit",
            Self::SetBase(b) => match b {
                Base::Hex => "HEX",
                Base::Dec => "DEC",
                Base::Oct => "OCT",
                Base::Bin => "BIN",
            },
        }
    }
}

impl From<Op> for Action {
    fn from(op: Op) -> Self {
        Self::Op(op)
    }
}

/// Mappa una stringa di azione nell'operazione corrispondente del motore RPN.
///
/// Riconosce tutte le varianti testuali storiche e standard usate dalle interfacce
/// macOS e GTK per garantire piena retrocompatibilità e invarianza di comportamento.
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
        "clear" | "Clear" => Some(Op::Clear),
        "MOD" | "mod" | "Mod" => Some(Op::Mod),
        "enter" | "Enter" => Some(Op::Enter),
        "nPr" | "npr" => Some(Op::Perm),
        "nCr" | "ncr" => Some(Op::Comb),
        "Δ%" | "d%" | "dpct" => Some(Op::PercentChange),
        // Scientifici Livello 1
        "x²" | "sq" => Some(Op::Square),
        "x³" | "cube" => Some(Op::Cube),
        "xʸ" | "pow" => Some(Op::Pow),
        "10ˣ" | "exp10" => Some(Op::Exp10),
        "eˣ" | "exp" | "e^x" => Some(Op::Exp),
        "EE" | "ee" | "Exp" => Some(Op::Ee),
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

/// Mappa l'input da tastiera fisica standard nell'azione corrispondente.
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
        "\r" | "\n" | "\u{3}" => Some("Enter"),
        "+" => Some("+"),
        "-" => Some("−"),
        "*" => Some("×"),
        "/" => Some("÷"),
        "%" => Some("%"),
        "&" => Some("AND"),
        "|" => Some("OR"),
        "^" => Some("XOR"),
        "~" => Some("NOT"),
        "\u{1b}" => Some("Clear"),
        "\u{8}" | "\u{7f}" => Some("⌫"),
        "n" => Some("+/−"),
        "y" => Some("x↔y"),
        // Fase Exp-scorciatoia: il tasto della notazione scientifica si chiama "Exp" e
        // prende la "x" che era di x<->y; lo swap passa a "y", libera in questa mappa.
        // Il chord option+x resta e^x (option_key_to_action), che e' un altro strato.
        "x" => Some("Exp"),
        "l" | "L" => Some("LSTx"),
        "D" => Some("drop"),
        "r" => Some("R↓"),
        "R" => Some("R↑"),
        "m" | "M" => Some("Mod"),
        "C" => Some("nCr"),
        "P" => Some("nPr"),
        _ => None,
    }
}

/// Mappa le scorciatoie con il modificatore `⌥` (Option + lettera o cifra) su layout macOS.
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
        // Comandi registri di memoria (STO e RCL)
        "m" | "M" => Some("STO"),
        "r" | "R" => Some("RCL"),
        // Tasto seconda funzione (2º)
        "2" => Some("2º"),
        // Commutatore unità angolare (Deg / Rad / Grad)
        "a" | "A" => Some("deg_rad_toggle"),
        // Variazione percentuale (tasto Δ%, quinta colonna)
        "%" => Some("Δ%"),
        _ => None,
    }
}
