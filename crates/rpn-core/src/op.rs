//! Operazioni supportate dal motore RPN.
//!
//! Vedi DESIGN.md, §4 e decisione D4.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Dup,
    Swap,
    Drop,
    Neg,
    Percent,
    RollDown,
    RollUp,
    Clear,
    Sqrt,
    Ln,
    Log10,
    Exp,
    Inv,
    Sin,
    Cos,
    Tan,
    Pi,
    E,
    // Nuove unarie (Fase 8b)
    Square,
    Cube,
    Cbrt,
    Exp10,
    Sinh,
    Cosh,
    Tanh,
    Asin,
    Acos,
    Atan,
    Asinh,
    Acosh,
    Atanh,
    Factorial,
    // Nuove binarie (Fase 8b)
    Pow,
    NthRoot,
    Ee,
    // Operazioni sui bit a 64 bit (Fase 8d)
    BitNot,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
    RotateLeft,
    RotateRight,
    ByteFlip,
    // Nuove operazioni stack HP (Fase 8j1)
    Enter,
    LastX,
    ClearX,
    // Nuove operazioni calcolo combinatorio, modulo e variazione percentuale (Fase 8q)
    Comb,
    Perm,
    Mod,
    PercentChange,
    // Conversioni gradi/ore ↔ minuti/secondi (Fase 8t)
    ToHms,
    ToH,
    // Conversioni di unità e costanti fisiche dal catalogo (Fase 9d)
    Conv(u16),
    Const(u16),
}

impl Op {
    /// Quanti operandi consuma dallo stack.
    #[must_use]
    pub fn arity(self) -> usize {
        match self {
            Op::Add
            | Op::Sub
            | Op::Mul
            | Op::Div
            | Op::Swap
            | Op::RollDown
            | Op::RollUp
            | Op::Pow
            | Op::NthRoot
            | Op::Ee
            | Op::BitAnd
            | Op::BitOr
            | Op::BitXor
            | Op::Shl
            | Op::Shr
            | Op::RotateLeft
            | Op::RotateRight
            | Op::Comb
            | Op::Perm
            | Op::Mod
            | Op::PercentChange
            | Op::Percent => 2,
            Op::Dup
            | Op::Drop
            | Op::Neg
            | Op::Sqrt
            | Op::Ln
            | Op::Log10
            | Op::Exp
            | Op::Inv
            | Op::Sin
            | Op::Cos
            | Op::Tan
            | Op::Square
            | Op::Cube
            | Op::Cbrt
            | Op::Exp10
            | Op::Sinh
            | Op::Cosh
            | Op::Tanh
            | Op::Asin
            | Op::Acos
            | Op::Atan
            | Op::Asinh
            | Op::Acosh
            | Op::Atanh
            | Op::Factorial
            | Op::BitNot
            | Op::ByteFlip
            | Op::ToHms
            | Op::ToH
            | Op::Conv(_) => 1,
            Op::Clear | Op::Pi | Op::E | Op::Enter | Op::LastX | Op::ClearX | Op::Const(_) => 0,
        }
    }

