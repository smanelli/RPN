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
}

impl Op {
    /// Quanti operandi consuma dallo stack.
    #[must_use]
    pub fn arity(self) -> usize {
        match self {
            Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Swap | Op::RollDown | Op::RollUp => 2,
            Op::Dup | Op::Drop | Op::Neg | Op::Percent => 1,
            Op::Clear => 0,
        }
    }

    /// `"+" -> Add`, `"DUP" -> Dup` (case-insensitive), `"pi" -> None` finché non esiste.
    #[must_use]
    pub fn from_token(token: &str) -> Option<Op> {
        match token {
            "+" => Some(Op::Add),
            "-" => Some(Op::Sub),
            "*" => Some(Op::Mul),
            "/" => Some(Op::Div),
            "%" => Some(Op::Percent),
            t if t.eq_ignore_ascii_case("dup") => Some(Op::Dup),
            t if t.eq_ignore_ascii_case("swap") => Some(Op::Swap),
            t if t.eq_ignore_ascii_case("drop") => Some(Op::Drop),
            t if t.eq_ignore_ascii_case("neg") => Some(Op::Neg),
            t if t.eq_ignore_ascii_case("rd") => Some(Op::RollDown),
            t if t.eq_ignore_ascii_case("ru") => Some(Op::RollUp),
            t if t.eq_ignore_ascii_case("clear") => Some(Op::Clear),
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
        assert_eq!(Op::Percent.arity(), 1);
        assert_eq!(Op::RollDown.arity(), 2);
        assert_eq!(Op::RollUp.arity(), 2);
        assert_eq!(Op::Clear.arity(), 0);
    }

    #[test]
    fn test_from_token_symbols() {
        assert_eq!(Op::from_token("+"), Some(Op::Add));
        assert_eq!(Op::from_token("-"), Some(Op::Sub));
        assert_eq!(Op::from_token("*"), Some(Op::Mul));
        assert_eq!(Op::from_token("/"), Some(Op::Div));
        assert_eq!(Op::from_token("%"), Some(Op::Percent));
    }

    #[test]
    fn test_from_token_case_insensitivity() {
        assert_eq!(Op::from_token("dup"), Some(Op::Dup));
        assert_eq!(Op::from_token("DUP"), Some(Op::Dup));
        assert_eq!(Op::from_token("Dup"), Some(Op::Dup));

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
    }

    #[test]
    fn test_from_token_invalid() {
        assert_eq!(Op::from_token("pi"), None);
        assert_eq!(Op::from_token("foo"), None);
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
    }

    #[test]
    fn test_display() {
        assert_eq!(format!("{}", Op::Add), "+");
        assert_eq!(format!("{}", Op::Dup), "dup");
        assert_eq!(format!("{}", Op::Neg), "neg");
        assert_eq!(format!("{}", Op::Percent), "%");
        assert_eq!(format!("{}", Op::RollDown), "rd");
        assert_eq!(format!("{}", Op::RollUp), "ru");
        assert_eq!(format!("{}", Op::Clear), "clear");
    }
}
