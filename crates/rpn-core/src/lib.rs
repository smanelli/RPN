//! Motore della calcolatrice RPN.
//!
//! Fase 1: scheletro. L'API pubblica proposta in `DESIGN.md` viene implementata in fase 2.

/// Tipo dei numeri sullo stack.
///
/// Unico punto di cambio se un giorno si vuole precisione decimale (`rust_decimal`)
/// o interi a precisione arbitraria (`num-bigint`): vedi DESIGN.md, decisione D2.
pub type Num = f64;
