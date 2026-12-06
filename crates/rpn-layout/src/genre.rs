//! Generi dei tasti per la calcolatrice RPN.

/// Genere o categoria funzionale di un tasto nell'interfaccia.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyGenre {
    /// Cifra o separatore numerico (0..9, A..F, virgola, EE).
    Number,
    /// Operatore aritmetico, scientifico o logico (+, −, ×, ÷, sin, AND...).
    Operator,
    /// Capsula per la manipolazione dello stack e registri (x⇄y, LSTx, drop, STO, RCL).
    Capsule,
    /// Commutatore di modalità (vista Std/Sci/Prog, 2º, Deg/Rad/Grad).
    Toggle,
    /// Comando di controllo (enter, C, ⌫, CLX, base HEX/DEC/OCT/BIN, bit).
    Command,
}