    /// `"+" -> Add`, `"DUP" -> Dup` (case-insensitive), `"sqrt" -> Sqrt`, `"pi" -> Pi`, ecc.
    #[must_use]
    pub fn from_token(token: &str) -> Option<Op> {
        match token {
            "+" => Some(Op::Add),
            "-" => Some(Op::Sub),
            "*" => Some(Op::Mul),
            "/" => Some(Op::Div),
            "%" => Some(Op::Percent),
            "!" => Some(Op::Factorial),
            "^" => Some(Op::Pow),
            "<<" => Some(Op::Shl),
            ">>" => Some(Op::Shr),
            // L'etichetta del tasto (Exp) vale come token: e' la regola "il testo sul tasto
            // e' anche la chiave dell'azione". Sta fra i letterali perche' il ramo
            // case-insensitive di "exp" (e^x, piu' sotto) prenderebbe anche "Exp".
            "Exp" => Some(Op::Ee),
            t if t.eq_ignore_ascii_case("enter") => Some(Op::Enter),
            t if t.eq_ignore_ascii_case("lastx") => Some(Op::LastX),
            t if t.eq_ignore_ascii_case("clx") => Some(Op::ClearX),
            t if t.eq_ignore_ascii_case("dup") => Some(Op::Dup),
            t if t.eq_ignore_ascii_case("swap") => Some(Op::Swap),
            t if t.eq_ignore_ascii_case("drop") => Some(Op::Drop),
            t if t.eq_ignore_ascii_case("neg") => Some(Op::Neg),
            t if t.eq_ignore_ascii_case("rd") => Some(Op::RollDown),
            t if t.eq_ignore_ascii_case("ru") => Some(Op::RollUp),
            t if t.eq_ignore_ascii_case("clear") => Some(Op::Clear),
            t if t.eq_ignore_ascii_case("sqrt") => Some(Op::Sqrt),
            t if t.eq_ignore_ascii_case("ln") => Some(Op::Ln),
            t if t.eq_ignore_ascii_case("log") => Some(Op::Log10),
            t if t.eq_ignore_ascii_case("exp") => Some(Op::Exp),
            t if t.eq_ignore_ascii_case("inv") => Some(Op::Inv),
            t if t.eq_ignore_ascii_case("sin") => Some(Op::Sin),
            t if t.eq_ignore_ascii_case("cos") => Some(Op::Cos),
            t if t.eq_ignore_ascii_case("tan") => Some(Op::Tan),
            t if t.eq_ignore_ascii_case("pi") => Some(Op::Pi),
            t if t.eq_ignore_ascii_case("e") => Some(Op::E),
            t if t.eq_ignore_ascii_case("sq") => Some(Op::Square),
            t if t.eq_ignore_ascii_case("cube") => Some(Op::Cube),
            t if t.eq_ignore_ascii_case("cbrt") => Some(Op::Cbrt),
            t if t.eq_ignore_ascii_case("exp10") => Some(Op::Exp10),
            t if t.eq_ignore_ascii_case("sinh") => Some(Op::Sinh),
            t if t.eq_ignore_ascii_case("cosh") => Some(Op::Cosh),
            t if t.eq_ignore_ascii_case("tanh") => Some(Op::Tanh),
            t if t.eq_ignore_ascii_case("asin") => Some(Op::Asin),
            t if t.eq_ignore_ascii_case("acos") => Some(Op::Acos),
            t if t.eq_ignore_ascii_case("atan") => Some(Op::Atan),
            t if t.eq_ignore_ascii_case("asinh") => Some(Op::Asinh),
            t if t.eq_ignore_ascii_case("acosh") => Some(Op::Acosh),
            t if t.eq_ignore_ascii_case("atanh") => Some(Op::Atanh),
            t if t.eq_ignore_ascii_case("fact") => Some(Op::Factorial),
            t if t.eq_ignore_ascii_case("pow") => Some(Op::Pow),
            t if t.eq_ignore_ascii_case("yroot") => Some(Op::NthRoot),
            t if t.eq_ignore_ascii_case("ee") => Some(Op::Ee),
            t if t.eq_ignore_ascii_case("not") => Some(Op::BitNot),
            t if t.eq_ignore_ascii_case("and") => Some(Op::BitAnd),
            t if t.eq_ignore_ascii_case("or") => Some(Op::BitOr),
            t if t.eq_ignore_ascii_case("xor") => Some(Op::BitXor),
            t if t.eq_ignore_ascii_case("shl") => Some(Op::Shl),
            t if t.eq_ignore_ascii_case("shr") => Some(Op::Shr),
            t if t.eq_ignore_ascii_case("rol") => Some(Op::RotateLeft),
            t if t.eq_ignore_ascii_case("ror") => Some(Op::RotateRight),
            t if t.eq_ignore_ascii_case("bswap") => Some(Op::ByteFlip),
            t if t.eq_ignore_ascii_case("ncr") => Some(Op::Comb),
            t if t.eq_ignore_ascii_case("npr") => Some(Op::Perm),
            t if t.eq_ignore_ascii_case("mod") => Some(Op::Mod),
            t if t.eq_ignore_ascii_case("dpct") || t == "Δ%" => Some(Op::PercentChange),
            t if t.eq_ignore_ascii_case("hms")
                || t.eq_ignore_ascii_case("→hms")
                || t.eq_ignore_ascii_case("->hms") =>
            {
                Some(Op::ToHms)
            }
            t if t.eq_ignore_ascii_case("h")
                || t.eq_ignore_ascii_case("→h")
                || t.eq_ignore_ascii_case("->h") =>
            {
                Some(Op::ToH)
            }
            _ => None,
        }
    }

    /// Simbolo canonico per i messaggi d'errore: `"+"`, `"dup"`, …
    #[must_use]
    pub fn symbol(self) -> &'static str {
        match self {
            Op::Add => "+",
            Op::Sub => "-",
            Op::Mul => "*",
            Op::Div => "/",
            Op::Dup => "dup",
            Op::Swap => "swap",
            Op::Drop => "drop",
            Op::Neg => "neg",
            Op::Percent => "%",
            Op::RollDown => "rd",
            Op::RollUp => "ru",
            Op::Clear => "clear",
            Op::Sqrt => "sqrt",
            Op::Ln => "ln",
            Op::Log10 => "log",
            Op::Exp => "exp",
            Op::Inv => "inv",
            Op::Sin => "sin",
            Op::Cos => "cos",
            Op::Tan => "tan",
            Op::Pi => "pi",
            Op::E => "e",
            Op::Square => "x²",
            Op::Cube => "x³",
            Op::Cbrt => "∛",
            Op::Exp10 => "10ˣ",
            Op::Sinh => "sinh",
            Op::Cosh => "cosh",
            Op::Tanh => "tanh",
            Op::Asin => "sin⁻¹",
            Op::Acos => "cos⁻¹",
            Op::Atan => "tan⁻¹",
            Op::Asinh => "sinh⁻¹",
            Op::Acosh => "cosh⁻¹",
            Op::Atanh => "tanh⁻¹",
            Op::Factorial => "x!",
            Op::Pow => "xʸ",
            Op::NthRoot => "ʸ√x",
            Op::Ee => "Exp",
            Op::BitNot => "NOT",
            Op::BitAnd => "AND",
            Op::BitOr => "OR",
            Op::BitXor => "XOR",
            Op::Shl => "<<",
            Op::Shr => ">>",
            Op::RotateLeft => "ROL",
            Op::RotateRight => "ROR",
            Op::ByteFlip => "BSWAP",
            Op::Enter => "enter",
            Op::LastX => "lastx",
            Op::ClearX => "clx",
            Op::Comb => "nCr",
            Op::Perm => "nPr",
            Op::Mod => "MOD",
            Op::PercentChange => "Δ%",
            Op::ToHms => "→HMS",
            Op::ToH => "→H",
            Op::Conv(_) => "conv",
            Op::Const(_) => "const",
        }
    }
}

