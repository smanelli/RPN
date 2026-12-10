//! Stato di digitazione del numero (mantissa, esponente EE).
//!
//! Gestisce l'inserimento interattivo del numero prima della finalizzazione
//! nello stack (registro X). Vedi `docs/enter-exponent.md`.

use crate::engine::{Base, NumberMode};
use crate::error::RpnError;
use crate::value::{Value, parse_int_buffer};

/// Buffer e stato dell'esponente durante la digitazione con EE.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ExponentEntry {
    /// Cifre dell'esponente (fino a 3 cifre, es. "5", "123").
    pub digits: String,
    /// Indica se il segno dell'esponente è negativo.
    pub negative: bool,
}

impl ExponentEntry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.digits.is_empty() && !self.negative
    }
}

/// Stato di digitazione di un numero nel motore RPN.
///
/// Contiene:
/// - buffer della mantissa;
/// - buffer dell'esponente (opzionale);
/// - indicatore «sono nell'esponente».
///
/// Espone le operazioni: cifra, virgola, `+/−`, `⌫`, `EE` e finalizzazione.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NumberEntry {
    mantissa: String,
    exponent: Option<ExponentEntry>,
    in_exponent: bool,
}

impl NumberEntry {
    /// Crea un nuovo stato di digitazione vuoto.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Restituisce `true` se non vi è alcuna cifra o carattere digitato.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.mantissa.is_empty() && self.exponent.is_none() && !self.in_exponent
    }

    /// Restituisce `true` se la digitazione si trova attualmente nell'esponente (dopo `EE`).
    #[must_use]
    pub fn in_exponent(&self) -> bool {
        self.in_exponent
    }

    /// Riferimento alla stringa della mantissa.
    #[must_use]
    pub fn mantissa(&self) -> &str {
        &self.mantissa
    }

    /// Riferimento allo stato dell'esponente, se presente.
    #[must_use]
    pub fn exponent(&self) -> Option<&ExponentEntry> {
        self.exponent.as_ref()
    }

    /// Verifica se la mantissa contiene almeno una cifra.
    #[must_use]
    pub fn has_mantissa_digits(&self) -> bool {
        self.mantissa.chars().any(|c| c.is_ascii_hexdigit())
    }

    /// Testo formattato da visualizzare durante la battitura.
    ///
    /// Esempi: `"1.23"`, `"1.23e"`, `"1.23e5"`, `"1.23e-5"`, `"-1.23e-5"`.
    #[must_use]
    pub fn display_text(&self) -> String {
        if self.is_empty() {
            return String::new();
        }
        if !self.in_exponent {
            return self.mantissa.clone();
        }
        if let Some(exp) = &self.exponent {
            let sign = if exp.negative { "-" } else { "" };
            format!("{}e{}{}", self.mantissa, sign, exp.digits)
        } else {
            format!("{}e", self.mantissa)
        }
    }

    /// Inserisce una cifra nel buffer attivo.
    ///
    /// Se si trova nell'esponente, accetta solo cifre decimali fino a un massimo di 3 cifre.
    /// Fuori dall'esponente, inserisce la cifra nella mantissa.
    pub fn push_digit(&mut self, digit: char) {
        if self.in_exponent {
            if digit.is_ascii_digit()
                && let Some(exp) = &mut self.exponent
                && exp.digits.len() < 3
            {
                exp.digits.push(digit);
            }
        } else if digit.is_ascii_hexdigit() {
            self.mantissa.push(digit);
        }
    }

    /// Inserisce la virgola o punto decimale.
    ///
    /// Regola 6: la virgola dentro l'esponente è ignorata (l'esponente è un intero).
    /// Fuori dall'esponente, aggiunge un solo separatore decimale alla mantissa.
    pub fn push_comma(&mut self) {
        if self.in_exponent {
            return;
        }
        if !self.mantissa.contains('.') {
            if self.mantissa.is_empty() || self.mantissa == "-" {
                self.mantissa.push_str("0.");
            } else {
                self.mantissa.push('.');
            }
        }
    }

    /// Attiva la scrittura dell'esponente (`EE`).
    ///
    /// Regola 3: `EE` su campo vuoto non fa nulla.
    /// Regola 4: `EE` premuto di nuovo mentre si è già nell'esponente non fa nulla.
    pub fn push_ee(&mut self) {
        if self.in_exponent {
            return;
        }
        if !self.has_mantissa_digits() {
            return;
        }
        self.in_exponent = true;
        self.exponent = Some(ExponentEntry::default());
    }

    /// Inverte il segno del campo correntemente attivo.
    ///
    /// Regola 5 e 9: `+/−` dentro l'esponente ne cambia il segno; fuori cambia la mantissa.
    /// I due segni sono indipendenti.
    pub fn toggle_sign(&mut self) {
        if self.in_exponent {
            if let Some(exp) = &mut self.exponent {
                exp.negative = !exp.negative;
            }
        } else if self.mantissa.starts_with('-') {
            self.mantissa.remove(0);
        } else {
            self.mantissa.insert(0, '-');
        }
    }

    /// Cancella l'ultimo carattere digitato (`⌫`).
    ///
    /// Regola 7: `⌫` dentro l'esponente cancella una cifra dell'esponente; quando non ne restano
    /// torna alla mantissa, e il `⌫` successivo cancella la mantissa.
    pub fn backspace(&mut self) {
        if self.in_exponent {
            if let Some(exp) = &mut self.exponent {
                if !exp.digits.is_empty() {
                    exp.digits.pop();
                } else if exp.negative {
                    exp.negative = false;
                } else {
                    // Esponente vuoto (nessuna cifra né segno): torna alla mantissa
                    self.in_exponent = false;
                    self.exponent = None;
                }
            } else {
                self.in_exponent = false;
            }
        } else if !self.mantissa.is_empty() {
            self.mantissa.pop();
            if self.mantissa == "-" {
                self.mantissa.clear();
            }
        }
    }

    /// Azzera completamente lo stato di digitazione.
    pub fn clear(&mut self) {
        self.mantissa.clear();
        self.exponent = None;
        self.in_exponent = false;
    }

    /// Valore intero a 64 bit digitato finora, interpretato nella base specificata.
    ///
    /// Se non vi è alcun carattere digitato o se il valore non è un intero valido,
    /// restituisce `None`. Usato per mostrare i bit nella vista programmatore durante la digitazione.
    #[must_use]
    pub fn int_value(&self, base: Base) -> Option<u64> {
        if self.mantissa.is_empty() {
            None
        } else {
            parse_int_buffer(&self.mantissa, base)
        }
    }

    /// Finalizza il valore digitato e restituisce il `Value` da mettere in X.
    ///
    /// Se il buffer è vuoto, restituisce `Ok(None)`.
    /// Se `mantissa × 10^esponente` esce dalla portata di un `f64` (overflow verso `inf`
    /// o underflow verso `0`), restituisce un errore esplicito `RpnError::BadNumber`.
    pub fn finalize(&mut self, mode: NumberMode, base: Base) -> Result<Option<Value>, RpnError> {
        if self.is_empty() {
            return Ok(None);
        }

        if self.in_exponent || mode == NumberMode::Real {
            let token = self.display_text();
            let s = self.build_parse_string();
            let parsed = match s.parse::<f64>() {
                Ok(v) => v,
                Err(_) => {
                    self.clear();
                    return Err(RpnError::BadNumber { token });
                }
            };

            let mantissa_is_zero = self.mantissa_is_zero();
            let is_overflow = !parsed.is_finite();
            let is_underflow = parsed == 0.0 && !mantissa_is_zero;

            if is_overflow || is_underflow {
                self.clear();
                return Err(RpnError::BadNumber { token });
            }

            self.clear();
            Ok(Some(Value::Real(parsed)))
        } else {
            let token = self.mantissa.clone();
            let val = match base {
                Base::Dec => {
                    if let Ok(n) = self.mantissa.parse::<i64>() {
                        n
                    } else if let Some(u) = parse_int_buffer(&self.mantissa, base) {
                        u as i64
                    } else {
                        self.clear();
                        return Err(RpnError::BadNumber { token });
                    }
                }
                Base::Hex | Base::Oct | Base::Bin => {
                    if let Some(u) = parse_int_buffer(&self.mantissa, base) {
                        u as i64
                    } else {
                        self.clear();
                        return Err(RpnError::BadNumber { token });
                    }
                }
            };
            self.clear();
            Ok(Some(Value::Int(val)))
        }
    }

    fn build_parse_string(&self) -> String {
        let mut s = self.mantissa.clone();
        if s.is_empty() || s == "-" {
            return s;
        }
        if self.in_exponent
            && let Some(exp) = &self.exponent
        {
            s.push('e');
            if exp.negative {
                s.push('-');
            }
            if exp.digits.is_empty() {
                s.push('0');
            } else {
                s.push_str(&exp.digits);
            }
        }
        s
    }

    fn mantissa_is_zero(&self) -> bool {
        if let Ok(v) = self.mantissa.parse::<f64>() {
            v == 0.0
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fase_9n1_mantissa_ee_esponente_positivo() {
        let mut entry = NumberEntry::new();
        // 1.23 EE 5 -> valore 123000
        for c in "1.23".chars() {
            if c == '.' {
                entry.push_comma();
            } else {
                entry.push_digit(c);
            }
        }
        assert_eq!(entry.display_text(), "1.23");

        entry.push_ee();
        assert_eq!(entry.display_text(), "1.23e");

        entry.push_digit('5');
        assert_eq!(entry.display_text(), "1.23e5");

        let val = entry
            .finalize(NumberMode::Real, Base::Dec)
            .expect("finalizzazione riuscita");
        assert_eq!(val, Some(Value::Real(123000.0)));
        assert!(entry.is_empty());
    }

    #[test]
    fn test_fase_9n1_mantissa_ee_esponente_negativo() {
        let mut entry = NumberEntry::new();
        // 1.23 EE +/- 5 -> 0.0000123
        for c in "1.23".chars() {
            if c == '.' {
                entry.push_comma();
            } else {
                entry.push_digit(c);
            }
        }
        entry.push_ee();
        assert_eq!(entry.display_text(), "1.23e");

        entry.toggle_sign();
        assert_eq!(entry.display_text(), "1.23e-");

        entry.push_digit('5');
        assert_eq!(entry.display_text(), "1.23e-5");

        let val = entry
            .finalize(NumberMode::Real, Base::Dec)
            .expect("finalizzazione riuscita");
        assert_eq!(val, Some(Value::Real(0.0000123)));
        assert!(entry.is_empty());
    }

    #[test]
    fn test_fase_9n1_ee_su_campo_vuoto_nessun_effetto() {
        let mut entry = NumberEntry::new();
        // EE su campo vuoto: nessun cambio di stato
        assert!(entry.is_empty());
        entry.push_ee();
        assert!(entry.is_empty());
        assert!(!entry.in_exponent());
        assert_eq!(entry.display_text(), "");

        let val = entry
            .finalize(NumberMode::Real, Base::Dec)
            .expect("finalizzazione campo vuoto");
        assert_eq!(val, None);
    }

    #[test]
    fn test_fase_9n1_ee_due_volte_nessun_effetto() {
        let mut entry = NumberEntry::new();
        // EE premuto due volte: la seconda non ha effetto
        entry.push_digit('1');
        entry.push_comma();
        entry.push_digit('2');
        entry.push_digit('3');
        entry.push_ee();
        assert_eq!(entry.display_text(), "1.23e");
        assert!(entry.in_exponent());

        // Seconda pressione di EE: non deve fare nulla
        entry.push_ee();
        assert_eq!(entry.display_text(), "1.23e");
        assert!(entry.in_exponent());

        entry.push_digit('5');
        assert_eq!(entry.display_text(), "1.23e5");

        let val = entry
            .finalize(NumberMode::Real, Base::Dec)
            .expect("finalizzazione");
        assert_eq!(val, Some(Value::Real(123000.0)));
    }

    #[test]
    fn test_fase_9n1_backspace_esponente_e_ritorno_mantissa() {
        let mut entry = NumberEntry::new();
        // ⌫ nell'esponente: toglie una cifra; con l'esponente vuoto torna alla mantissa
        for c in "1.23".chars() {
            if c == '.' {
                entry.push_comma();
            } else {
                entry.push_digit(c);
            }
        }
        entry.push_ee();
        entry.push_digit('5');
        assert_eq!(entry.display_text(), "1.23e5");

        // 1º backspace: toglie la cifra '5'
        entry.backspace();
        assert_eq!(entry.display_text(), "1.23e");
        assert!(entry.in_exponent());

        // 2º backspace: con esponente vuoto torna alla mantissa
        entry.backspace();
        assert_eq!(entry.display_text(), "1.23");
        assert!(!entry.in_exponent());

        // 3º backspace: cancella la mantissa ('3')
        entry.backspace();
        assert_eq!(entry.display_text(), "1.2");
        assert!(!entry.in_exponent());

        // Caso con segno negativo: 1.23 EE +/- 5
        entry.clear();
        for c in "1.23".chars() {
            if c == '.' {
                entry.push_comma();
            } else {
                entry.push_digit(c);
            }
        }
        entry.push_ee();
        entry.toggle_sign();
        entry.push_digit('5');
        assert_eq!(entry.display_text(), "1.23e-5");

        // Backspace toglie cifra '5' -> 1.23e-
        entry.backspace();
        assert_eq!(entry.display_text(), "1.23e-");

        // Backspace toglie il segno negativo -> 1.23e
        entry.backspace();
        assert_eq!(entry.display_text(), "1.23e");

        // Backspace con esponente vuoto -> torna alla mantissa 1.23
        entry.backspace();
        assert_eq!(entry.display_text(), "1.23");
        assert!(!entry.in_exponent());
    }

    #[test]
    fn test_fase_9n1_virgola_nell_esponente_ignorata() {
        let mut entry = NumberEntry::new();
        // La virgola dentro l'esponente è ignorata (l'esponente è un intero)
        entry.push_digit('1');
        entry.push_ee();
        assert_eq!(entry.display_text(), "1e");

        entry.push_comma();
        assert_eq!(
            entry.display_text(),
            "1e",
            "La virgola nell'esponente deve essere ignorata"
        );

        entry.push_digit('2');
        assert_eq!(entry.display_text(), "1e2");

        entry.push_comma();
        assert_eq!(
            entry.display_text(),
            "1e2",
            "La virgola dopo cifre dell'esponente deve essere ignorata"
        );

        let val = entry
            .finalize(NumberMode::Real, Base::Dec)
            .expect("finalizzazione");
        assert_eq!(val, Some(Value::Real(100.0)));
    }

    #[test]
    fn test_fase_9n1_esponente_fuori_portata_errore_esplicito() {
        // Esponente fuori portata in eccesso -> errore BadNumber, non inf
        let mut entry = NumberEntry::new();
        entry.push_digit('1');
        entry.push_ee();
        entry.push_digit('5');
        entry.push_digit('0');
        entry.push_digit('0');
        assert_eq!(entry.display_text(), "1e500");

        let res = entry.finalize(NumberMode::Real, Base::Dec);
        assert_eq!(
            res,
            Err(RpnError::BadNumber {
                token: "1e500".to_string()
            }),
            "Un esponente che produce overflow deve dare BadNumber esplicito, mai inf"
        );
        assert!(entry.is_empty(), "entry deve essere azzerata dopo l'errore");

        // Esponente fuori portata verso lo zero -> errore BadNumber, non 0
        let mut entry2 = NumberEntry::new();
        entry2.push_digit('1');
        entry2.push_ee();
        entry2.toggle_sign();
        entry2.push_digit('5');
        entry2.push_digit('0');
        entry2.push_digit('0');
        assert_eq!(entry2.display_text(), "1e-500");

        let res2 = entry2.finalize(NumberMode::Real, Base::Dec);
        assert_eq!(
            res2,
            Err(RpnError::BadNumber {
                token: "1e-500".to_string()
            }),
            "Un esponente che produce underflow a 0 con mantissa non nulla deve dare BadNumber esplicito, mai 0 silenzioso"
        );
        assert!(entry2.is_empty());
    }

    #[test]
    fn test_fase_9n1_segni_indipendenti_mantissa_ed_esponente() {
        let mut entry = NumberEntry::new();
        // +/- fuori cambia la mantissa, dentro l'esponente
        for c in "1.23".chars() {
            if c == '.' {
                entry.push_comma();
            } else {
                entry.push_digit(c);
            }
        }
        // Segno mantissa negativo
        entry.toggle_sign();
        assert_eq!(entry.display_text(), "-1.23");

        // Passaggio all'esponente
        entry.push_ee();
        assert_eq!(entry.display_text(), "-1.23e");

        // Segno esponente negativo
        entry.toggle_sign();
        assert_eq!(entry.display_text(), "-1.23e-");

        entry.push_digit('2');
        assert_eq!(entry.display_text(), "-1.23e-2");

        // Inversione segno esponente (torna positivo) mentre mantissa resta negativa
        entry.toggle_sign();
        assert_eq!(entry.display_text(), "-1.23e2");

        let val = entry
            .finalize(NumberMode::Real, Base::Dec)
            .expect("finalizzazione");
        assert_eq!(val, Some(Value::Real(-123.0)));
    }

    #[test]
    fn test_fase_9n1_testo_display_durante_battitura() {
        let mut entry = NumberEntry::new();
        // RealCalc display: 1.23e5 e 1.23e-5
        for c in "1.23".chars() {
            if c == '.' {
                entry.push_comma();
            } else {
                entry.push_digit(c);
            }
        }
        entry.push_ee();
        entry.push_digit('5');
        assert_eq!(entry.display_text(), "1.23e5");

        entry.toggle_sign();
        assert_eq!(entry.display_text(), "1.23e-5");
    }

    #[test]
    fn test_fase_9n1_limite_tre_cifre_esponente() {
        let mut entry = NumberEntry::new();
        entry.push_digit('1');
        entry.push_ee();
        entry.push_digit('1');
        entry.push_digit('2');
        entry.push_digit('3');
        assert_eq!(entry.display_text(), "1e123");

        // Quarta cifra deve essere ignorata
        entry.push_digit('4');
        assert_eq!(
            entry.display_text(),
            "1e123",
            "La quarta cifra dell'esponente deve essere ignorata"
        );
    }
}