impl std::fmt::Display for Op {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.symbol())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_arity() {
        assert_eq!(Op::Add.arity(), 2);
        assert_eq!(Op::Sub.arity(), 2);
        assert_eq!(Op::Mul.arity(), 2);
        assert_eq!(Op::Div.arity(), 2);
        assert_eq!(Op::Swap.arity(), 2);
        assert_eq!(Op::Dup.arity(), 1);
        assert_eq!(Op::Drop.arity(), 1);
        assert_eq!(Op::Neg.arity(), 1);
        assert_eq!(Op::Percent.arity(), 2);
        assert_eq!(Op::RollDown.arity(), 2);
        assert_eq!(Op::RollUp.arity(), 2);
        assert_eq!(Op::Clear.arity(), 0);
        assert_eq!(Op::Sqrt.arity(), 1);
        assert_eq!(Op::Ln.arity(), 1);
        assert_eq!(Op::Log10.arity(), 1);
        assert_eq!(Op::Exp.arity(), 1);
        assert_eq!(Op::Inv.arity(), 1);
        assert_eq!(Op::Sin.arity(), 1);
        assert_eq!(Op::Cos.arity(), 1);
        assert_eq!(Op::Tan.arity(), 1);
        assert_eq!(Op::Pi.arity(), 0);
        assert_eq!(Op::E.arity(), 0);
        // Nuove unarie (Fase 8b)
        assert_eq!(Op::Square.arity(), 1);
        assert_eq!(Op::Cube.arity(), 1);
        assert_eq!(Op::Cbrt.arity(), 1);
        assert_eq!(Op::Exp10.arity(), 1);
        assert_eq!(Op::Sinh.arity(), 1);
        assert_eq!(Op::Cosh.arity(), 1);
        assert_eq!(Op::Tanh.arity(), 1);
        assert_eq!(Op::Asin.arity(), 1);
        assert_eq!(Op::Acos.arity(), 1);
        assert_eq!(Op::Atan.arity(), 1);
        assert_eq!(Op::Asinh.arity(), 1);
        assert_eq!(Op::Acosh.arity(), 1);
        assert_eq!(Op::Atanh.arity(), 1);
        assert_eq!(Op::Factorial.arity(), 1);
        // Nuove binarie (Fase 8b)
        assert_eq!(Op::Pow.arity(), 2);
        assert_eq!(Op::NthRoot.arity(), 2);
        assert_eq!(Op::Ee.arity(), 2);
        // Operazioni sui bit (Fase 8d)
        assert_eq!(Op::BitNot.arity(), 1);
        assert_eq!(Op::BitAnd.arity(), 2);
        assert_eq!(Op::BitOr.arity(), 2);
        assert_eq!(Op::BitXor.arity(), 2);
        assert_eq!(Op::Shl.arity(), 2);
        assert_eq!(Op::Shr.arity(), 2);
        assert_eq!(Op::RotateLeft.arity(), 2);
        assert_eq!(Op::RotateRight.arity(), 2);
        assert_eq!(Op::ByteFlip.arity(), 1);
        // Nuove operazioni stack HP (Fase 8j1)
        assert_eq!(Op::Enter.arity(), 0);
        assert_eq!(Op::LastX.arity(), 0);
        assert_eq!(Op::ClearX.arity(), 0);
        // Nuove operazioni calcolo combinatorio, modulo e variazione percentuale (Fase 8q)
        assert_eq!(Op::Comb.arity(), 2);
        assert_eq!(Op::Perm.arity(), 2);
        assert_eq!(Op::Mod.arity(), 2);
        assert_eq!(Op::PercentChange.arity(), 2);
        // Conversioni gradi/ore ↔ minuti/secondi (Fase 8t)
        assert_eq!(Op::ToHms.arity(), 1);
        assert_eq!(Op::ToH.arity(), 1);
        assert_eq!(Op::Conv(0).arity(), 1);
        assert_eq!(Op::Const(0).arity(), 0);
    }

    #[test]
    fn test_from_token_symbols() {
        assert_eq!(Op::from_token("+"), Some(Op::Add));
        assert_eq!(Op::from_token("-"), Some(Op::Sub));
        assert_eq!(Op::from_token("*"), Some(Op::Mul));
        assert_eq!(Op::from_token("/"), Some(Op::Div));
        assert_eq!(Op::from_token("%"), Some(Op::Percent));
        assert_eq!(Op::from_token("!"), Some(Op::Factorial));
        assert_eq!(Op::from_token("^"), Some(Op::Pow));
        assert_eq!(Op::from_token("<<"), Some(Op::Shl));
        assert_eq!(Op::from_token(">>"), Some(Op::Shr));
        assert_eq!(Op::from_token("enter"), Some(Op::Enter));
        assert_eq!(Op::from_token("lastx"), Some(Op::LastX));
        assert_eq!(Op::from_token("clx"), Some(Op::ClearX));
        assert_eq!(Op::from_token("sqrt"), Some(Op::Sqrt));
        assert_eq!(Op::from_token("ln"), Some(Op::Ln));
        assert_eq!(Op::from_token("log"), Some(Op::Log10));
        assert_eq!(Op::from_token("exp"), Some(Op::Exp));
        assert_eq!(Op::from_token("inv"), Some(Op::Inv));
        assert_eq!(Op::from_token("sin"), Some(Op::Sin));
        assert_eq!(Op::from_token("cos"), Some(Op::Cos));
        assert_eq!(Op::from_token("tan"), Some(Op::Tan));
        assert_eq!(Op::from_token("pi"), Some(Op::Pi));
        assert_eq!(Op::from_token("e"), Some(Op::E));
        assert_eq!(Op::from_token("sq"), Some(Op::Square));
        assert_eq!(Op::from_token("cube"), Some(Op::Cube));
        assert_eq!(Op::from_token("cbrt"), Some(Op::Cbrt));
        assert_eq!(Op::from_token("exp10"), Some(Op::Exp10));
        assert_eq!(Op::from_token("sinh"), Some(Op::Sinh));
        assert_eq!(Op::from_token("cosh"), Some(Op::Cosh));
        assert_eq!(Op::from_token("tanh"), Some(Op::Tanh));
        assert_eq!(Op::from_token("asin"), Some(Op::Asin));
        assert_eq!(Op::from_token("acos"), Some(Op::Acos));
        assert_eq!(Op::from_token("atan"), Some(Op::Atan));
        assert_eq!(Op::from_token("asinh"), Some(Op::Asinh));
        assert_eq!(Op::from_token("acosh"), Some(Op::Acosh));
        assert_eq!(Op::from_token("atanh"), Some(Op::Atanh));
        assert_eq!(Op::from_token("fact"), Some(Op::Factorial));
        assert_eq!(Op::from_token("pow"), Some(Op::Pow));
        assert_eq!(Op::from_token("yroot"), Some(Op::NthRoot));
        assert_eq!(Op::from_token("ee"), Some(Op::Ee));
        assert_eq!(Op::from_token("not"), Some(Op::BitNot));
        assert_eq!(Op::from_token("and"), Some(Op::BitAnd));
        assert_eq!(Op::from_token("or"), Some(Op::BitOr));
        assert_eq!(Op::from_token("xor"), Some(Op::BitXor));
        assert_eq!(Op::from_token("shl"), Some(Op::Shl));
        assert_eq!(Op::from_token("shr"), Some(Op::Shr));
        assert_eq!(Op::from_token("rol"), Some(Op::RotateLeft));
        assert_eq!(Op::from_token("ror"), Some(Op::RotateRight));
        assert_eq!(Op::from_token("bswap"), Some(Op::ByteFlip));
        assert_eq!(Op::from_token("ncr"), Some(Op::Comb));
        assert_eq!(Op::from_token("npr"), Some(Op::Perm));
        assert_eq!(Op::from_token("mod"), Some(Op::Mod));
        assert_eq!(Op::from_token("dpct"), Some(Op::PercentChange));
        assert_eq!(Op::from_token("Δ%"), Some(Op::PercentChange));
        assert_eq!(Op::from_token("hms"), Some(Op::ToHms));
        assert_eq!(Op::from_token("→hms"), Some(Op::ToHms));
        assert_eq!(Op::from_token("->hms"), Some(Op::ToHms));
        assert_eq!(Op::from_token("h"), Some(Op::ToH));
        assert_eq!(Op::from_token("→h"), Some(Op::ToH));
        assert_eq!(Op::from_token("->h"), Some(Op::ToH));
    }

    #[test]
    fn test_from_token_case_insensitivity() {
        assert_eq!(Op::from_token("hms"), Some(Op::ToHms));
        assert_eq!(Op::from_token("HMS"), Some(Op::ToHms));
        assert_eq!(Op::from_token("Hms"), Some(Op::ToHms));
        assert_eq!(Op::from_token("→HMS"), Some(Op::ToHms));
        assert_eq!(Op::from_token("->HMS"), Some(Op::ToHms));

        assert_eq!(Op::from_token("h"), Some(Op::ToH));
        assert_eq!(Op::from_token("H"), Some(Op::ToH));
        assert_eq!(Op::from_token("→H"), Some(Op::ToH));
        assert_eq!(Op::from_token("->H"), Some(Op::ToH));

        assert_eq!(Op::from_token("dup"), Some(Op::Dup));
        assert_eq!(Op::from_token("DUP"), Some(Op::Dup));
        assert_eq!(Op::from_token("Dup"), Some(Op::Dup));

        assert_eq!(Op::from_token("enter"), Some(Op::Enter));
        assert_eq!(Op::from_token("ENTER"), Some(Op::Enter));
        assert_eq!(Op::from_token("Enter"), Some(Op::Enter));

        assert_eq!(Op::from_token("lastx"), Some(Op::LastX));
        assert_eq!(Op::from_token("LASTX"), Some(Op::LastX));
        assert_eq!(Op::from_token("LastX"), Some(Op::LastX));

        assert_eq!(Op::from_token("clx"), Some(Op::ClearX));
        assert_eq!(Op::from_token("CLX"), Some(Op::ClearX));
        assert_eq!(Op::from_token("Clx"), Some(Op::ClearX));

        assert_eq!(Op::from_token("swap"), Some(Op::Swap));
        assert_eq!(Op::from_token("SWAP"), Some(Op::Swap));
        assert_eq!(Op::from_token("sWaP"), Some(Op::Swap));

        assert_eq!(Op::from_token("drop"), Some(Op::Drop));
        assert_eq!(Op::from_token("DROP"), Some(Op::Drop));
        assert_eq!(Op::from_token("dRoP"), Some(Op::Drop));

        assert_eq!(Op::from_token("neg"), Some(Op::Neg));
        assert_eq!(Op::from_token("NEG"), Some(Op::Neg));
        assert_eq!(Op::from_token("nEg"), Some(Op::Neg));

        assert_eq!(Op::from_token("rd"), Some(Op::RollDown));
        assert_eq!(Op::from_token("RD"), Some(Op::RollDown));
        assert_eq!(Op::from_token("Rd"), Some(Op::RollDown));

        assert_eq!(Op::from_token("ru"), Some(Op::RollUp));
        assert_eq!(Op::from_token("RU"), Some(Op::RollUp));
        assert_eq!(Op::from_token("Ru"), Some(Op::RollUp));

        assert_eq!(Op::from_token("clear"), Some(Op::Clear));
        assert_eq!(Op::from_token("CLEAR"), Some(Op::Clear));
        assert_eq!(Op::from_token("cLeAr"), Some(Op::Clear));

        assert_eq!(Op::from_token("sqrt"), Some(Op::Sqrt));
        assert_eq!(Op::from_token("SQRT"), Some(Op::Sqrt));
        assert_eq!(Op::from_token("SqRt"), Some(Op::Sqrt));

        assert_eq!(Op::from_token("ln"), Some(Op::Ln));
        assert_eq!(Op::from_token("LN"), Some(Op::Ln));
        assert_eq!(Op::from_token("Ln"), Some(Op::Ln));

        assert_eq!(Op::from_token("log"), Some(Op::Log10));
        assert_eq!(Op::from_token("LOG"), Some(Op::Log10));
        assert_eq!(Op::from_token("LoG"), Some(Op::Log10));

        assert_eq!(Op::from_token("exp"), Some(Op::Exp));
        assert_eq!(Op::from_token("EXP"), Some(Op::Exp));
        // "Exp" e' l'etichetta del tasto della notazione scientifica (Op::Ee): la grafia
        // esatta batte il ramo case-insensitive di e^x, cosi' chi digita quello che legge
        // sul tasto ottiene quello che il tasto fa.
        assert_eq!(Op::from_token("Exp"), Some(Op::Ee));
        assert_eq!(Op::from_token("EE"), Some(Op::Ee));
        assert_eq!(Op::from_token("ee"), Some(Op::Ee));

        assert_eq!(Op::from_token("inv"), Some(Op::Inv));
        assert_eq!(Op::from_token("INV"), Some(Op::Inv));
        assert_eq!(Op::from_token("InV"), Some(Op::Inv));

        assert_eq!(Op::from_token("sin"), Some(Op::Sin));
        assert_eq!(Op::from_token("SIN"), Some(Op::Sin));
        assert_eq!(Op::from_token("sIn"), Some(Op::Sin));

        assert_eq!(Op::from_token("cos"), Some(Op::Cos));
        assert_eq!(Op::from_token("COS"), Some(Op::Cos));
        assert_eq!(Op::from_token("cOs"), Some(Op::Cos));

        assert_eq!(Op::from_token("tan"), Some(Op::Tan));
        assert_eq!(Op::from_token("TAN"), Some(Op::Tan));
        assert_eq!(Op::from_token("TaN"), Some(Op::Tan));

        assert_eq!(Op::from_token("pi"), Some(Op::Pi));
        assert_eq!(Op::from_token("PI"), Some(Op::Pi));
        assert_eq!(Op::from_token("Pi"), Some(Op::Pi));

        assert_eq!(Op::from_token("e"), Some(Op::E));
        assert_eq!(Op::from_token("E"), Some(Op::E));

        assert_eq!(Op::from_token("sq"), Some(Op::Square));
        assert_eq!(Op::from_token("SQ"), Some(Op::Square));
        assert_eq!(Op::from_token("cube"), Some(Op::Cube));
        assert_eq!(Op::from_token("CUBE"), Some(Op::Cube));
        assert_eq!(Op::from_token("cbrt"), Some(Op::Cbrt));
        assert_eq!(Op::from_token("CBRT"), Some(Op::Cbrt));
        assert_eq!(Op::from_token("exp10"), Some(Op::Exp10));
        assert_eq!(Op::from_token("EXP10"), Some(Op::Exp10));
        assert_eq!(Op::from_token("sinh"), Some(Op::Sinh));
        assert_eq!(Op::from_token("SINH"), Some(Op::Sinh));
        assert_eq!(Op::from_token("cosh"), Some(Op::Cosh));
        assert_eq!(Op::from_token("COSH"), Some(Op::Cosh));
        assert_eq!(Op::from_token("tanh"), Some(Op::Tanh));
        assert_eq!(Op::from_token("TANH"), Some(Op::Tanh));
        assert_eq!(Op::from_token("asin"), Some(Op::Asin));
        assert_eq!(Op::from_token("ASIN"), Some(Op::Asin));
        assert_eq!(Op::from_token("acos"), Some(Op::Acos));
        assert_eq!(Op::from_token("ACOS"), Some(Op::Acos));
        assert_eq!(Op::from_token("atan"), Some(Op::Atan));
        assert_eq!(Op::from_token("ATAN"), Some(Op::Atan));
        assert_eq!(Op::from_token("asinh"), Some(Op::Asinh));
        assert_eq!(Op::from_token("ASINH"), Some(Op::Asinh));
        assert_eq!(Op::from_token("acosh"), Some(Op::Acosh));
        assert_eq!(Op::from_token("ACOSH"), Some(Op::Acosh));
        assert_eq!(Op::from_token("atanh"), Some(Op::Atanh));
        assert_eq!(Op::from_token("ATANH"), Some(Op::Atanh));
        assert_eq!(Op::from_token("fact"), Some(Op::Factorial));
        assert_eq!(Op::from_token("FACT"), Some(Op::Factorial));
        assert_eq!(Op::from_token("pow"), Some(Op::Pow));
        assert_eq!(Op::from_token("POW"), Some(Op::Pow));
        assert_eq!(Op::from_token("yroot"), Some(Op::NthRoot));
        assert_eq!(Op::from_token("YROOT"), Some(Op::NthRoot));
        assert_eq!(Op::from_token("ee"), Some(Op::Ee));
        assert_eq!(Op::from_token("EE"), Some(Op::Ee));

        assert_eq!(Op::from_token("not"), Some(Op::BitNot));
        assert_eq!(Op::from_token("NOT"), Some(Op::BitNot));
        assert_eq!(Op::from_token("Not"), Some(Op::BitNot));

        assert_eq!(Op::from_token("and"), Some(Op::BitAnd));
        assert_eq!(Op::from_token("AND"), Some(Op::BitAnd));
        assert_eq!(Op::from_token("And"), Some(Op::BitAnd));

        assert_eq!(Op::from_token("or"), Some(Op::BitOr));
        assert_eq!(Op::from_token("OR"), Some(Op::BitOr));
        assert_eq!(Op::from_token("Or"), Some(Op::BitOr));

        assert_eq!(Op::from_token("xor"), Some(Op::BitXor));
        assert_eq!(Op::from_token("XOR"), Some(Op::BitXor));
        assert_eq!(Op::from_token("Xor"), Some(Op::BitXor));

        assert_eq!(Op::from_token("shl"), Some(Op::Shl));
        assert_eq!(Op::from_token("SHL"), Some(Op::Shl));
        assert_eq!(Op::from_token("Shl"), Some(Op::Shl));

        assert_eq!(Op::from_token("shr"), Some(Op::Shr));
        assert_eq!(Op::from_token("SHR"), Some(Op::Shr));
        assert_eq!(Op::from_token("Shr"), Some(Op::Shr));

        assert_eq!(Op::from_token("rol"), Some(Op::RotateLeft));
        assert_eq!(Op::from_token("ROL"), Some(Op::RotateLeft));
        assert_eq!(Op::from_token("Rol"), Some(Op::RotateLeft));

        assert_eq!(Op::from_token("ror"), Some(Op::RotateRight));
        assert_eq!(Op::from_token("ROR"), Some(Op::RotateRight));
        assert_eq!(Op::from_token("Ror"), Some(Op::RotateRight));

        assert_eq!(Op::from_token("bswap"), Some(Op::ByteFlip));
        assert_eq!(Op::from_token("BSWAP"), Some(Op::ByteFlip));
        assert_eq!(Op::from_token("Bswap"), Some(Op::ByteFlip));

        assert_eq!(Op::from_token("ncr"), Some(Op::Comb));
        assert_eq!(Op::from_token("NCR"), Some(Op::Comb));
        assert_eq!(Op::from_token("nCr"), Some(Op::Comb));

        assert_eq!(Op::from_token("npr"), Some(Op::Perm));
        assert_eq!(Op::from_token("NPR"), Some(Op::Perm));
        assert_eq!(Op::from_token("nPr"), Some(Op::Perm));

        assert_eq!(Op::from_token("mod"), Some(Op::Mod));
        assert_eq!(Op::from_token("MOD"), Some(Op::Mod));
        assert_eq!(Op::from_token("Mod"), Some(Op::Mod));

        assert_eq!(Op::from_token("dpct"), Some(Op::PercentChange));
        assert_eq!(Op::from_token("DPCT"), Some(Op::PercentChange));
        assert_eq!(Op::from_token("Dpct"), Some(Op::PercentChange));
    }

    #[test]
    fn test_from_token_invalid() {
        assert_eq!(Op::from_token("foo"), None);
        assert_eq!(Op::from_token("sqr"), None);
        assert_eq!(Op::from_token("123"), None);
        assert_eq!(Op::from_token("++"), None);
        assert_eq!(Op::from_token(""), None);
        assert_eq!(Op::from_token("%%"), None);
    }

    #[test]
    fn test_symbol() {
        assert_eq!(Op::Add.symbol(), "+");
        assert_eq!(Op::Sub.symbol(), "-");
        assert_eq!(Op::Mul.symbol(), "*");
        assert_eq!(Op::Div.symbol(), "/");
        assert_eq!(Op::Dup.symbol(), "dup");
        assert_eq!(Op::Swap.symbol(), "swap");
        assert_eq!(Op::Drop.symbol(), "drop");
        assert_eq!(Op::Neg.symbol(), "neg");
        assert_eq!(Op::Percent.symbol(), "%");
        assert_eq!(Op::RollDown.symbol(), "rd");
        assert_eq!(Op::RollUp.symbol(), "ru");
        assert_eq!(Op::Clear.symbol(), "clear");
        assert_eq!(Op::Sqrt.symbol(), "sqrt");
        assert_eq!(Op::Ln.symbol(), "ln");
        assert_eq!(Op::Log10.symbol(), "log");
        assert_eq!(Op::Exp.symbol(), "exp");
        assert_eq!(Op::Inv.symbol(), "inv");
        assert_eq!(Op::Sin.symbol(), "sin");
        assert_eq!(Op::Cos.symbol(), "cos");
        assert_eq!(Op::Tan.symbol(), "tan");
        assert_eq!(Op::Pi.symbol(), "pi");
        assert_eq!(Op::E.symbol(), "e");
        assert_eq!(Op::Square.symbol(), "x²");
        assert_eq!(Op::Cube.symbol(), "x³");
        assert_eq!(Op::Cbrt.symbol(), "∛");
        assert_eq!(Op::Exp10.symbol(), "10ˣ");
        assert_eq!(Op::Sinh.symbol(), "sinh");
        assert_eq!(Op::Cosh.symbol(), "cosh");
        assert_eq!(Op::Tanh.symbol(), "tanh");
        assert_eq!(Op::Asin.symbol(), "sin⁻¹");
        assert_eq!(Op::Acos.symbol(), "cos⁻¹");
        assert_eq!(Op::Atan.symbol(), "tan⁻¹");
        assert_eq!(Op::Asinh.symbol(), "sinh⁻¹");
        assert_eq!(Op::Acosh.symbol(), "cosh⁻¹");
        assert_eq!(Op::Atanh.symbol(), "tanh⁻¹");
        assert_eq!(Op::Factorial.symbol(), "x!");
        assert_eq!(Op::Pow.symbol(), "xʸ");
        assert_eq!(Op::NthRoot.symbol(), "ʸ√x");
        // Etichetta/simbolo visivo sull'asta aggiornato a "Exp", token invariato
        assert_eq!(Op::Ee.symbol(), "Exp");
        assert_eq!(Op::BitNot.symbol(), "NOT");
        assert_eq!(Op::BitAnd.symbol(), "AND");
        assert_eq!(Op::BitOr.symbol(), "OR");
        assert_eq!(Op::BitXor.symbol(), "XOR");
        assert_eq!(Op::Shl.symbol(), "<<");
        assert_eq!(Op::Shr.symbol(), ">>");
        assert_eq!(Op::RotateLeft.symbol(), "ROL");
        assert_eq!(Op::RotateRight.symbol(), "ROR");
        assert_eq!(Op::ByteFlip.symbol(), "BSWAP");
        assert_eq!(Op::Enter.symbol(), "enter");
        assert_eq!(Op::LastX.symbol(), "lastx");
        assert_eq!(Op::ClearX.symbol(), "clx");
        assert_eq!(Op::Comb.symbol(), "nCr");
        assert_eq!(Op::Perm.symbol(), "nPr");
        assert_eq!(Op::Mod.symbol(), "MOD");
        assert_eq!(Op::PercentChange.symbol(), "Δ%");
        assert_eq!(Op::ToHms.symbol(), "→HMS");
        assert_eq!(Op::ToH.symbol(), "→H");
        assert_eq!(Op::Conv(0).symbol(), "conv");
        assert_eq!(Op::Const(0).symbol(), "const");
    }

    #[test]
    fn test_display() {
        assert_eq!(format!("{}", Op::Add), "+");
        assert_eq!(format!("{}", Op::Dup), "dup");
        assert_eq!(format!("{}", Op::Enter), "enter");
        assert_eq!(format!("{}", Op::LastX), "lastx");
        assert_eq!(format!("{}", Op::ClearX), "clx");
        assert_eq!(format!("{}", Op::Neg), "neg");
        assert_eq!(format!("{}", Op::Percent), "%");
        assert_eq!(format!("{}", Op::RollDown), "rd");
        assert_eq!(format!("{}", Op::RollUp), "ru");
        assert_eq!(format!("{}", Op::Clear), "clear");
        assert_eq!(format!("{}", Op::Sqrt), "sqrt");
        assert_eq!(format!("{}", Op::Ln), "ln");
        assert_eq!(format!("{}", Op::Log10), "log");
        assert_eq!(format!("{}", Op::Exp), "exp");
        assert_eq!(format!("{}", Op::Inv), "inv");
        assert_eq!(format!("{}", Op::Sin), "sin");
        assert_eq!(format!("{}", Op::Cos), "cos");
        assert_eq!(format!("{}", Op::Tan), "tan");
        assert_eq!(format!("{}", Op::Pi), "pi");
        assert_eq!(format!("{}", Op::E), "e");
        assert_eq!(format!("{}", Op::Square), "x²");
        assert_eq!(format!("{}", Op::Cube), "x³");
        assert_eq!(format!("{}", Op::Cbrt), "∛");
        assert_eq!(format!("{}", Op::Exp10), "10ˣ");
        assert_eq!(format!("{}", Op::Sinh), "sinh");
        assert_eq!(format!("{}", Op::Cosh), "cosh");
        assert_eq!(format!("{}", Op::Tanh), "tanh");
        assert_eq!(format!("{}", Op::Asin), "sin⁻¹");
        assert_eq!(format!("{}", Op::Acos), "cos⁻¹");
        assert_eq!(format!("{}", Op::Atan), "tan⁻¹");
        assert_eq!(format!("{}", Op::Asinh), "sinh⁻¹");
        assert_eq!(format!("{}", Op::Acosh), "cosh⁻¹");
        assert_eq!(format!("{}", Op::Atanh), "tanh⁻¹");
        assert_eq!(format!("{}", Op::Factorial), "x!");
        assert_eq!(format!("{}", Op::Pow), "xʸ");
        assert_eq!(format!("{}", Op::NthRoot), "ʸ√x");
        // Etichetta/simbolo visivo dell'operatore mostrato a video: "Exp" (token "ee"/"EE" invariati)
        assert_eq!(format!("{}", Op::Ee), "Exp");
        assert_eq!(format!("{}", Op::BitNot), "NOT");
        assert_eq!(format!("{}", Op::BitAnd), "AND");
        assert_eq!(format!("{}", Op::BitOr), "OR");
        assert_eq!(format!("{}", Op::BitXor), "XOR");
        assert_eq!(format!("{}", Op::Shl), "<<");
        assert_eq!(format!("{}", Op::Shr), ">>");
        assert_eq!(format!("{}", Op::RotateLeft), "ROL");
        assert_eq!(format!("{}", Op::RotateRight), "ROR");
        assert_eq!(format!("{}", Op::ByteFlip), "BSWAP");
        assert_eq!(format!("{}", Op::Comb), "nCr");
        assert_eq!(format!("{}", Op::Perm), "nPr");
        assert_eq!(format!("{}", Op::Mod), "MOD");
        assert_eq!(format!("{}", Op::PercentChange), "Δ%");
        assert_eq!(format!("{}", Op::ToHms), "→HMS");
        assert_eq!(format!("{}", Op::ToH), "→H");
    }

    #[test]
    fn test_invariante_etichetta_exp_e_token_ee() {
        // Regola del progetto: il simbolo che l'operatore mostra sull'asta è "Exp"
        // (cambio di etichetta), mentre i token da riga di comando ("ee" ed "EE")
        // continuano a produrre Op::Ee senza sostituzione né regressioni.
        assert_eq!(Op::from_token("ee"), Some(Op::Ee));
        assert_eq!(Op::from_token("EE"), Some(Op::Ee));
        assert_eq!(Op::Ee.symbol(), "Exp");
        assert_eq!(format!("{}", Op::Ee), "Exp");
    }
}
