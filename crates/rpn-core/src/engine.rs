//! Motore di calcolo RPN.
//!
//! Vedi DESIGN.md, §4 e decisioni D4, D5, D12.

use std::collections::VecDeque;

use crate::command::{Command, REGISTERS};
use crate::entry::NumberEntry;
use crate::error::RpnError;
use crate::op::Op;
use crate::value::{DisplayFormat, DisplayStyle, Num, Value};

/// Modalità d'angolo per le funzioni trigonometriche (gradi o radianti o gradi centesimali).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AngleMode {
    #[default]
    Rad,
    Deg,
    Grad,
}

impl std::fmt::Display for AngleMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Rad => write!(f, "rad"),
            Self::Deg => write!(f, "deg"),
            Self::Grad => write!(f, "grad"),
        }
    }
}

/// Modalità numerica del motore: reale o intera a 64 bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NumberMode {
    #[default]
    Real,
    Integer,
}

impl std::fmt::Display for NumberMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Real => write!(f, "real"),
            Self::Integer => write!(f, "int"),
        }
    }
}

/// Base numerica per la modalità intera.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Base {
    Bin = 2,
    Oct = 8,
    #[default]
    Dec = 10,
    Hex = 16,
}

impl Base {
    #[must_use]
    pub const fn radix(self) -> u32 {
        self as u32
    }
}

impl std::fmt::Display for Base {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bin => write!(f, "bin"),
            Self::Oct => write!(f, "oct"),
            Self::Dec => write!(f, "dec"),
            Self::Hex => write!(f, "hex"),
        }
    }
}

/// Numero massimo di passi conservati nella storia per l'undo.
pub const MAX_UNDO_DEPTH: usize = 100;

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Il token era un numero: è stato impilato.
    Pushed(Value),
    /// Un'operazione è stata eseguita; `top` è la nuova cima (`None` se lo stack è vuoto, es. dopo `drop`).
    Applied { op: Op, top: Option<Value> },
    /// Il valore in cima allo stack è stato copiato nel registro specificato (`top` non cambia).
    Stored { register: usize, top: Option<Value> },
    /// Il valore del registro specificato è stato impilato.
    Recalled {
        register: usize,
        value: Value,
        top: Option<Value>,
    },
    /// Modalità d'angolo modificata (deg o rad).
    AngleModeChanged { mode: AngleMode, top: Option<Value> },
    /// Modalità numerica modificata (real o int).
    NumberModeChanged {
        mode: NumberMode,
        top: Option<Value>,
    },
    /// Base numerica modificata (bin, oct, dec, hex).
    BaseChanged { base: Base, top: Option<Value> },
    /// Bit capovolto nella cima dello stack.
    BitToggled { bit: u8, top: Option<Value> },
    /// Stile di visualizzazione modificato (norm, fix, sci, eng con decimali).
    DisplayStyleChanged {
        style: DisplayStyle,
        top: Option<Value>,
    },
}

impl Outcome {
    /// La cima dello stack dopo questo passo, se presente.
    #[must_use]
    pub fn top(&self) -> Option<Value> {
        match self {
            Self::Pushed(n) => Some(*n),
            Self::Applied { top, .. }
            | Self::Stored { top, .. }
            | Self::Recalled { top, .. }
            | Self::AngleModeChanged { top, .. }
            | Self::NumberModeChanged { top, .. }
            | Self::BaseChanged { top, .. }
            | Self::BitToggled { top, .. }
            | Self::DisplayStyleChanged { top, .. } => *top,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Snapshot {
    stack: Vec<Value>,
    registers: [Value; REGISTERS],
    last_x: Value,
    lift_enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Engine {
    stack: Vec<Value>,
    registers: [Value; REGISTERS],
    history: VecDeque<Snapshot>,
    angle_mode: AngleMode,
    number_mode: NumberMode,
    base: Base,
    display_style: DisplayStyle,
    last_x: Value,
    lift_enabled: bool,
    digit_entry: NumberEntry,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    #[must_use]
    pub fn new() -> Self {
        Self {
            stack: Vec::new(),
            registers: [Value::Real(0.0); REGISTERS],
            history: VecDeque::new(),
            angle_mode: AngleMode::Rad,
            number_mode: NumberMode::Real,
            base: Base::Dec,
            display_style: DisplayStyle::default(),
            last_x: Value::Real(0.0),
            lift_enabled: true,
            digit_entry: NumberEntry::new(),
        }
    }

    /// Modalità d'angolo attiva per le funzioni trigonometriche.
    #[must_use]
    pub fn angle_mode(&self) -> AngleMode {
        self.angle_mode
    }

    /// Imposta la modalità d'angolo (non entra nella storia dell'undo).
    pub fn set_angle_mode(&mut self, mode: AngleMode) {
        self.angle_mode = mode;
    }

    /// Modalità numerica attiva (Real o Integer).
    #[must_use]
    pub fn number_mode(&self) -> NumberMode {
        self.number_mode
    }

    /// Imposta la modalità numerica (non entra nella storia dell'undo).
    ///
    /// Al passaggio a `Integer` lo stack e i registri si convertono: `Value::Real(v)` → `Value::Int(v as i64)`.
    /// In Rust `as i64` tronca verso zero e satura a `i64::MIN/MAX`, quindi `inf` e `NaN` diventano valori finiti.
    /// Al ritorno a `Real`: `Value::Int(i)` → `Value::Real(i as f64)`.
    pub fn set_number_mode(&mut self, mode: NumberMode) {
        if self.number_mode == mode {
            return;
        }
        self.number_mode = mode;
        match mode {
            NumberMode::Integer => {
                for val in &mut self.stack {
                    if let Value::Real(v) = *val {
                        *val = Value::Int(v as i64);
                    }
                }
                for val in &mut self.registers {
                    if let Value::Real(v) = *val {
                        *val = Value::Int(v as i64);
                    }
                }
                if let Value::Real(v) = self.last_x {
                    self.last_x = Value::Int(v as i64);
                }
            }
            NumberMode::Real => {
                for val in &mut self.stack {
                    if let Value::Int(i) = *val {
                        *val = Value::Real(i as f64);
                    }
                }
                for val in &mut self.registers {
                    if let Value::Int(i) = *val {
                        *val = Value::Real(i as f64);
                    }
                }
                if let Value::Int(i) = self.last_x {
                    self.last_x = Value::Real(i as f64);
                }
            }
        }
    }

    /// Base numerica attiva per la modalità intera.
    #[must_use]
    pub fn base(&self) -> Base {
        self.base
    }

    /// Imposta la base numerica (non entra nella storia dell'undo).
    ///
    /// `set_base` con una base diversa da `Dec` implica `NumberMode::Integer`.
    /// `set_base(Dec)` non forza `Real`.
    pub fn set_base(&mut self, base: Base) {
        self.base = base;
        if base != Base::Dec {
            self.set_number_mode(NumberMode::Integer);
        }
    }

    /// Stile di visualizzazione attivo (formato e numero di decimali).
    #[must_use]
    pub fn display_style(&self) -> DisplayStyle {
        self.display_style
    }

    /// Imposta lo stile di visualizzazione (non entra nella storia dell'undo).
    pub fn set_display_style(&mut self, style: DisplayStyle) {
        self.display_style = style;
    }

    /// Imposta il formato di visualizzazione (Norm, Fix, Sci, Eng) preservando i decimali.
    pub fn set_display_format(&mut self, format: DisplayFormat) {
        self.display_style.format = format;
    }

    /// Imposta il numero di cifre decimali (0..=9).
    pub fn set_decimals(&mut self, decimals: u8) {
        if decimals <= 9 {
            self.display_style.decimals = decimals;
        }
    }

    pub fn set_max_denominator(&mut self, max_denominator: u16) {
        if [10, 100, 1000, 10000].contains(&max_denominator) {
            self.display_style.max_denominator = max_denominator;
        }
    }

    /// Formatta un valore secondo la base e lo stile di visualizzazione correnti del motore.
    #[must_use]
    pub fn format_value(&self, value: &Value) -> String {
        crate::value::format_value_styled(value, self.base, self.display_style)
    }

    /// Vista sullo stack, dal basso alla cima.
    #[must_use]
    pub fn stack(&self) -> &[Value] {
        &self.stack
    }

    #[must_use]
    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    #[must_use]
    pub fn top(&self) -> Option<Value> {
        self.stack.last().copied()
    }

    /// Vista sui 10 registri di memoria (da 0 a 9).
    #[must_use]
    pub fn registers(&self) -> &[Value; REGISTERS] {
        &self.registers
    }

    /// Valore del registro specificato, se valido (0..9).
    #[must_use]
    pub fn register(&self, index: usize) -> Option<Value> {
        self.registers.get(index).copied()
    }

    /// Ripristina tutti i dieci registri di memoria (Fase 9m1).
    ///
    /// Salva uno snapshot dello stato attuale nella storia dell'undo (un solo passo
    /// per tutti e dieci i registri) e scrive i nuovi valori nei registri.
    /// Non tocca lo stack, `last_x` né `lift_enabled`.
    pub fn restore_registers(&mut self, registers: [Value; REGISTERS]) {
        let prev = self.snapshot();
        self.push_history(prev);
        self.registers = registers;
    }

    /// Ultimo valore di X prima dell'ultima funzione numerica (LAST X).
    #[must_use]
    pub fn last_x(&self) -> Value {
        self.last_x
    }

    /// Stato del sollevamento dello stack.
    #[must_use]
    pub fn lift_enabled(&self) -> bool {
        self.lift_enabled
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            stack: self.stack.clone(),
            registers: self.registers,
            last_x: self.last_x,
            lift_enabled: self.lift_enabled,
        }
    }

    fn push_history(&mut self, snapshot: Snapshot) {
        if self.history.len() >= MAX_UNDO_DEPTH {
            self.history.pop_front();
        }
        self.history.push_back(snapshot);
    }

    /// Un passo annullabile. Granularità: una azione, cioè un `Outcome` (un token applicato).
    /// Ritorna `true` se ha annullato qualcosa, `false` se la storia è vuota.
    pub fn undo(&mut self) -> bool {
        self.digit_entry.clear();
        if let Some(prev) = self.history.pop_back() {
            self.stack = prev.stack;
            self.registers = prev.registers;
            self.last_x = prev.last_x;
            self.lift_enabled = prev.lift_enabled;
            true
        } else {
            false
        }
    }

    /// Indica se è presente almeno un passo annullabile nella storia.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }

    /// Quanti passi sono annullabili adesso nella storia (al massimo `MAX_UNDO_DEPTH`).
    #[must_use]
    pub fn undo_depth(&self) -> usize {
        self.history.len()
    }

    pub fn push(&mut self, value: Value) {
        if !self.digit_entry.is_empty() {
            let _ = self.finalize_entry();
        }
        let prev = self.snapshot();
        self.push_history(prev);
        self.stack.push(value);
    }

    fn push_number_internal(&mut self, value: Value) {
        let prev = self.snapshot();
        if self.lift_enabled || self.stack.is_empty() {
            self.stack.push(value);
        } else {
            let last = self.stack.len() - 1;
            self.stack[last] = value;
        }
        self.lift_enabled = true;
        self.push_history(prev);
    }

    /// Impila se `lift_enabled`, altrimenti sostituisce la cima. Dopo, `lift_enabled = true`.
    ///
    /// Se vi è un numero in corso di battitura, lo finalizza automaticamente prima di inserire
    /// il nuovo numero nello stack (regola 8 di docs/enter-exponent.md).
    pub fn push_number(&mut self, value: Value) {
        if !self.digit_entry.is_empty() {
            let _ = self.finalize_entry();
        }
        self.push_number_internal(value);
    }

    pub fn clear(&mut self) {
        let prev = self.snapshot();
        self.push_history(prev);
        self.stack.clear();
        self.digit_entry.clear();
    }

    /// Stato di digitazione corrente del numero (mantissa, esponente EE).
    #[must_use]
    pub fn digit_entry(&self) -> &NumberEntry {
        &self.digit_entry
    }

    /// Riferimento mutabile allo stato di digitazione del numero.
    pub fn digit_entry_mut(&mut self) -> &mut NumberEntry {
        &mut self.digit_entry
    }

    /// Inserisce una cifra nello stato di digitazione del numero.
    pub fn entry_digit(&mut self, digit: char) {
        self.digit_entry.push_digit(digit);
    }

    /// Inserisce un punto / virgola decimale nello stato di digitazione.
    pub fn entry_comma(&mut self) {
        self.digit_entry.push_comma();
    }

    /// Inverte il segno del campo correntemente attivo (mantissa fuori dall'esponente, esponente dentro).
    pub fn entry_toggle_sign(&mut self) {
        self.digit_entry.toggle_sign();
    }

    /// Cancella l'ultimo carattere digitato (⌫).
    pub fn entry_backspace(&mut self) {
        self.digit_entry.backspace();
    }

    /// Attiva la digitazione dell'esponente (EE).
    pub fn entry_ee(&mut self) {
        self.digit_entry.push_ee();
    }

    /// Testo da mostrare a display durante la digitazione, o `None` se non si sta digitando.
    #[must_use]
    pub fn entry_display(&self) -> Option<String> {
        if self.digit_entry.is_empty() {
            None
        } else {
            Some(self.digit_entry.display_text())
        }
    }

    /// Annulla e azzera lo stato di digitazione corrente senza modificare la pila.
    pub fn clear_entry(&mut self) {
        self.digit_entry.clear();
    }

    /// Finalizza il numero in corso di digitazione, lo impila nel registro X e ne restituisce il valore.
    ///
    /// Se non vi è alcun numero in corso di digitazione, restituisce `Ok(None)` e non altera lo stack.
    /// Se il numero calcolato eccede i limiti di un `f64` (overflow verso `inf` o underflow verso `0`),
    /// restituisce un errore esplicito `Err(RpnError::BadNumber)` e non altera lo stack.
    pub fn finalize_entry(&mut self) -> Result<Option<Value>, RpnError> {
        if self.digit_entry.is_empty() {
            return Ok(None);
        }
        let res = self.digit_entry.finalize(self.number_mode, self.base)?;
        if let Some(val) = res {
            self.push_number_internal(val);
            Ok(Some(val))
        } else {
            Ok(None)
        }
    }

    /// Valore a 64 bit da mostrare nei bit del programmatore.
    ///
    /// Se vi è un numero in corso di battitura, interpreta la mantissa nella base corrente.
    /// Altrimenti ricade sulla cima dello stack se intero.
    #[must_use]
    pub fn programmer_bit_value(&self) -> Option<u64> {
        if !self.digit_entry.is_empty() {
            self.digit_entry.int_value(self.base)
        } else {
            match self.top() {
                Some(Value::Int(i)) => Some(i as u64),
                _ => None,
            }
        }
    }

    /// Applica una sola operazione, mutando lo stack.
    /// Delega a `apply_command`.
    pub fn apply(&mut self, op: Op) -> Result<Outcome, RpnError> {
        self.apply_command(Command::Op(op))
    }

    /// Applica un comando (operazione senza parametri o comando con argomento), mutando lo stato.
    pub fn apply_command(&mut self, command: Command) -> Result<Outcome, RpnError> {
        if matches!(command, Command::Op(Op::Clear | Op::ClearX)) {
            self.digit_entry.clear();
        } else {
            self.finalize_entry()?;
        }
        let outcome = match command {
            Command::Op(op) => {
                let needed = op.arity();
                let found = self.stack.len();
                if found < needed {
                    return Err(RpnError::StackUnderflow { op, needed, found });
                }

                let prev_snapshot = self.snapshot();
                let x_before = if is_numeric_op(op) {
                    Some(self.stack[found - 1])
                } else {
                    None
                };

                let outcome = match op {
                    Op::Enter => {
                        let zero = match self.number_mode {
                            NumberMode::Real => Value::Real(0.0),
                            NumberMode::Integer => Value::Int(0),
                        };
                        if self.stack.is_empty() {
                            self.stack.push(zero);
                            self.stack.push(zero);
                        } else {
                            let val = *self.stack.last().expect("stack is not empty");
                            self.stack.push(val);
                        }
                        Outcome::Applied {
                            op,
                            top: self.top(),
                        }
                    }
                    Op::LastX => {
                        self.stack.push(self.last_x);
                        Outcome::Applied {
                            op,
                            top: Some(self.last_x),
                        }
                    }
                    Op::ClearX => {
                        let zero = match self.number_mode {
                            NumberMode::Real => Value::Real(0.0),
                            NumberMode::Integer => Value::Int(0),
                        };
                        if let Some(top) = self.stack.last_mut() {
                            *top = zero;
                        } else {
                            self.stack.push(zero);
                        }
                        Outcome::Applied {
                            op,
                            top: Some(zero),
                        }
                    }
                    Op::Add => {
                        let b = self.stack.pop().expect("stack has enough elements");
                        let a = self.stack.pop().expect("stack has enough elements");
                        let res = match (a, b) {
                            (Value::Int(x), Value::Int(y)) => Value::Int(x.wrapping_add(y)),
                            _ => Value::Real(a.as_f64() + b.as_f64()),
                        };
                        self.stack.push(res);
                        Outcome::Applied { op, top: Some(res) }
                    }
                    Op::Sub => {
                        let b = self.stack.pop().expect("stack has enough elements");
                        let a = self.stack.pop().expect("stack has enough elements");
                        let res = match (a, b) {
                            (Value::Int(x), Value::Int(y)) => Value::Int(x.wrapping_sub(y)),
                            _ => Value::Real(a.as_f64() - b.as_f64()),
                        };
                        self.stack.push(res);
                        Outcome::Applied { op, top: Some(res) }
                    }
                    Op::Mul => {
                        let b = self.stack.pop().expect("stack has enough elements");
                        let a = self.stack.pop().expect("stack has enough elements");
                        let res = match (a, b) {
                            (Value::Int(x), Value::Int(y)) => Value::Int(x.wrapping_mul(y)),
                            _ => Value::Real(a.as_f64() * b.as_f64()),
                        };
                        self.stack.push(res);
                        Outcome::Applied { op, top: Some(res) }
                    }
                    Op::Div => {
                        let b = self.stack[found - 1];
                        let a = self.stack[found - 2];
                        match (a, b) {
                            (Value::Int(x), Value::Int(y)) => {
                                if y == 0 {
                                    return Err(RpnError::DivisionByZero);
                                }
                                self.stack.pop();
                                self.stack.pop();
                                let res = Value::Int(x.wrapping_div(y));
                                self.stack.push(res);
                                Outcome::Applied { op, top: Some(res) }
                            }
                            _ => {
                                let y = b.as_f64();
                                if y == 0.0 {
                                    return Err(RpnError::DivisionByZero);
                                }
                                self.stack.pop();
                                self.stack.pop();
                                let res = Value::Real(a.as_f64() / y);
                                self.stack.push(res);
                                Outcome::Applied { op, top: Some(res) }
                            }
                        }
                    }
                    Op::Dup => {
                        let val = self.stack[found - 1];
                        self.stack.push(val);
                        Outcome::Applied { op, top: Some(val) }
                    }
                    Op::Swap => {
                        self.stack.swap(found - 1, found - 2);
                        let top = self.stack.last().copied();
                        Outcome::Applied { op, top }
                    }
                    Op::Drop => {
                        self.stack.pop();
                        let top = self.stack.last().copied();
                        Outcome::Applied { op, top }
                    }
                    Op::Neg => {
                        let last = found - 1;
                        let res = match self.stack[last] {
                            Value::Int(i) => Value::Int(i.wrapping_neg()),
                            Value::Real(v) => Value::Real(-v),
                        };
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Percent => {
                        // Fase 8u2: comportamento HP. Richiede 2 operandi (arità 2),
                        // ma legge Y senza consumarlo dallo stack e sostituisce solo X
                        // con la percentuale calcolata (Y × X / 100).
                        let y_val = self.stack[found - 2];
                        let x_val = self.stack[found - 1];
                        let res = match (y_val, x_val) {
                            (Value::Int(y), Value::Int(x)) => {
                                let prod = (y as i128) * (x as i128);
                                Value::Int((prod / 100) as i64)
                            }
                            _ => Value::Real((y_val.as_f64() * x_val.as_f64()) / 100.0),
                        };
                        let last = found - 1;
                        self.stack[last] = res;
                        Outcome::Applied { op, top: Some(res) }
                    }
                    Op::RollDown => {
                        let k = found.min(4);
                        self.stack[found - k..].rotate_right(1);
                        let top = self.stack.last().copied();
                        Outcome::Applied { op, top }
                    }
                    Op::RollUp => {
                        let k = found.min(4);
                        self.stack[found - k..].rotate_left(1);
                        let top = self.stack.last().copied();
                        Outcome::Applied { op, top }
                    }
                    Op::Clear => {
                        self.stack.clear();
                        Outcome::Applied { op, top: None }
                    }
                    Op::Sqrt => {
                        let last = found - 1;
                        let res = Value::Real(self.stack[last].as_f64().sqrt());
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Ln => {
                        let last = found - 1;
                        let res = Value::Real(self.stack[last].as_f64().ln());
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Log10 => {
                        let last = found - 1;
                        let res = Value::Real(self.stack[last].as_f64().log10());
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Exp => {
                        let last = found - 1;
                        let res = Value::Real(self.stack[last].as_f64().exp());
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Inv => {
                        let val = self.stack[found - 1].as_f64();
                        if val == 0.0 {
                            return Err(RpnError::DivisionByZero);
                        }
                        let last = found - 1;
                        let res = Value::Real(1.0 / val);
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Sin => {
                        let last = found - 1;
                        let mut v = self.stack[last].as_f64();
                        if self.angle_mode == AngleMode::Deg {
                            v = v.to_radians();
                        } else if self.angle_mode == AngleMode::Grad {
                            v *= std::f64::consts::PI / 200.0;
                        }
                        let res = Value::Real(v.sin());
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Cos => {
                        let last = found - 1;
                        let mut v = self.stack[last].as_f64();
                        if self.angle_mode == AngleMode::Deg {
                            v = v.to_radians();
                        } else if self.angle_mode == AngleMode::Grad {
                            v *= std::f64::consts::PI / 200.0;
                        }
                        let res = Value::Real(v.cos());
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Tan => {
                        let last = found - 1;
                        let mut v = self.stack[last].as_f64();
                        if self.angle_mode == AngleMode::Deg {
                            v = v.to_radians();
                        } else if self.angle_mode == AngleMode::Grad {
                            v *= std::f64::consts::PI / 200.0;
                        }
                        let res = Value::Real(v.tan());
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Pi => {
                        let val = Value::Real(std::f64::consts::PI);
                        self.stack.push(val);
                        Outcome::Applied { op, top: Some(val) }
                    }
                    Op::E => {
                        let val = Value::Real(std::f64::consts::E);
                        self.stack.push(val);
                        Outcome::Applied { op, top: Some(val) }
                    }
                    Op::Square => {
                        let last = found - 1;
                        let v = self.stack[last].as_f64();
                        let res = Value::Real(v * v);
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Cube => {
                        let last = found - 1;
                        let v = self.stack[last].as_f64();
                        let res = Value::Real(v * v * v);
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Cbrt => {
                        let last = found - 1;
                        let v = self.stack[last].as_f64();
                        let res = Value::Real(v.cbrt());
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Exp10 => {
                        let last = found - 1;
                        let v = self.stack[last].as_f64();
                        let res = Value::Real(10.0_f64.powf(v));
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Sinh => {
                        let last = found - 1;
                        let v = self.stack[last].as_f64();
                        let res = Value::Real(v.sinh());
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Cosh => {
                        let last = found - 1;
                        let v = self.stack[last].as_f64();
                        let res = Value::Real(v.cosh());
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Tanh => {
                        let last = found - 1;
                        let v = self.stack[last].as_f64();
                        let res = Value::Real(v.tanh());
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Asin => {
                        let last = found - 1;
                        let v = self.stack[last].as_f64();
                        let mut res = v.asin();
                        if self.angle_mode == AngleMode::Deg {
                            res = res.to_degrees();
                        } else if self.angle_mode == AngleMode::Grad {
                            res *= 200.0 / std::f64::consts::PI;
                        }
                        let val = Value::Real(res);
                        self.stack[last] = val;
                        let top = Some(val);
                        Outcome::Applied { op, top }
                    }
                    Op::Acos => {
                        let last = found - 1;
                        let v = self.stack[last].as_f64();
                        let mut res = v.acos();
                        if self.angle_mode == AngleMode::Deg {
                            res = res.to_degrees();
                        } else if self.angle_mode == AngleMode::Grad {
                            res *= 200.0 / std::f64::consts::PI;
                        }
                        let val = Value::Real(res);
                        self.stack[last] = val;
                        let top = Some(val);
                        Outcome::Applied { op, top }
                    }
                    Op::Atan => {
                        let last = found - 1;
                        let v = self.stack[last].as_f64();
                        let mut res = v.atan();
                        if self.angle_mode == AngleMode::Deg {
                            res = res.to_degrees();
                        } else if self.angle_mode == AngleMode::Grad {
                            res *= 200.0 / std::f64::consts::PI;
                        }
                        let val = Value::Real(res);
                        self.stack[last] = val;
                        let top = Some(val);
                        Outcome::Applied { op, top }
                    }
                    Op::Asinh => {
                        let last = found - 1;
                        let v = self.stack[last].as_f64();
                        let res = Value::Real(v.asinh());
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Acosh => {
                        let last = found - 1;
                        let v = self.stack[last].as_f64();
                        let res = Value::Real(v.acosh());
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Atanh => {
                        let last = found - 1;
                        let v = self.stack[last].as_f64();
                        let res = Value::Real(v.atanh());
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Factorial => {
                        let last = found - 1;
                        let v = self.stack[last].as_f64();
                        let res = Value::Real(factorial(v));
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Pow => {
                        let b = self
                            .stack
                            .pop()
                            .expect("stack has enough elements")
                            .as_f64();
                        let a = self
                            .stack
                            .pop()
                            .expect("stack has enough elements")
                            .as_f64();
                        let res = Value::Real(a.powf(b));
                        self.stack.push(res);
                        Outcome::Applied { op, top: Some(res) }
                    }
                    Op::NthRoot => {
                        let b = self.stack[found - 1].as_f64();
                        if b == 0.0 {
                            return Err(RpnError::DivisionByZero);
                        }
                        self.stack.pop();
                        let a = self
                            .stack
                            .pop()
                            .expect("stack has enough elements")
                            .as_f64();
                        let res = Value::Real(a.powf(1.0 / b));
                        self.stack.push(res);
                        Outcome::Applied { op, top: Some(res) }
                    }
                    Op::Ee => {
                        let b = self
                            .stack
                            .pop()
                            .expect("stack has enough elements")
                            .as_f64();
                        let a = self
                            .stack
                            .pop()
                            .expect("stack has enough elements")
                            .as_f64();
                        let res = Value::Real(a * 10.0_f64.powf(b));
                        self.stack.push(res);
                        Outcome::Applied { op, top: Some(res) }
                    }
                    Op::BitNot => {
                        let a = self.stack[found - 1];
                        match a {
                            Value::Int(i) => {
                                let res = Value::Int(!i);
                                self.stack[found - 1] = res;
                                Outcome::Applied { op, top: Some(res) }
                            }
                            Value::Real(_) => return Err(RpnError::NotInteger { op }),
                        }
                    }
                    Op::BitAnd => {
                        let b = self.stack[found - 1];
                        let a = self.stack[found - 2];
                        match (a, b) {
                            (Value::Int(x), Value::Int(y)) => {
                                self.stack.pop();
                                self.stack.pop();
                                let res = Value::Int(x & y);
                                self.stack.push(res);
                                Outcome::Applied { op, top: Some(res) }
                            }
                            _ => return Err(RpnError::NotInteger { op }),
                        }
                    }
                    Op::BitOr => {
                        let b = self.stack[found - 1];
                        let a = self.stack[found - 2];
                        match (a, b) {
                            (Value::Int(x), Value::Int(y)) => {
                                self.stack.pop();
                                self.stack.pop();
                                let res = Value::Int(x | y);
                                self.stack.push(res);
                                Outcome::Applied { op, top: Some(res) }
                            }
                            _ => return Err(RpnError::NotInteger { op }),
                        }
                    }
                    Op::BitXor => {
                        let b = self.stack[found - 1];
                        let a = self.stack[found - 2];
                        match (a, b) {
                            (Value::Int(x), Value::Int(y)) => {
                                self.stack.pop();
                                self.stack.pop();
                                let res = Value::Int(x ^ y);
                                self.stack.push(res);
                                Outcome::Applied { op, top: Some(res) }
                            }
                            _ => return Err(RpnError::NotInteger { op }),
                        }
                    }
                    Op::Shl => {
                        let b = self.stack[found - 1];
                        let a = self.stack[found - 2];
                        match (a, b) {
                            (Value::Int(x), Value::Int(y)) => {
                                self.stack.pop();
                                self.stack.pop();
                                let res = if (0..64).contains(&y) {
                                    Value::Int(x.wrapping_shl(y as u32))
                                } else {
                                    Value::Int(0)
                                };
                                self.stack.push(res);
                                Outcome::Applied { op, top: Some(res) }
                            }
                            _ => return Err(RpnError::NotInteger { op }),
                        }
                    }
                    Op::Shr => {
                        let b = self.stack[found - 1];
                        let a = self.stack[found - 2];
                        match (a, b) {
                            (Value::Int(x), Value::Int(y)) => {
                                self.stack.pop();
                                self.stack.pop();
                                let res = if (0..64).contains(&y) {
                                    Value::Int(x.wrapping_shr(y as u32))
                                } else {
                                    Value::Int(0)
                                };
                                self.stack.push(res);
                                Outcome::Applied { op, top: Some(res) }
                            }
                            _ => return Err(RpnError::NotInteger { op }),
                        }
                    }
                    Op::RotateLeft => {
                        let b = self.stack[found - 1];
                        let a = self.stack[found - 2];
                        match (a, b) {
                            (Value::Int(x), Value::Int(y)) => {
                                self.stack.pop();
                                self.stack.pop();
                                let res = Value::Int(x.rotate_left(y.rem_euclid(64) as u32));
                                self.stack.push(res);
                                Outcome::Applied { op, top: Some(res) }
                            }
                            _ => return Err(RpnError::NotInteger { op }),
                        }
                    }
                    Op::RotateRight => {
                        let b = self.stack[found - 1];
                        let a = self.stack[found - 2];
                        match (a, b) {
                            (Value::Int(x), Value::Int(y)) => {
                                self.stack.pop();
                                self.stack.pop();
                                let res = Value::Int(x.rotate_right(y.rem_euclid(64) as u32));
                                self.stack.push(res);
                                Outcome::Applied { op, top: Some(res) }
                            }
                            _ => return Err(RpnError::NotInteger { op }),
                        }
                    }
                    Op::ByteFlip => {
                        let a = self.stack[found - 1];
                        match a {
                            Value::Int(i) => {
                                let res = Value::Int(i64::from_be_bytes(i.to_le_bytes()));
                                self.stack[found - 1] = res;
                                Outcome::Applied { op, top: Some(res) }
                            }
                            Value::Real(_) => return Err(RpnError::NotInteger { op }),
                        }
                    }
                    Op::Comb => {
                        let b = self.stack[found - 1];
                        let a = self.stack[found - 2];
                        let y = extract_integer(a, op)?;
                        let x = extract_integer(b, op)?;
                        if y < 0 || x < 0 || x > y {
                            return Err(RpnError::DomainError);
                        }
                        self.stack.pop();
                        self.stack.pop();
                        let res = match comb_exact(y as u64, x as u64) {
                            Some(val) => Value::Int(val),
                            None => Value::Real(comb_f64(y as u64, x as u64)),
                        };
                        self.stack.push(res);
                        Outcome::Applied { op, top: Some(res) }
                    }
                    Op::Perm => {
                        let b = self.stack[found - 1];
                        let a = self.stack[found - 2];
                        let y = extract_integer(a, op)?;
                        let x = extract_integer(b, op)?;
                        if y < 0 || x < 0 || x > y {
                            return Err(RpnError::DomainError);
                        }
                        self.stack.pop();
                        self.stack.pop();
                        let res = match perm_exact(y as u64, x as u64) {
                            Some(val) => Value::Int(val),
                            None => Value::Real(perm_f64(y as u64, x as u64)),
                        };
                        self.stack.push(res);
                        Outcome::Applied { op, top: Some(res) }
                    }
                    Op::Mod => {
                        let b = self.stack[found - 1];
                        let a = self.stack[found - 2];
                        let y = extract_integer(a, op)?;
                        let x = extract_integer(b, op)?;
                        if x == 0 {
                            return Err(RpnError::DivisionByZero);
                        }
                        self.stack.pop();
                        self.stack.pop();
                        let mut r = y.wrapping_rem(x);
                        if r != 0 && (r < 0) != (x < 0) {
                            r += x;
                        }
                        let res = Value::Int(r);
                        self.stack.push(res);
                        Outcome::Applied { op, top: Some(res) }
                    }
                    Op::PercentChange => {
                        let b = self.stack[found - 1];
                        let a = self.stack[found - 2];
                        let y = a.as_f64();
                        let x = b.as_f64();
                        if y == 0.0 {
                            return Err(RpnError::DivisionByZero);
                        }
                        self.stack.pop();
                        self.stack.pop();
                        let res = Value::Real(((x - y) / y) * 100.0);
                        self.stack.push(res);
                        Outcome::Applied { op, top: Some(res) }
                    }
                    Op::ToHms => {
                        let last = found - 1;
                        let v = self.stack[last].as_f64();
                        let res = Value::Real(to_hms(v));
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::ToH => {
                        let last = found - 1;
                        let v = self.stack[last].as_f64();
                        let res = Value::Real(to_h(v));
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Conv(idx) => {
                        let conv = rpn_catalog::get_conversion(idx)
                            .ok_or(RpnError::BadConversionIndex(idx))?;
                        let last = found - 1;
                        let v = self.stack[last].as_f64();
                        let res = Value::Real(conv.kind.convert(v));
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Const(idx) => {
                        let c = rpn_catalog::get_constant(idx)
                            .ok_or(RpnError::BadConstantIndex(idx))?;
                        let val = Value::Real(c.value);
                        self.stack.push(val);
                        let top = Some(val);
                        Outcome::Applied { op, top }
                    }
                };

                if let Some(x) = x_before {
                    self.last_x = x;
                }

                self.push_history(prev_snapshot);
                outcome
            }
            Command::Store(register) => {
                if register >= REGISTERS {
                    return Err(RpnError::BadRegister {
                        token: format!("sto {register}"),
                    });
                }
                let needed = 1;
                let found = self.stack.len();
                if found < needed {
                    return Err(RpnError::CommandStackUnderflow {
                        command,
                        needed,
                        found,
                    });
                }
                let val = *self.stack.last().expect("stack has at least 1 element");
                let prev_snapshot = self.snapshot();
                self.registers[register] = val;
                self.push_history(prev_snapshot);
                Outcome::Stored {
                    register,
                    top: Some(val),
                }
            }
            Command::StoreOp { op, register } => {
                if register >= REGISTERS {
                    return Err(RpnError::BadRegister {
                        token: format!(
                            "sto{} {register}",
                            match op {
                                Op::Add => "+",
                                Op::Sub => "-",
                                Op::Mul => "*",
                                Op::Div => "/",
                                _ => op.symbol(),
                            }
                        ),
                    });
                }
                let needed = 1;
                let found = self.stack.len();
                if found < needed {
                    return Err(RpnError::CommandStackUnderflow {
                        command,
                        needed,
                        found,
                    });
                }
                let x = *self.stack.last().expect("stack has at least 1 element");
                let reg_val = self.registers[register];
                let res = match (reg_val, x) {
                    (Value::Int(a), Value::Int(b)) => match op {
                        Op::Add => Value::Int(a.wrapping_add(b)),
                        Op::Sub => Value::Int(a.wrapping_sub(b)),
                        Op::Mul => Value::Int(a.wrapping_mul(b)),
                        Op::Div => {
                            if b == 0 {
                                return Err(RpnError::DivisionByZero);
                            }
                            Value::Int(a.wrapping_div(b))
                        }
                        _ => {
                            return Err(RpnError::BadRegister {
                                token: format!("sto{} {register}", op.symbol()),
                            });
                        }
                    },
                    _ => {
                        let a = reg_val.as_f64();
                        let b = x.as_f64();
                        match op {
                            Op::Add => Value::Real(a + b),
                            Op::Sub => Value::Real(a - b),
                            Op::Mul => Value::Real(a * b),
                            Op::Div => {
                                if b == 0.0 {
                                    return Err(RpnError::DivisionByZero);
                                }
                                Value::Real(a / b)
                            }
                            _ => {
                                return Err(RpnError::BadRegister {
                                    token: format!("sto{} {register}", op.symbol()),
                                });
                            }
                        }
                    }
                };
                let prev_snapshot = self.snapshot();
                self.registers[register] = res;
                self.push_history(prev_snapshot);
                Outcome::Stored {
                    register,
                    top: Some(x),
                }
            }
            Command::Recall(register) => {
                if register >= REGISTERS {
                    return Err(RpnError::BadRegister {
                        token: format!("rcl {register}"),
                    });
                }
                let val = self.registers[register];
                let prev_snapshot = self.snapshot();
                self.stack.push(val);
                self.push_history(prev_snapshot);
                Outcome::Recalled {
                    register,
                    value: val,
                    top: Some(val),
                }
            }
            Command::SetDeg => {
                self.set_angle_mode(AngleMode::Deg);
                let top = self.top();
                Outcome::AngleModeChanged {
                    mode: AngleMode::Deg,
                    top,
                }
            }
            Command::SetRad => {
                self.set_angle_mode(AngleMode::Rad);
                let top = self.top();
                Outcome::AngleModeChanged {
                    mode: AngleMode::Rad,
                    top,
                }
            }
            Command::SetGrad => {
                self.set_angle_mode(AngleMode::Grad);
                let top = self.top();
                Outcome::AngleModeChanged {
                    mode: AngleMode::Grad,
                    top,
                }
            }
            Command::SetMode(mode) => {
                self.set_number_mode(mode);
                let top = self.top();
                Outcome::NumberModeChanged { mode, top }
            }
            Command::SetBase(base) => {
                self.set_base(base);
                let top = self.top();
                Outcome::BaseChanged { base, top }
            }
            Command::SetNorm => {
                self.set_display_format(DisplayFormat::Norm);
                let top = self.top();
                Outcome::DisplayStyleChanged {
                    style: self.display_style,
                    top,
                }
            }
            Command::SetFix(decimals) => {
                self.set_display_style(DisplayStyle {
                    format: DisplayFormat::Fix,
                    decimals,
                    max_denominator: self.display_style.max_denominator,
                });
                let top = self.top();
                Outcome::DisplayStyleChanged {
                    style: self.display_style,
                    top,
                }
            }
            Command::SetSci(decimals) => {
                self.set_display_style(DisplayStyle {
                    format: DisplayFormat::Sci,
                    decimals,
                    max_denominator: self.display_style.max_denominator,
                });
                let top = self.top();
                Outcome::DisplayStyleChanged {
                    style: self.display_style,
                    top,
                }
            }
            Command::SetEng(decimals) => {
                self.set_display_style(DisplayStyle {
                    format: DisplayFormat::Eng,
                    decimals,
                    max_denominator: self.display_style.max_denominator,
                });
                let top = self.top();
                Outcome::DisplayStyleChanged {
                    style: self.display_style,
                    top,
                }
            }
            Command::SetFrac(denominator) => {
                self.set_display_style(DisplayStyle {
                    format: DisplayFormat::Frac,
                    decimals: self.display_style.decimals,
                    max_denominator: denominator,
                });
                let top = self.top();
                Outcome::DisplayStyleChanged {
                    style: self.display_style,
                    top,
                }
            }
            Command::ToggleBit(bit) => {
                if bit >= 64 {
                    return Err(RpnError::BadBit {
                        token: format!("bit {bit}"),
                    });
                }
                let needed = 1;
                let found = self.stack.len();
                if found < needed {
                    return Err(RpnError::CommandStackUnderflow {
                        command,
                        needed,
                        found,
                    });
                }
                let last = found - 1;
                let val = self.stack[last];
                match val {
                    Value::Int(i) => {
                        let res = Value::Int(i ^ (1i64.wrapping_shl(bit as u32)));
                        let prev_snapshot = self.snapshot();
                        self.stack[last] = res;
                        self.push_history(prev_snapshot);
                        Outcome::BitToggled {
                            bit,
                            top: Some(res),
                        }
                    }
                    Value::Real(_) => return Err(RpnError::NotIntegerBit),
                }
            }
        };

        // Regola unica del sollevamento (Fase 8l): dopo ogni comando il sollevamento
        // diventa abilitato, tranne Op::Enter e Op::ClearX che lo disabilitano.
        self.lift_enabled = !matches!(command, Command::Op(Op::Enter | Op::ClearX));

        Ok(outcome)
    }

    /// Valuta una riga intera (token separati da spazi). Vedi D5 per la transazionalità
    /// e D12 per l'accettazione esclusiva di valori finiti.
    /// Ogni `Outcome` corrisponde a un token riuscito: è la granularità su cui si
    /// costruiranno storia e undo in fase 4, senza cambiare questa firma.
    pub fn eval_line(&mut self, line: &str) -> Result<Vec<Outcome>, RpnError> {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let mut working = self.clone();
        working.finalize_entry()?;
        let mut outcomes = Vec::new();
        let mut idx = 0;

        while idx < tokens.len() {
            // Trappola da rispettare: eval_line prova PRIMA i comandi.
            // In esadecimale il token isolato 'e' resta la costante di Eulero,
            // e per scrivere 14 serve una cifra in più ('1E', '0e').
            if let Some((command, consumed)) = crate::command::parse(&tokens[idx..])? {
                let outcome = working.apply_command(command)?;
                outcomes.push(outcome);
                idx += consumed;
            } else {
                let token = tokens[idx];
                match working.number_mode {
                    NumberMode::Real => {
                        if let Ok(num) = token.parse::<Num>() {
                            // D12: un token numerico è valido solo se finito.
                            if !num.is_finite() {
                                return Err(RpnError::BadNumber {
                                    token: token.to_string(),
                                });
                            }
                            let val = Value::Real(num);
                            working.push_number(val);
                            outcomes.push(Outcome::Pushed(val));
                            idx += 1;
                        } else if looks_like_number(token) {
                            return Err(RpnError::BadNumber {
                                token: token.to_string(),
                            });
                        } else {
                            return Err(RpnError::UnknownToken {
                                token: token.to_string(),
                            });
                        }
                    }
                    NumberMode::Integer => {
                        let i = parse_integer_token(token, working.base)?;
                        let val = Value::Int(i);
                        working.push_number(val);
                        outcomes.push(Outcome::Pushed(val));
                        idx += 1;
                    }
                }
            }
        }

        *self = working;
        Ok(outcomes)
    }
}

const fn is_numeric_op(op: Op) -> bool {
    matches!(
        op,
        Op::Add
            | Op::Sub
            | Op::Mul
            | Op::Div
            | Op::Neg
            | Op::Percent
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
            | Op::Pow
            | Op::NthRoot
            | Op::Ee
            | Op::BitNot
            | Op::BitAnd
            | Op::BitOr
            | Op::BitXor
            | Op::Shl
            | Op::Shr
            | Op::RotateLeft
            | Op::RotateRight
            | Op::ByteFlip
            | Op::Comb
            | Op::Perm
            | Op::Mod
            | Op::PercentChange
            | Op::ToHms
            | Op::ToH
            | Op::Conv(_)
    )
}

fn parse_integer_token(token: &str, base: Base) -> Result<i64, RpnError> {
    match base {
        Base::Dec => {
            // Dec: cifre 0-9 con segno - opzionale. Fuori intervallo di i64 -> RpnError::BadNumber.
            if let Ok(n) = token.parse::<i64>() {
                Ok(n)
            } else if looks_like_number(token) {
                Err(RpnError::BadNumber {
                    token: token.to_string(),
                })
            } else {
                Err(RpnError::UnknownToken {
                    token: token.to_string(),
                })
            }
        }
        Base::Hex => {
            // Hex: cifre 0-9A-Fa-f, prefisso 0x/0X opzionale, maiuscole accettate.
            // Fuori intervallo di i64 -> RpnError::BadNumber (non troncare in silenzio).
            let s = token
                .strip_prefix("0x")
                .or_else(|| token.strip_prefix("0X"))
                .unwrap_or(token);

            if s.is_empty() {
                return Err(RpnError::BadNumber {
                    token: token.to_string(),
                });
            }

            if s.chars().all(|c| c.is_ascii_hexdigit()) {
                match u64::from_str_radix(s, 16) {
                    Ok(u) => Ok(u as i64),
                    Err(_) => Err(RpnError::BadNumber {
                        token: token.to_string(),
                    }),
                }
            } else if token.starts_with("0x") || token.starts_with("0X") || looks_like_number(token)
            {
                Err(RpnError::BadNumber {
                    token: token.to_string(),
                })
            } else {
                Err(RpnError::UnknownToken {
                    token: token.to_string(),
                })
            }
        }
        Base::Oct => {
            // Oct: cifre 0-7. Fuori intervallo di i64 -> RpnError::BadNumber.
            if !token.is_empty() && token.chars().all(|c| ('0'..='7').contains(&c)) {
                match u64::from_str_radix(token, 8) {
                    Ok(u) => Ok(u as i64),
                    Err(_) => Err(RpnError::BadNumber {
                        token: token.to_string(),
                    }),
                }
            } else if looks_like_number(token) {
                Err(RpnError::BadNumber {
                    token: token.to_string(),
                })
            } else {
                Err(RpnError::UnknownToken {
                    token: token.to_string(),
                })
            }
        }
        Base::Bin => {
            // Bin: cifre 0-1. Fuori intervallo di i64 -> RpnError::BadNumber.
            if !token.is_empty() && token.chars().all(|c| c == '0' || c == '1') {
                match u64::from_str_radix(token, 2) {
                    Ok(u) => Ok(u as i64),
                    Err(_) => Err(RpnError::BadNumber {
                        token: token.to_string(),
                    }),
                }
            } else if looks_like_number(token) {
                Err(RpnError::BadNumber {
                    token: token.to_string(),
                })
            } else {
                Err(RpnError::UnknownToken {
                    token: token.to_string(),
                })
            }
        }
    }
}

fn factorial(v: f64) -> f64 {
    if !v.is_finite() || v < 0.0 || v.fract() != 0.0 {
        return f64::NAN;
    }
    if v > 170.0 {
        return f64::INFINITY;
    }
    let n = v as u64;
    let mut acc = 1.0_f64;
    for i in 2..=n {
        acc *= i as f64;
    }
    acc
}

fn extract_integer(val: Value, op: Op) -> Result<i64, RpnError> {
    match val {
        Value::Int(i) => Ok(i),
        Value::Real(v) => {
            if !v.is_finite() || v.fract() != 0.0 {
                return Err(RpnError::NotInteger { op });
            }
            if v < (i64::MIN as f64) || v >= 9223372036854775808.0_f64 {
                return Err(RpnError::NotInteger { op });
            }
            Ok(v as i64)
        }
    }
}

fn comb_exact(n: u64, mut k: u64) -> Option<i64> {
    if k > n {
        return None;
    }
    if k > n - k {
        k = n - k;
    }
    if k == 0 {
        return Some(1);
    }
    let mut acc: u128 = 1;
    for i in 1..=k {
        let num = (n - k + i) as u128;
        let den = i as u128;
        match acc.checked_mul(num) {
            Some(prod) => {
                acc = prod / den;
            }
            None => {
                return None;
            }
        }
        if acc > i64::MAX as u128 {
            return None;
        }
    }
    if acc <= i64::MAX as u128 {
        Some(acc as i64)
    } else {
        None
    }
}

fn comb_f64(n: u64, mut k: u64) -> f64 {
    if k > n {
        return f64::NAN;
    }
    if k > n - k {
        k = n - k;
    }
    if k == 0 {
        return 1.0;
    }
    let mut acc = 1.0_f64;
    for i in 1..=k {
        acc = acc * (n - k + i) as f64 / (i as f64);
    }
    acc
}

fn perm_exact(n: u64, k: u64) -> Option<i64> {
    if k > n {
        return None;
    }
    if k == 0 {
        return Some(1);
    }
    let mut acc: u128 = 1;
    for i in 0..k {
        let factor = (n - i) as u128;
        acc = acc.checked_mul(factor)?;
        if acc > i64::MAX as u128 {
            return None;
        }
    }
    Some(acc as i64)
}

fn perm_f64(n: u64, k: u64) -> f64 {
    if k > n {
        return f64::NAN;
    }
    if k == 0 {
        return 1.0;
    }
    let mut acc = 1.0_f64;
    for i in 0..k {
        acc *= (n - i) as f64;
    }
    acc
}

/// Converte un valore decimale in ore/gradi nel formato H.MMSSssss (→HMS).
fn to_hms(d: f64) -> f64 {
    if !d.is_finite() {
        return d;
    }
    let sgn = if d.is_sign_negative() { -1.0 } else { 1.0 };
    let x = d.abs();
    let mut h = x.floor();
    let rem_h = (x - h).max(0.0);
    let tot_m = rem_h * 60.0;
    let mut m = (tot_m + 1e-9).floor();
    let rem_m = (tot_m - m).max(0.0);
    let mut s = rem_m * 60.0;

    if s < 1e-9 {
        s = 0.0;
    } else if s >= 60.0 - 1e-9 {
        s = 0.0;
        m += 1.0;
    }
    if m >= 60.0 {
        m -= 60.0;
        h += 1.0;
    }

    sgn * (h + m / 100.0 + s / 10000.0)
}

/// Converte un valore in formato H.MMSSssss nel corrispondente valore decimale in ore/gradi (→H).
fn to_h(hms: f64) -> f64 {
    if !hms.is_finite() {
        return hms;
    }
    let sgn = if hms.is_sign_negative() { -1.0 } else { 1.0 };
    let x = hms.abs();
    let h = x.floor();
    let frac = (x - h) * 100.0;
    let mut m = (frac + 1e-9).floor();
    let rem_m = (frac - m).max(0.0);
    let mut s = rem_m * 100.0;

    if s < 1e-9 {
        s = 0.0;
    } else if s >= 60.0 - 1e-9 {
        s = 0.0;
        m += 1.0;
    }

    sgn * (h + (m * 60.0 + s) / 3600.0)
}

fn looks_like_number(token: &str) -> bool {
    let s = token.strip_prefix(['+', '-']).unwrap_or(token);
    if s.is_empty() {
        return false;
    }
    if s.starts_with(|c: char| c.is_ascii_digit()) {
        return true;
    }
    if (s.starts_with('.') || s.starts_with(',')) && s.chars().any(|c| c.is_ascii_digit()) {
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn r(n: f64) -> Value {
        Value::Real(n)
    }

    #[test]
    fn test_engine_basic_lifecycle() {
        let mut engine = Engine::new();
        assert_eq!(engine.depth(), 0);
        assert_eq!(engine.top(), None);
        assert_eq!(engine.stack(), &[]);

        engine.push(r(42.0));
        assert_eq!(engine.depth(), 1);
        assert_eq!(engine.top(), Some(r(42.0)));
        assert_eq!(engine.stack(), &[r(42.0)]);

        engine.clear();
        assert_eq!(engine.depth(), 0);
        assert_eq!(engine.top(), None);
        assert_eq!(engine.stack(), &[]);
    }

    #[test]
    fn test_arithmetic_operations() {
        let mut engine = Engine::new();
        let outcomes = engine.eval_line("3 4 +").expect("3 4 + should succeed");
        assert_eq!(engine.stack(), &[r(7.0)]);
        assert_eq!(engine.top(), Some(r(7.0)));
        assert_eq!(
            outcomes,
            vec![
                Outcome::Pushed(r(3.0)),
                Outcome::Pushed(r(4.0)),
                Outcome::Applied {
                    op: Op::Add,
                    top: Some(r(7.0))
                }
            ]
        );

        engine.eval_line("2 -").expect("7 - 2 = 5");
        assert_eq!(engine.stack(), &[r(5.0)]);

        engine.eval_line("3 *").expect("5 * 3 = 15");
        assert_eq!(engine.stack(), &[r(15.0)]);

        engine.eval_line("6 /").expect("15 / 6 = 2.5");
        assert_eq!(engine.stack(), &[r(2.5)]);
    }

    #[test]
    fn test_float_precision_d7() {
        let mut engine = Engine::new();
        engine
            .eval_line("0.1 0.2 +")
            .expect("0.1 0.2 + should succeed");
        assert_eq!(engine.top(), Some(r(0.1 + 0.2)));
        assert_eq!(format!("{}", engine.top().unwrap()), "0.30000000000000004");
    }

    #[test]
    fn test_number_parsing_formats() {
        let mut engine = Engine::new();
        engine
            .eval_line("-0.5 1e3 .5")
            .expect("valid number formats");
        assert_eq!(engine.stack(), &[r(-0.5), r(1000.0), r(0.5)]);
    }

    #[test]
    fn test_stack_operations() {
        let mut engine = Engine::new();
        engine.eval_line("10 20").expect("push 10 20");
        assert_eq!(engine.stack(), &[r(10.0), r(20.0)]);

        let out_dup = engine.apply(Op::Dup).expect("dup");
        assert_eq!(
            out_dup,
            Outcome::Applied {
                op: Op::Dup,
                top: Some(r(20.0))
            }
        );
        assert_eq!(engine.stack(), &[r(10.0), r(20.0), r(20.0)]);

        let out_drop = engine.apply(Op::Drop).expect("drop");
        assert_eq!(
            out_drop,
            Outcome::Applied {
                op: Op::Drop,
                top: Some(r(20.0))
            }
        );
        assert_eq!(engine.stack(), &[r(10.0), r(20.0)]);

        let out_swap = engine.apply(Op::Swap).expect("swap");
        assert_eq!(
            out_swap,
            Outcome::Applied {
                op: Op::Swap,
                top: Some(r(10.0))
            }
        );
        assert_eq!(engine.stack(), &[r(20.0), r(10.0)]);

        // Drop down to empty
        engine.apply(Op::Drop).expect("drop 10");
        let out_last_drop = engine.apply(Op::Drop).expect("drop 20");
        assert_eq!(
            out_last_drop,
            Outcome::Applied {
                op: Op::Drop,
                top: None
            }
        );
        assert_eq!(engine.stack(), &[]);
    }

    #[test]
    fn test_underflow_all_ops() {
        let mut engine = Engine::new();
        // Empty stack: binary ops need 2, found 0
        assert_eq!(
            engine.apply(Op::Add),
            Err(RpnError::StackUnderflow {
                op: Op::Add,
                needed: 2,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Sub),
            Err(RpnError::StackUnderflow {
                op: Op::Sub,
                needed: 2,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Mul),
            Err(RpnError::StackUnderflow {
                op: Op::Mul,
                needed: 2,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Div),
            Err(RpnError::StackUnderflow {
                op: Op::Div,
                needed: 2,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Swap),
            Err(RpnError::StackUnderflow {
                op: Op::Swap,
                needed: 2,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::RollDown),
            Err(RpnError::StackUnderflow {
                op: Op::RollDown,
                needed: 2,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::RollUp),
            Err(RpnError::StackUnderflow {
                op: Op::RollUp,
                needed: 2,
                found: 0
            })
        );
        // Empty stack: unary ops need 1, found 0
        assert_eq!(
            engine.apply(Op::Dup),
            Err(RpnError::StackUnderflow {
                op: Op::Dup,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Drop),
            Err(RpnError::StackUnderflow {
                op: Op::Drop,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Neg),
            Err(RpnError::StackUnderflow {
                op: Op::Neg,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Sqrt),
            Err(RpnError::StackUnderflow {
                op: Op::Sqrt,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Ln),
            Err(RpnError::StackUnderflow {
                op: Op::Ln,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Log10),
            Err(RpnError::StackUnderflow {
                op: Op::Log10,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Exp),
            Err(RpnError::StackUnderflow {
                op: Op::Exp,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Inv),
            Err(RpnError::StackUnderflow {
                op: Op::Inv,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Sin),
            Err(RpnError::StackUnderflow {
                op: Op::Sin,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Cos),
            Err(RpnError::StackUnderflow {
                op: Op::Cos,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Tan),
            Err(RpnError::StackUnderflow {
                op: Op::Tan,
                needed: 1,
                found: 0
            })
        );
        // Nuove unarie (Fase 8b)
        assert_eq!(
            engine.apply(Op::Square),
            Err(RpnError::StackUnderflow {
                op: Op::Square,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Cube),
            Err(RpnError::StackUnderflow {
                op: Op::Cube,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Cbrt),
            Err(RpnError::StackUnderflow {
                op: Op::Cbrt,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Exp10),
            Err(RpnError::StackUnderflow {
                op: Op::Exp10,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Sinh),
            Err(RpnError::StackUnderflow {
                op: Op::Sinh,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Cosh),
            Err(RpnError::StackUnderflow {
                op: Op::Cosh,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Tanh),
            Err(RpnError::StackUnderflow {
                op: Op::Tanh,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Asin),
            Err(RpnError::StackUnderflow {
                op: Op::Asin,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Acos),
            Err(RpnError::StackUnderflow {
                op: Op::Acos,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Atan),
            Err(RpnError::StackUnderflow {
                op: Op::Atan,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Asinh),
            Err(RpnError::StackUnderflow {
                op: Op::Asinh,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Acosh),
            Err(RpnError::StackUnderflow {
                op: Op::Acosh,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Atanh),
            Err(RpnError::StackUnderflow {
                op: Op::Atanh,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Factorial),
            Err(RpnError::StackUnderflow {
                op: Op::Factorial,
                needed: 1,
                found: 0
            })
        );
        // Nuove binarie (Fase 8b) a stack vuoto
        assert_eq!(
            engine.apply(Op::Pow),
            Err(RpnError::StackUnderflow {
                op: Op::Pow,
                needed: 2,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::NthRoot),
            Err(RpnError::StackUnderflow {
                op: Op::NthRoot,
                needed: 2,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Ee),
            Err(RpnError::StackUnderflow {
                op: Op::Ee,
                needed: 2,
                found: 0
            })
        );
        // Operazioni bit a bit (Fase 8d) a stack vuoto
        assert_eq!(
            engine.apply(Op::BitNot),
            Err(RpnError::StackUnderflow {
                op: Op::BitNot,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::ByteFlip),
            Err(RpnError::StackUnderflow {
                op: Op::ByteFlip,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::BitAnd),
            Err(RpnError::StackUnderflow {
                op: Op::BitAnd,
                needed: 2,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::BitOr),
            Err(RpnError::StackUnderflow {
                op: Op::BitOr,
                needed: 2,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::BitXor),
            Err(RpnError::StackUnderflow {
                op: Op::BitXor,
                needed: 2,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Shl),
            Err(RpnError::StackUnderflow {
                op: Op::Shl,
                needed: 2,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Shr),
            Err(RpnError::StackUnderflow {
                op: Op::Shr,
                needed: 2,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::RotateLeft),
            Err(RpnError::StackUnderflow {
                op: Op::RotateLeft,
                needed: 2,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::RotateRight),
            Err(RpnError::StackUnderflow {
                op: Op::RotateRight,
                needed: 2,
                found: 0
            })
        );
        // Nuove operazioni calcolo combinatorio, modulo e dpct (Fase 8q) a stack vuoto
        assert_eq!(
            engine.apply(Op::Comb),
            Err(RpnError::StackUnderflow {
                op: Op::Comb,
                needed: 2,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Perm),
            Err(RpnError::StackUnderflow {
                op: Op::Perm,
                needed: 2,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Mod),
            Err(RpnError::StackUnderflow {
                op: Op::Mod,
                needed: 2,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::PercentChange),
            Err(RpnError::StackUnderflow {
                op: Op::PercentChange,
                needed: 2,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::Percent),
            Err(RpnError::StackUnderflow {
                op: Op::Percent,
                needed: 2,
                found: 0
            })
        );
        // Conversioni gradi/ore ↔ minuti/secondi (Fase 8t) a stack vuoto
        assert_eq!(
            engine.apply(Op::ToHms),
            Err(RpnError::StackUnderflow {
                op: Op::ToHms,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.apply(Op::ToH),
            Err(RpnError::StackUnderflow {
                op: Op::ToH,
                needed: 1,
                found: 0
            })
        );

        // 1 element: binary ops and rotations need 2, found 1
        engine.push(r(99.0));
        assert_eq!(
            engine.apply(Op::Add),
            Err(RpnError::StackUnderflow {
                op: Op::Add,
                needed: 2,
                found: 1
            })
        );
        assert_eq!(
            engine.apply(Op::Sub),
            Err(RpnError::StackUnderflow {
                op: Op::Sub,
                needed: 2,
                found: 1
            })
        );
        assert_eq!(
            engine.apply(Op::Mul),
            Err(RpnError::StackUnderflow {
                op: Op::Mul,
                needed: 2,
                found: 1
            })
        );
        assert_eq!(
            engine.apply(Op::Div),
            Err(RpnError::StackUnderflow {
                op: Op::Div,
                needed: 2,
                found: 1
            })
        );
        assert_eq!(
            engine.apply(Op::Pow),
            Err(RpnError::StackUnderflow {
                op: Op::Pow,
                needed: 2,
                found: 1
            })
        );
        assert_eq!(
            engine.apply(Op::NthRoot),
            Err(RpnError::StackUnderflow {
                op: Op::NthRoot,
                needed: 2,
                found: 1
            })
        );
        assert_eq!(
            engine.apply(Op::Ee),
            Err(RpnError::StackUnderflow {
                op: Op::Ee,
                needed: 2,
                found: 1
            })
        );
        assert_eq!(
            engine.apply(Op::BitAnd),
            Err(RpnError::StackUnderflow {
                op: Op::BitAnd,
                needed: 2,
                found: 1
            })
        );
        assert_eq!(
            engine.apply(Op::BitOr),
            Err(RpnError::StackUnderflow {
                op: Op::BitOr,
                needed: 2,
                found: 1
            })
        );
        assert_eq!(
            engine.apply(Op::BitXor),
            Err(RpnError::StackUnderflow {
                op: Op::BitXor,
                needed: 2,
                found: 1
            })
        );
        assert_eq!(
            engine.apply(Op::Shl),
            Err(RpnError::StackUnderflow {
                op: Op::Shl,
                needed: 2,
                found: 1
            })
        );
        assert_eq!(
            engine.apply(Op::Shr),
            Err(RpnError::StackUnderflow {
                op: Op::Shr,
                needed: 2,
                found: 1
            })
        );
        assert_eq!(
            engine.apply(Op::RotateLeft),
            Err(RpnError::StackUnderflow {
                op: Op::RotateLeft,
                needed: 2,
                found: 1
            })
        );
        assert_eq!(
            engine.apply(Op::RotateRight),
            Err(RpnError::StackUnderflow {
                op: Op::RotateRight,
                needed: 2,
                found: 1
            })
        );
        // Nuove operazioni calcolo combinatorio, modulo e dpct (Fase 8q) a 1 elemento
        assert_eq!(
            engine.apply(Op::Comb),
            Err(RpnError::StackUnderflow {
                op: Op::Comb,
                needed: 2,
                found: 1
            })
        );
        assert_eq!(
            engine.apply(Op::Perm),
            Err(RpnError::StackUnderflow {
                op: Op::Perm,
                needed: 2,
                found: 1
            })
        );
        assert_eq!(
            engine.apply(Op::Mod),
            Err(RpnError::StackUnderflow {
                op: Op::Mod,
                needed: 2,
                found: 1
            })
        );
        assert_eq!(
            engine.apply(Op::PercentChange),
            Err(RpnError::StackUnderflow {
                op: Op::PercentChange,
                needed: 2,
                found: 1
            })
        );
        assert_eq!(
            engine.apply(Op::Percent),
            Err(RpnError::StackUnderflow {
                op: Op::Percent,
                needed: 2,
                found: 1
            })
        );
        assert_eq!(
            engine.apply(Op::Swap),
            Err(RpnError::StackUnderflow {
                op: Op::Swap,
                needed: 2,
                found: 1
            })
        );
        assert_eq!(
            engine.apply(Op::RollDown),
            Err(RpnError::StackUnderflow {
                op: Op::RollDown,
                needed: 2,
                found: 1
            })
        );
        assert_eq!(
            engine.apply(Op::RollUp),
            Err(RpnError::StackUnderflow {
                op: Op::RollUp,
                needed: 2,
                found: 1
            })
        );
    }

    #[test]
    fn test_division_by_zero() {
        let mut engine = Engine::new();
        assert_eq!(engine.eval_line("4 0 /"), Err(RpnError::DivisionByZero));

        // 0.0 / 0.0 must be DivisionByZero, not NaN
        let mut engine_zero = Engine::new();
        assert_eq!(
            engine_zero.eval_line("0 0 /"),
            Err(RpnError::DivisionByZero)
        );

        // Negative zero
        let mut engine_neg_zero = Engine::new();
        assert_eq!(
            engine_neg_zero.eval_line("5 -0.0 /"),
            Err(RpnError::DivisionByZero)
        );
    }

    #[test]
    fn test_bad_number_vs_unknown_token() {
        let mut engine = Engine::new();
        assert_eq!(
            engine.eval_line("1,5"),
            Err(RpnError::BadNumber {
                token: "1,5".to_string()
            })
        );
        assert_eq!(
            engine.eval_line("3..2"),
            Err(RpnError::BadNumber {
                token: "3..2".to_string()
            })
        );
        assert_eq!(
            engine.eval_line(",5"),
            Err(RpnError::BadNumber {
                token: ",5".to_string()
            })
        );

        assert_eq!(
            engine.eval_line("foo"),
            Err(RpnError::UnknownToken {
                token: "foo".to_string()
            })
        );
        assert_eq!(
            engine.eval_line("bar"),
            Err(RpnError::UnknownToken {
                token: "bar".to_string()
            })
        );
    }

    #[test]
    fn test_eval_line_is_transactional() {
        let mut engine = Engine::new();
        engine.push(r(10.0));
        engine.push(r(20.0));

        // Failing due to unknown token mid-line
        let res1 = engine.eval_line("3 4 foo 5 +");
        assert_eq!(
            res1,
            Err(RpnError::UnknownToken {
                token: "foo".to_string()
            })
        );
        assert_eq!(engine.stack(), &[r(10.0), r(20.0)]);

        // Failing due to bad number mid-line
        let res2 = engine.eval_line("3 4 1,5 +");
        assert_eq!(
            res2,
            Err(RpnError::BadNumber {
                token: "1,5".to_string()
            })
        );
        assert_eq!(engine.stack(), &[r(10.0), r(20.0)]);

        // Failing due to division by zero mid-line
        let res3 = engine.eval_line("100 0 /");
        assert_eq!(res3, Err(RpnError::DivisionByZero));
        assert_eq!(engine.stack(), &[r(10.0), r(20.0)]);

        // Failing due to stack underflow mid-line
        let res4 = engine.eval_line("+ + +");
        assert_eq!(
            res4,
            Err(RpnError::StackUnderflow {
                op: Op::Add,
                needed: 2,
                found: 1
            })
        );
        assert_eq!(engine.stack(), &[r(10.0), r(20.0)]);
    }

    #[test]
    fn test_empty_and_whitespace_line() {
        let mut engine = Engine::new();
        engine.push(r(7.0));

        let res_empty = engine.eval_line("").expect("empty line is ok");
        assert_eq!(res_empty, vec![]);
        assert_eq!(engine.stack(), &[r(7.0)]);

        let res_spaces = engine.eval_line("   \t  \n  ").expect("whitespace is ok");
        assert_eq!(res_spaces, vec![]);
        assert_eq!(engine.stack(), &[r(7.0)]);
    }

    #[test]
    fn test_case_insensitive_eval_line() {
        let mut engine = Engine::new();
        engine.eval_line("5 DUP *").expect("case-insensitive DUP");
        assert_eq!(engine.top(), Some(r(25.0)));

        engine.eval_line("10 SWAP").expect("swap");
        assert_eq!(engine.stack(), &[r(10.0), r(25.0)]);

        engine.eval_line("DROP").expect("drop");
        assert_eq!(engine.stack(), &[r(10.0)]);
    }

    #[test]
    fn test_non_finite_tokens_are_rejected() {
        let non_finite_tokens = ["inf", "-inf", "nan", "infinity", "INF", "+inf", "1e999"];
        for token in non_finite_tokens {
            let mut engine = Engine::new();
            let err = engine.eval_line(token).unwrap_err();
            assert_eq!(
                err,
                RpnError::BadNumber {
                    token: token.to_string()
                },
                "Token non finito '{}' avrebbe dovuto produrre BadNumber",
                token
            );
            // Assicura anche che lo stack sia rimasto intatto
            assert_eq!(engine.depth(), 0);
        }
    }

    #[test]
    fn test_non_finite_results_are_allowed() {
        let mut engine = Engine::new();
        let outcomes = engine
            .eval_line("1e308 1e308 *")
            .expect("1e308 1e308 * deve essere consentito");
        let top = engine
            .top()
            .expect("risultato presente sullo stack")
            .as_f64();
        assert!(!top.is_finite());
        assert!(top.is_infinite() && top.is_sign_positive());
        assert_eq!(
            outcomes,
            vec![
                Outcome::Pushed(r(1e308)),
                Outcome::Pushed(r(1e308)),
                Outcome::Applied {
                    op: Op::Mul,
                    top: Some(r(f64::INFINITY))
                }
            ]
        );
    }

    #[test]
    fn test_neg_and_percent_operations() {
        let mut engine = Engine::new();
        let outcomes_neg = engine.eval_line("5 neg").expect("5 neg");
        assert_eq!(engine.stack(), &[r(-5.0)]);
        assert_eq!(engine.top(), Some(r(-5.0)));
        assert_eq!(
            outcomes_neg,
            vec![
                Outcome::Pushed(r(5.0)),
                Outcome::Applied {
                    op: Op::Neg,
                    top: Some(r(-5.0))
                }
            ]
        );

        engine.clear();
        let outcomes_pct = engine.eval_line("50 10 %").expect("50 10 %");
        assert_eq!(engine.stack(), &[r(50.0), r(5.0)]);
        assert_eq!(engine.top(), Some(r(5.0)));
        assert_eq!(
            outcomes_pct,
            vec![
                Outcome::Pushed(r(50.0)),
                Outcome::Pushed(r(10.0)),
                Outcome::Applied {
                    op: Op::Percent,
                    top: Some(r(5.0))
                }
            ]
        );

        // Case-insensitivity in eval_line
        engine.clear();
        engine.eval_line("10 NEG").expect("10 NEG");
        assert_eq!(engine.stack(), &[r(-10.0)]);
    }

    #[test]
    fn test_roll_down_and_roll_up_five_elements() {
        // Esempi dal prompt con 5 elementi
        let mut engine_rd = Engine::new();
        let outcomes_rd = engine_rd.eval_line("1 2 3 4 5 rd").expect("1 2 3 4 5 rd");
        assert_eq!(engine_rd.stack(), &[r(1.0), r(5.0), r(2.0), r(3.0), r(4.0)]);
        assert_eq!(engine_rd.top(), Some(r(4.0)));
        assert_eq!(
            outcomes_rd.last(),
            Some(&Outcome::Applied {
                op: Op::RollDown,
                top: Some(r(4.0))
            })
        );

        let mut engine_ru = Engine::new();
        let outcomes_ru = engine_ru.eval_line("1 2 3 4 5 ru").expect("1 2 3 4 5 ru");
        assert_eq!(engine_ru.stack(), &[r(1.0), r(3.0), r(4.0), r(5.0), r(2.0)]);
        assert_eq!(engine_ru.top(), Some(r(2.0)));
        assert_eq!(
            outcomes_ru.last(),
            Some(&Outcome::Applied {
                op: Op::RollUp,
                top: Some(r(2.0))
            })
        );

        // Case-insensitivity in eval_line
        let mut engine_ci = Engine::new();
        engine_ci.eval_line("1 2 3 4 5 RD").expect("RD uppercase");
        assert_eq!(engine_ci.stack(), &[r(1.0), r(5.0), r(2.0), r(3.0), r(4.0)]);
        let mut engine_ci2 = Engine::new();
        engine_ci2.eval_line("1 2 3 4 5 RU").expect("RU uppercase");
        assert_eq!(
            engine_ci2.stack(),
            &[r(1.0), r(3.0), r(4.0), r(5.0), r(2.0)]
        );
    }

    #[test]
    fn test_rotations_with_2_3_4_elements() {
        // 2 elementi: sia rd che ru scambiano i 2 elementi
        let mut engine2_rd = Engine::new();
        engine2_rd.eval_line("1 2 rd").expect("1 2 rd");
        assert_eq!(engine2_rd.stack(), &[r(2.0), r(1.0)]);

        let mut engine2_ru = Engine::new();
        engine2_ru.eval_line("1 2 ru").expect("1 2 ru");
        assert_eq!(engine2_ru.stack(), &[r(2.0), r(1.0)]);

        // 3 elementi: rd porta la cima (3) in fondo al gruppo [1, 2, 3] -> [3, 1, 2]
        let mut engine3_rd = Engine::new();
        engine3_rd.eval_line("1 2 3 rd").expect("1 2 3 rd");
        assert_eq!(engine3_rd.stack(), &[r(3.0), r(1.0), r(2.0)]);

        // 3 elementi: ru porta la base del gruppo (1) in cima [1, 2, 3] -> [2, 3, 1]
        let mut engine3_ru = Engine::new();
        engine3_ru.eval_line("1 2 3 ru").expect("1 2 3 ru");
        assert_eq!(engine3_ru.stack(), &[r(2.0), r(3.0), r(1.0)]);

        // 4 elementi: rd porta la cima (4) in fondo [1, 2, 3, 4] -> [4, 1, 2, 3]
        let mut engine4_rd = Engine::new();
        engine4_rd.eval_line("1 2 3 4 rd").expect("1 2 3 4 rd");
        assert_eq!(engine4_rd.stack(), &[r(4.0), r(1.0), r(2.0), r(3.0)]);

        // 4 elementi: ru porta la base (1) in cima [1, 2, 3, 4] -> [2, 3, 4, 1]
        let mut engine4_ru = Engine::new();
        engine4_ru.eval_line("1 2 3 4 ru").expect("1 2 3 4 ru");
        assert_eq!(engine4_ru.stack(), &[r(2.0), r(3.0), r(4.0), r(1.0)]);
    }

    #[test]
    fn test_rotations_preserve_elements_below_top_4() {
        // Con 5 elementi, il primo resta fermo
        let mut engine5 = Engine::new();
        engine5.eval_line("10 1 2 3 4 rd").expect("5 elements rd");
        assert_eq!(engine5.stack(), &[r(10.0), r(4.0), r(1.0), r(2.0), r(3.0)]);

        // Con 6 elementi, il 5° e 6° da cima (indici 0 e 1) restano fermi
        let mut engine6_rd = Engine::new();
        engine6_rd
            .eval_line("100 200 1 2 3 4 rd")
            .expect("6 elements rd");
        assert_eq!(
            engine6_rd.stack(),
            &[r(100.0), r(200.0), r(4.0), r(1.0), r(2.0), r(3.0)]
        );

        let mut engine6_ru = Engine::new();
        engine6_ru
            .eval_line("100 200 1 2 3 4 ru")
            .expect("6 elements ru");
        assert_eq!(
            engine6_ru.stack(),
            &[r(100.0), r(200.0), r(2.0), r(3.0), r(4.0), r(1.0)]
        );

        // Con 7 elementi
        let mut engine7 = Engine::new();
        engine7
            .eval_line("10 20 30 1 2 3 4 rd")
            .expect("7 elements rd");
        assert_eq!(
            engine7.stack(),
            &[r(10.0), r(20.0), r(30.0), r(4.0), r(1.0), r(2.0), r(3.0)]
        );
    }

    #[test]
    fn test_underflow_new_ops_eval_line() {
        let mut engine = Engine::new();
        assert_eq!(
            engine.eval_line("neg"),
            Err(RpnError::StackUnderflow {
                op: Op::Neg,
                needed: 1,
                found: 0
            })
        );
        assert_eq!(
            engine.eval_line("%"),
            Err(RpnError::StackUnderflow {
                op: Op::Percent,
                needed: 2,
                found: 0
            })
        );
        assert_eq!(
            engine.eval_line("rd"),
            Err(RpnError::StackUnderflow {
                op: Op::RollDown,
                needed: 2,
                found: 0
            })
        );
        assert_eq!(
            engine.eval_line("ru"),
            Err(RpnError::StackUnderflow {
                op: Op::RollUp,
                needed: 2,
                found: 0
            })
        );

        // 1 elemento per %, rd e ru
        assert_eq!(
            engine.eval_line("1 %"),
            Err(RpnError::StackUnderflow {
                op: Op::Percent,
                needed: 2,
                found: 1
            })
        );
        assert_eq!(
            engine.eval_line("1 rd"),
            Err(RpnError::StackUnderflow {
                op: Op::RollDown,
                needed: 2,
                found: 1
            })
        );
        assert_eq!(
            engine.eval_line("1 ru"),
            Err(RpnError::StackUnderflow {
                op: Op::RollUp,
                needed: 2,
                found: 1
            })
        );
        // Lo stack deve essere rimasto inalterato dopo l'errore (transazionalità D5)
        assert_eq!(engine.depth(), 0);
    }

    #[test]
    fn test_percent_non_finite_results_allowed() {
        let mut engine = Engine::new();
        let outcomes = engine
            .eval_line("1e308 1e308 * 100 %")
            .expect("1e308 1e308 * 100 % deve essere consentito");
        let top = engine
            .top()
            .expect("risultato presente sullo stack")
            .as_f64();
        assert!(!top.is_finite());
        assert!(top.is_infinite() && top.is_sign_positive());
        assert_eq!(
            outcomes,
            vec![
                Outcome::Pushed(r(1e308)),
                Outcome::Pushed(r(1e308)),
                Outcome::Applied {
                    op: Op::Mul,
                    top: Some(r(f64::INFINITY))
                },
                Outcome::Pushed(r(100.0)),
                Outcome::Applied {
                    op: Op::Percent,
                    top: Some(r(f64::INFINITY))
                }
            ]
        );
    }

    #[test]
    fn test_undo_empty_history() {
        let mut engine = Engine::new();
        assert!(!engine.can_undo());
        assert_eq!(engine.undo_depth(), 0);
        assert!(!engine.undo());
        assert_eq!(engine.stack(), &[]);
        assert_eq!(engine.undo_depth(), 0);
    }

    #[test]
    fn test_undo_pushed_number() {
        let mut engine = Engine::new();
        engine.push(r(10.0));
        engine.push(r(20.0));
        assert_eq!(engine.stack(), &[r(10.0), r(20.0)]);
        assert_eq!(engine.undo_depth(), 2);
        assert!(engine.can_undo());

        // Un numero impilato: undo riporta lo stack esattamente com'era
        assert!(engine.undo());
        assert_eq!(engine.stack(), &[r(10.0)]);
        assert_eq!(engine.undo_depth(), 1);

        assert!(engine.undo());
        assert_eq!(engine.stack(), &[]);
        assert_eq!(engine.undo_depth(), 0);
        assert!(!engine.can_undo());

        // Ulteriore undo su storia vuota
        assert!(!engine.undo());
        assert_eq!(engine.stack(), &[]);
    }

    #[test]
    fn test_undo_arithmetic_and_stack_operations() {
        // Test di tutte le operazioni: + - * / dup swap drop neg % rd ru
        let ops_tests: &[(&str, &[f64], &[f64])] = &[
            ("+", &[1.0, 2.0], &[3.0]),
            ("-", &[5.0, 2.0], &[3.0]),
            ("*", &[4.0, 3.0], &[12.0]),
            ("/", &[10.0, 2.0], &[5.0]),
            ("dup", &[7.0], &[7.0, 7.0]),
            ("swap", &[1.0, 2.0], &[2.0, 1.0]),
            ("drop", &[1.0, 2.0], &[1.0]),
            ("neg", &[5.0], &[-5.0]),
            ("%", &[50.0, 10.0], &[50.0, 5.0]),
            ("rd", &[1.0, 2.0, 3.0, 4.0], &[4.0, 1.0, 2.0, 3.0]),
            ("ru", &[1.0, 2.0, 3.0, 4.0], &[2.0, 3.0, 4.0, 1.0]),
        ];

        for (token, initial_stack, expected_after) in ops_tests {
            let mut engine = Engine::new();
            for val in *initial_stack {
                engine.push(r(*val));
            }
            let initial_depth = engine.undo_depth();
            let op = Op::from_token(token).expect("valid op token");
            let _ = engine.apply(op).expect("op should succeed");
            let actual: Vec<f64> = engine.stack().iter().map(Value::as_f64).collect();
            assert_eq!(&actual, *expected_after, "Failed for op {}", token);
            assert_eq!(engine.undo_depth(), initial_depth + 1);

            // Undo dell'operazione: riporta lo stack esattamente com'era
            assert!(engine.undo(), "undo should succeed for {}", token);
            let restored: Vec<f64> = engine.stack().iter().map(Value::as_f64).collect();
            assert_eq!(&restored, *initial_stack, "Undo failed for op {}", token);
            assert_eq!(engine.undo_depth(), initial_depth);
        }
    }

    #[test]
    fn test_undo_multiple_steps_in_line() {
        // Valutazione riga per riga con più passi
        // Caso A: 3 token "1 2 +" -> 3 passi, 3 undo riportano allo stack vuoto
        let mut engine_a = Engine::new();
        engine_a.eval_line("1 2 +").expect("eval line 1 2 +");
        assert_eq!(engine_a.stack(), &[r(3.0)]);
        assert_eq!(engine_a.undo_depth(), 3);
        assert!(engine_a.undo());
        assert_eq!(engine_a.stack(), &[r(1.0), r(2.0)]);
        assert!(engine_a.undo());
        assert_eq!(engine_a.stack(), &[r(1.0)]);
        assert!(engine_a.undo());
        assert_eq!(engine_a.stack(), &[]);
        assert_eq!(engine_a.undo_depth(), 0);

        // Caso B: "1 2 3 + +" -> 5 token (3 numeri, 2 operazioni)
        let mut engine_b = Engine::new();
        engine_b
            .eval_line("1 2 3 + +")
            .expect("eval line 1 2 3 + +");
        assert_eq!(engine_b.stack(), &[r(6.0)]);
        assert_eq!(engine_b.undo_depth(), 5);
        // Primo undo: annulla il secondo '+'
        assert!(engine_b.undo());
        assert_eq!(engine_b.stack(), &[r(1.0), r(5.0)]);
        // Secondo undo: annulla il primo '+'
        assert!(engine_b.undo());
        assert_eq!(engine_b.stack(), &[r(1.0), r(2.0), r(3.0)]);
        // Terzo undo: annulla il push di 3
        assert!(engine_b.undo());
        assert_eq!(engine_b.stack(), &[r(1.0), r(2.0)]);
        // Quarto undo: annulla il push di 2
        assert!(engine_b.undo());
        assert_eq!(engine_b.stack(), &[r(1.0)]);
        // Quinto undo: annulla il push di 1 -> stack vuoto
        assert!(engine_b.undo());
        assert_eq!(engine_b.stack(), &[]);
        assert_eq!(engine_b.undo_depth(), 0);
    }

    #[test]
    fn test_undo_transactional_eval_line() {
        let mut engine = Engine::new();
        engine.eval_line("10 20").expect("setup");
        let initial_depth = engine.undo_depth();
        assert_eq!(initial_depth, 2);

        // Riga che fallisce a metà per token sconosciuto: né lo stack né undo_depth cambiano
        let res = engine.eval_line("1 2 foo");
        assert!(res.is_err());
        assert_eq!(engine.stack(), &[r(10.0), r(20.0)]);
        assert_eq!(engine.undo_depth(), initial_depth);

        // Riga che fallisce per divisione per zero: né lo stack né undo_depth cambiano
        let res2 = engine.eval_line("5 0 /");
        assert!(res2.is_err());
        assert_eq!(engine.stack(), &[r(10.0), r(20.0)]);
        assert_eq!(engine.undo_depth(), initial_depth);

        // Riga che fallisce per numero invalido: né lo stack né undo_depth cambiano
        let res3 = engine.eval_line("1,5");
        assert!(res3.is_err());
        assert_eq!(engine.stack(), &[r(10.0), r(20.0)]);
        assert_eq!(engine.undo_depth(), initial_depth);

        // Riga che fallisce per underflow: né lo stack né undo_depth cambiano
        let res4 = engine.eval_line("+ +");
        assert!(res4.is_err());
        assert_eq!(engine.stack(), &[r(10.0), r(20.0)]);
        assert_eq!(engine.undo_depth(), initial_depth);
    }

    #[test]
    fn test_undo_clear() {
        // clear() da eval_line: 1 2 clear -> stack vuoto, poi undo -> [1, 2]
        let mut engine = Engine::new();
        engine.eval_line("1 2 clear").expect("1 2 clear");
        assert_eq!(engine.stack(), &[]);
        assert_eq!(engine.undo_depth(), 3);

        assert!(engine.undo());
        assert_eq!(engine.stack(), &[r(1.0), r(2.0)]);
        assert_eq!(engine.undo_depth(), 2);

        // clear() invocato direttamente come metodo su Engine
        let mut engine_method = Engine::new();
        engine_method.push(r(1.0));
        engine_method.push(r(2.0));
        assert_eq!(engine_method.stack(), &[r(1.0), r(2.0)]);
        engine_method.clear();
        assert_eq!(engine_method.stack(), &[]);
        assert!(engine_method.undo());
        assert_eq!(engine_method.stack(), &[r(1.0), r(2.0)]);
    }

    #[test]
    fn test_undo_max_depth_100_limit() {
        let mut engine = Engine::new();
        // Eseguiamo 150 azioni (push da 1 a 150)
        for i in 1..=150 {
            engine.push(r(i as f64));
        }
        assert_eq!(engine.undo_depth(), MAX_UNDO_DEPTH);
        assert_eq!(engine.undo_depth(), 100);

        // Lo stack attuale ha 150 elementi
        assert_eq!(engine.depth(), 150);
        assert_eq!(engine.top(), Some(r(150.0)));

        // 100 undo devono riportare esattamente allo stato dopo 50 azioni (stack con elementi da 1 a 50)
        for expected_val in (51..=150).rev() {
            assert_eq!(engine.top(), Some(r(expected_val as f64)));
            assert!(engine.undo());
        }

        assert_eq!(engine.undo_depth(), 0);
        assert!(!engine.can_undo());
        assert_eq!(engine.depth(), 50);
        assert_eq!(engine.top(), Some(r(50.0)));

        // Un 101-esimo undo non fa nulla e ritorna false
        assert!(!engine.undo());
        assert_eq!(engine.depth(), 50);
        assert_eq!(engine.top(), Some(r(50.0)));
    }

    #[test]
    fn test_eval_line_empty_does_not_create_steps() {
        let mut engine = Engine::new();
        engine.push(r(42.0));
        let depth_before = engine.undo_depth();

        engine.eval_line("").expect("empty line");
        assert_eq!(engine.undo_depth(), depth_before);

        engine.eval_line("   \t  \n ").expect("whitespace line");
        assert_eq!(engine.undo_depth(), depth_before);
    }

    #[test]
    fn test_scientific_exact_values() {
        let mut engine = Engine::new();
        engine.eval_line("9 sqrt").expect("9 sqrt");
        assert_eq!(engine.top(), Some(r(3.0)));

        engine.clear();
        engine.eval_line("1 ln").expect("1 ln");
        assert_eq!(engine.top(), Some(r(0.0)));

        engine.clear();
        engine.eval_line("100 log").expect("100 log");
        assert_eq!(engine.top(), Some(r(2.0)));

        engine.clear();
        engine.eval_line("0 exp").expect("0 exp");
        assert_eq!(engine.top(), Some(r(1.0)));

        engine.clear();
        engine.eval_line("4 inv").expect("4 inv");
        assert_eq!(engine.top(), Some(r(0.25)));

        engine.clear();
        engine.eval_line("0 sin").expect("0 sin");
        assert_eq!(engine.top(), Some(r(0.0)));

        engine.clear();
        engine.eval_line("0 cos").expect("0 cos");
        assert_eq!(engine.top(), Some(r(1.0)));

        engine.clear();
        engine.eval_line("0 tan").expect("0 tan");
        assert_eq!(engine.top(), Some(r(0.0)));
    }

    #[test]
    fn test_scientific_approx_values() {
        let tol = 1e-6;

        let mut engine = Engine::new();
        engine.eval_line("2 sqrt").expect("2 sqrt");
        let val = engine.top().expect("top").as_f64();
        assert!((val - std::f64::consts::SQRT_2).abs() < tol);

        engine.clear();
        engine.eval_line("pi").expect("pi");
        let val = engine.top().expect("top").as_f64();
        assert!((val - std::f64::consts::PI).abs() < tol);

        engine.clear();
        engine.eval_line("e").expect("e");
        let val = engine.top().expect("top").as_f64();
        assert!((val - std::f64::consts::E).abs() < tol);

        engine.clear();
        engine.eval_line("pi 2 / sin").expect("pi 2 / sin");
        let val = engine.top().expect("top").as_f64();
        assert!((val - 1.0).abs() < tol);
    }

    #[test]
    fn test_scientific_domains_ieee() {
        // -1 sqrt -> NaN
        let mut engine = Engine::new();
        engine.eval_line("-1 sqrt").expect("-1 sqrt");
        let top = engine.top().expect("top").as_f64();
        assert!(top.is_nan());

        // 0 ln -> -inf
        engine.clear();
        engine.eval_line("0 ln").expect("0 ln");
        let top = engine.top().expect("top").as_f64();
        assert!(top.is_infinite() && top.is_sign_negative());

        // -1 ln -> NaN
        engine.clear();
        engine.eval_line("-1 ln").expect("-1 ln");
        let top = engine.top().expect("top").as_f64();
        assert!(top.is_nan());

        // 0 log -> -inf
        engine.clear();
        engine.eval_line("0 log").expect("0 log");
        let top = engine.top().expect("top").as_f64();
        assert!(top.is_infinite() && top.is_sign_negative());

        // -1 log -> NaN
        engine.clear();
        engine.eval_line("-1 log").expect("-1 log");
        let top = engine.top().expect("top").as_f64();
        assert!(top.is_nan());

        // 1000 exp -> +inf
        engine.clear();
        engine.eval_line("1000 exp").expect("1000 exp");
        let top = engine.top().expect("top").as_f64();
        assert!(top.is_infinite() && top.is_sign_positive());

        // 0.5 acosh -> NaN (fuori dominio x >= 1)
        engine.clear();
        engine.eval_line("0.5 acosh").expect("0.5 acosh");
        let top = engine.top().expect("top").as_f64();
        assert!(top.is_nan());

        // 2 atanh -> NaN (fuori dominio |x| < 1)
        engine.clear();
        engine.eval_line("2 atanh").expect("2 atanh");
        let top = engine.top().expect("top").as_f64();
        assert!(top.is_nan());

        // 1 atanh -> +inf
        engine.clear();
        engine.eval_line("1 atanh").expect("1 atanh");
        let top = engine.top().expect("top").as_f64();
        assert!(top.is_infinite() && top.is_sign_positive());

        // -1 atanh -> -inf
        engine.clear();
        engine.eval_line("-1 atanh").expect("-1 atanh");
        let top = engine.top().expect("top").as_f64();
        assert!(top.is_infinite() && top.is_sign_negative());

        // 0 inv -> DivisionByZero
        engine.clear();
        let err = engine.eval_line("0 inv").unwrap_err();
        assert_eq!(err, RpnError::DivisionByZero);

        // -0.0 inv -> DivisionByZero
        engine.clear();
        let err = engine.eval_line("-0.0 inv").unwrap_err();
        assert_eq!(err, RpnError::DivisionByZero);
    }

    #[test]
    fn test_scientific_constants_empty_stack() {
        let mut engine = Engine::new();
        assert_eq!(engine.depth(), 0);

        let outcomes = engine.eval_line("pi").expect("pi su stack vuoto");
        assert_eq!(engine.depth(), 1);
        assert_eq!(engine.top(), Some(r(std::f64::consts::PI)));
        assert_eq!(
            outcomes,
            vec![Outcome::Applied {
                op: Op::Pi,
                top: Some(r(std::f64::consts::PI)),
            }]
        );

        engine.clear();
        let outcomes = engine.eval_line("e").expect("e su stack vuoto");
        assert_eq!(engine.depth(), 1);
        assert_eq!(engine.top(), Some(r(std::f64::consts::E)));
        assert_eq!(
            outcomes,
            vec![Outcome::Applied {
                op: Op::E,
                top: Some(r(std::f64::consts::E)),
            }]
        );
    }

    #[test]
    fn test_scientific_underflow_eval_line() {
        let unary_ops = [
            "sqrt", "ln", "log", "exp", "inv", "sin", "cos", "tan", "sq", "cube", "cbrt", "exp10",
            "sinh", "cosh", "tanh", "asin", "acos", "atan", "fact", "!",
        ];
        for op_token in unary_ops {
            let mut engine = Engine::new();
            let op = Op::from_token(op_token).expect("valid op token");
            let err = engine.eval_line(op_token).unwrap_err();
            assert_eq!(
                err,
                RpnError::StackUnderflow {
                    op,
                    needed: 1,
                    found: 0,
                },
                "op {} su stack vuoto deve dare StackUnderflow(needed: 1, found: 0)",
                op_token
            );
            assert_eq!(engine.depth(), 0);
        }

        let binary_ops = ["pow", "^", "yroot", "ee"];
        for op_token in binary_ops {
            let mut engine = Engine::new();
            let op = Op::from_token(op_token).expect("valid op token");
            let err = engine.eval_line(op_token).unwrap_err();
            assert_eq!(
                err,
                RpnError::StackUnderflow {
                    op,
                    needed: 2,
                    found: 0,
                },
                "op {} su stack vuoto deve dare StackUnderflow(needed: 2, found: 0)",
                op_token
            );
            assert_eq!(engine.depth(), 0);
        }
    }

    #[test]
    fn test_scientific_undo() {
        let mut engine = Engine::new();

        // 9 sqrt poi undo
        engine.eval_line("9 sqrt").expect("9 sqrt");
        assert_eq!(engine.top(), Some(r(3.0)));
        assert_eq!(engine.undo_depth(), 2); // 9 (pushed), sqrt (applied)

        assert!(engine.undo());
        assert_eq!(engine.top(), Some(r(9.0)));
        assert_eq!(engine.depth(), 1);

        assert!(engine.undo());
        assert_eq!(engine.top(), None);
        assert_eq!(engine.depth(), 0);

        // pi poi undo
        engine.eval_line("pi").expect("pi");
        assert_eq!(engine.top(), Some(r(std::f64::consts::PI)));
        assert_eq!(engine.undo_depth(), 1);

        assert!(engine.undo());
        assert_eq!(engine.top(), None);
        assert_eq!(engine.depth(), 0);

        // asinh poi undo
        engine.eval_line("0 asinh").expect("0 asinh");
        assert_eq!(engine.top(), Some(r(0.0)));
        assert!(engine.undo()); // annulla asinh
        assert_eq!(engine.top(), Some(r(0.0)));
        assert!(engine.undo()); // annulla push 0
        assert_eq!(engine.top(), None);

        // acosh poi undo
        engine.eval_line("1 acosh").expect("1 acosh");
        assert_eq!(engine.top(), Some(r(0.0)));
        assert!(engine.undo()); // annulla acosh
        assert_eq!(engine.top(), Some(r(1.0)));
        assert!(engine.undo()); // annulla push 1
        assert_eq!(engine.top(), None);

        // atanh poi undo
        engine.eval_line("0 atanh").expect("0 atanh");
        assert_eq!(engine.top(), Some(r(0.0)));
        assert!(engine.undo()); // annulla atanh
        assert_eq!(engine.top(), Some(r(0.0)));
        assert!(engine.undo()); // annulla push 0
        assert_eq!(engine.top(), None);

        // 0 inv fallisce: transazionalità e storia non toccata
        let depth_before = engine.undo_depth();
        let _ = engine.eval_line("0 inv");
        assert_eq!(engine.undo_depth(), depth_before);
        assert_eq!(engine.depth(), 0);
    }

    #[test]
    fn test_store_and_recall_basic() {
        let mut engine = Engine::new();
        let outcomes1 = engine.eval_line("5 sto 3").expect("5 sto 3 should succeed");
        assert_eq!(engine.stack(), &[r(5.0)]);
        assert_eq!(engine.top(), Some(r(5.0)));
        assert_eq!(engine.register(3), Some(r(5.0)));
        assert_eq!(
            outcomes1,
            vec![
                Outcome::Pushed(r(5.0)),
                Outcome::Stored {
                    register: 3,
                    top: Some(r(5.0))
                }
            ]
        );

        let outcomes2 = engine.eval_line("rcl 3").expect("rcl 3 should succeed");
        assert_eq!(engine.stack(), &[r(5.0), r(5.0)]);
        assert_eq!(engine.top(), Some(r(5.0)));
        assert_eq!(
            outcomes2,
            vec![Outcome::Recalled {
                register: 3,
                value: r(5.0),
                top: Some(r(5.0))
            }]
        );
    }

    #[test]
    fn test_unwritten_register_is_zero() {
        let mut engine = Engine::new();
        let outcomes = engine.eval_line("rcl 0").expect("rcl 0 should succeed");
        assert_eq!(engine.stack(), &[r(0.0)]);
        assert_eq!(engine.top(), Some(r(0.0)));
        assert_eq!(
            outcomes,
            vec![Outcome::Recalled {
                register: 0,
                value: r(0.0),
                top: Some(r(0.0))
            }]
        );
    }

    #[test]
    fn test_ten_independent_registers() {
        let mut engine = Engine::new();
        // Scriviamo valori distinti nei 10 registri (0..9)
        let setup = "10 sto 0 11 sto 1 12 sto 2 13 sto 3 14 sto 4 15 sto 5 16 sto 6 17 sto 7 18 sto 8 19 sto 9";
        engine.eval_line(setup).expect("setup 10 registri");

        assert_eq!(
            engine.registers(),
            &[
                r(10.0),
                r(11.0),
                r(12.0),
                r(13.0),
                r(14.0),
                r(15.0),
                r(16.0),
                r(17.0),
                r(18.0),
                r(19.0)
            ]
        );

        // Puliamo lo stack e rileggiamo i registri in ordine
        engine.clear();
        assert_eq!(engine.depth(), 0);

        let readback = "rcl 0 rcl 1 rcl 2 rcl 3 rcl 4 rcl 5 rcl 6 rcl 7 rcl 8 rcl 9";
        engine.eval_line(readback).expect("readback 10 registri");
        assert_eq!(
            engine.stack(),
            &[
                r(10.0),
                r(11.0),
                r(12.0),
                r(13.0),
                r(14.0),
                r(15.0),
                r(16.0),
                r(17.0),
                r(18.0),
                r(19.0)
            ]
        );
    }

    #[test]
    fn test_bad_registers() {
        let mut engine = Engine::new();

        // sto 12 (fuori scala)
        let err1 = engine.eval_line("sto 12").unwrap_err();
        assert_eq!(
            err1,
            RpnError::BadRegister {
                token: "sto 12".to_string()
            }
        );
        assert_eq!(err1.to_string(), "registro non valido: 'sto 12'");

        // sto x (non numerico)
        let err2 = engine.eval_line("sto x").unwrap_err();
        assert_eq!(
            err2,
            RpnError::BadRegister {
                token: "sto x".to_string()
            }
        );
        assert_eq!(err2.to_string(), "registro non valido: 'sto x'");

        // rcl -1 (non numerico / negativo)
        let err3 = engine.eval_line("rcl -1").unwrap_err();
        assert_eq!(
            err3,
            RpnError::BadRegister {
                token: "rcl -1".to_string()
            }
        );
        assert_eq!(err3.to_string(), "registro non valido: 'rcl -1'");

        // sto da solo
        let err4 = engine.eval_line("sto").unwrap_err();
        assert_eq!(
            err4,
            RpnError::BadRegister {
                token: "sto".to_string()
            }
        );
        assert_eq!(err4.to_string(), "registro non valido: 'sto'");

        // rcl da solo
        let err5 = engine.eval_line("rcl").unwrap_err();
        assert_eq!(
            err5,
            RpnError::BadRegister {
                token: "rcl".to_string()
            }
        );
        assert_eq!(err5.to_string(), "registro non valido: 'rcl'");
    }

    #[test]
    fn test_register_underflow_empty_stack() {
        let mut engine = Engine::new();

        // sto su stack vuoto: carenza (CommandStackUnderflow), non un panico
        let err = engine.eval_line("sto 3").unwrap_err();
        assert_eq!(
            err,
            RpnError::CommandStackUnderflow {
                command: Command::Store(3),
                needed: 1,
                found: 0,
            }
        );
        assert_eq!(
            err.to_string(),
            "stack insufficiente per 'sto 3': richiesti 1, presenti 0"
        );
        assert_eq!(engine.depth(), 0);

        // rcl su stack vuoto: arità 0, ha successo e impila 0 (non un panico)
        let outcomes = engine.eval_line("rcl 3").expect("rcl 3 non va in panico");
        assert_eq!(engine.stack(), &[r(0.0)]);
        assert_eq!(
            outcomes,
            vec![Outcome::Recalled {
                register: 3,
                value: r(0.0),
                top: Some(r(0.0)),
            }]
        );
    }

    #[test]
    fn test_store_op_does_not_consume_x() {
        let mut engine = Engine::new();
        // Registro 1 inizializzato a 20.0, stack con [5.0, 10.0]
        engine.eval_line("20 sto 1 drop 5 10").expect("setup");
        assert_eq!(engine.stack(), &[r(5.0), r(10.0)]);
        assert_eq!(engine.register(1), Some(r(20.0)));

        // sto+ 1: register 1 = 20 + 10 = 30. X (10.0) NON si consuma!
        engine.eval_line("sto+ 1").expect("sto+ 1");
        assert_eq!(
            engine.stack(),
            &[r(5.0), r(10.0)],
            "X non deve essere consumato da sto+"
        );
        assert_eq!(engine.top(), Some(r(10.0)));
        assert_eq!(engine.register(1), Some(r(30.0)));
    }

    #[test]
    fn test_store_op_does_not_touch_lastx() {
        let mut engine = Engine::new();
        // Operazione numerica: 2 3 + imposta LAST X a 3.0
        engine.eval_line("2 3 +").expect("2 3 +");
        assert_eq!(engine.stack(), &[r(5.0)]);
        assert_eq!(engine.last_x(), r(3.0));

        // Registro 2 ha 100.0, eseguiamo sto+ 2
        engine.eval_line("100 sto 2 drop").expect("setup reg 2");
        assert_eq!(engine.stack(), &[r(5.0)]);
        assert_eq!(engine.last_x(), r(3.0));

        engine.eval_line("sto+ 2").expect("sto+ 2");
        assert_eq!(engine.register(2), Some(r(105.0)));
        assert_eq!(
            engine.last_x(),
            r(3.0),
            "LAST X non deve essere toccato da sto+"
        );

        // Verifica che richiamando lastx otteniamo ancora 3.0
        engine.eval_line("lastx").expect("lastx");
        assert_eq!(engine.stack(), &[r(5.0), r(3.0)]);
    }

    #[test]
    fn test_store_op_enables_lift() {
        let mut engine = Engine::new();
        // 5 enter disabilita il sollevamento (regola 8l)
        engine.eval_line("5 enter").expect("5 enter");
        assert_eq!(engine.stack(), &[r(5.0), r(5.0)]);
        assert!(
            !engine.lift_enabled(),
            "Dopo enter il sollevamento deve essere disabilitato"
        );

        // sto+ abilita il sollevamento come ogni comando (tranne enter e clx)
        engine.eval_line("sto+ 0").expect("sto+ 0");
        assert!(
            engine.lift_enabled(),
            "Dopo sto+ il sollevamento deve essere abilitato (regola 8l)"
        );

        // Digitando un numero successivo (es. 7), deve impilare e NON sovrascrivere
        engine.eval_line("7").expect("7");
        assert_eq!(
            engine.stack(),
            &[r(5.0), r(5.0), r(7.0)],
            "Il sollevamento abilitato deve impilare 7"
        );
    }

    #[test]
    fn test_store_op_all_operations() {
        let mut engine = Engine::new();

        // 1. sto+ (reg = reg + X)
        engine.eval_line("10 sto 1 5 sto+ 1").expect("sto+");
        assert_eq!(engine.register(1), Some(r(15.0)));

        // 2. sto- (reg = reg - X)
        engine.eval_line("3 sto- 1").expect("sto-");
        assert_eq!(engine.register(1), Some(r(12.0))); // 15 - 3 = 12

        // 3. sto* (reg = reg * X)
        engine.eval_line("2 sto* 1").expect("sto*");
        assert_eq!(engine.register(1), Some(r(24.0))); // 12 * 2 = 24

        // 4. sto/ (reg = reg / X)
        engine.eval_line("4 sto/ 1").expect("sto/");
        assert_eq!(engine.register(1), Some(r(6.0))); // 24 / 4 = 6
    }

    #[test]
    fn test_store_op_integer_mode_wrapping_and_truncation() {
        let mut engine = Engine::new();
        engine.eval_line("int").expect("int");

        // Avvolgimento con sto+
        engine
            .eval_line("9223372036854775807 sto 0")
            .expect("i64::MAX in reg 0");
        engine.eval_line("1 sto+ 0").expect("wrapping add");
        assert_eq!(
            engine.register(0),
            Some(Value::Int(i64::MIN)),
            "i64::MAX + 1 deve avvolgersi a i64::MIN"
        );

        // Avvolgimento con sto-
        engine.eval_line("1 sto- 0").expect("wrapping sub");
        assert_eq!(
            engine.register(0),
            Some(Value::Int(i64::MAX)),
            "i64::MIN - 1 deve avvolgersi a i64::MAX"
        );

        // Divisione troncata verso zero (reg = reg / X)
        engine.eval_line("7 sto 1 2 sto/ 1").expect("7 / 2");
        assert_eq!(
            engine.register(1),
            Some(Value::Int(3)),
            "7 / 2 deve troncare a 3 in modo intero"
        );

        engine.eval_line("-7 sto 2 2 sto/ 2").expect("-7 / 2");
        assert_eq!(
            engine.register(2),
            Some(Value::Int(-3)),
            "-7 / 2 deve troncare a -3 verso zero in modo intero"
        );
    }

    #[test]
    fn test_store_op_division_by_zero() {
        let mut engine = Engine::new();

        // Modo reale: divisione per zero restituisce DivisionByZero
        engine.eval_line("10 sto 0 0").expect("setup");
        let err = engine.eval_line("sto/ 0").unwrap_err();
        assert_eq!(err, RpnError::DivisionByZero);
        assert_eq!(
            engine.register(0),
            Some(r(10.0)),
            "Il registro non deve cambiare dopo un errore"
        );

        // Modo intero: divisione per zero restituisce DivisionByZero
        engine.eval_line("int 10 sto 1 0").expect("setup int");
        let err_int = engine.eval_line("sto/ 1").unwrap_err();
        assert_eq!(err_int, RpnError::DivisionByZero);
        assert_eq!(
            engine.register(1),
            Some(Value::Int(10)),
            "Il registro non deve cambiare dopo un errore"
        );
    }

    #[test]
    fn test_store_op_bad_register_and_underflow() {
        let mut engine = Engine::new();
        // Underflow: stack vuoto
        let err = engine.eval_line("sto+ 0").unwrap_err();
        assert_eq!(
            err,
            RpnError::CommandStackUnderflow {
                command: Command::StoreOp {
                    op: Op::Add,
                    register: 0,
                },
                needed: 1,
                found: 0,
            }
        );

        // Bad register: registro 10 fuori scala
        let err_bad = engine.eval_line("5 sto+ 10").unwrap_err();
        assert_eq!(
            err_bad,
            RpnError::BadRegister {
                token: "sto+ 10".to_string(),
            }
        );
    }

    #[test]
    fn test_store_op_undo() {
        let mut engine = Engine::new();
        engine.eval_line("10 sto 0 5 sto+ 0").expect("setup");
        assert_eq!(engine.register(0), Some(r(15.0)));

        // Annulla sto+ 0
        assert!(engine.undo());
        assert_eq!(
            engine.register(0),
            Some(r(10.0)),
            "Undo deve ripristinare il valore precedente del registro"
        );
    }

    #[test]
    fn test_transactionality_with_registers() {
        let mut engine = Engine::new();
        engine.push(r(42.0));
        assert_eq!(engine.stack(), &[r(42.0)]);
        assert_eq!(engine.register(3), Some(r(0.0)));

        // Fallimento a metà riga per divisione per zero:
        // sia il registro 3 sia lo stack devono restare invariati
        let res = engine.eval_line("5 sto 3 1 0 /");
        assert_eq!(res, Err(RpnError::DivisionByZero));
        assert_eq!(engine.stack(), &[r(42.0)]);
        assert_eq!(engine.register(3), Some(r(0.0)));
    }

    #[test]
    fn test_undo_integrated_with_registers() {
        let mut engine = Engine::new();

        // 5 sto 3: lo stack è [5], registro 3 = 5
        engine.eval_line("5 sto 3").expect("5 sto 3");
        assert_eq!(engine.stack(), &[r(5.0)]);
        assert_eq!(engine.register(3), Some(r(5.0)));

        // undo di sto 3: riporta registro 3 a 0, stack resta [5]
        assert!(engine.undo());
        assert_eq!(engine.register(3), Some(r(0.0)));
        assert_eq!(engine.stack(), &[r(5.0)]);

        // undo di 5: svuota lo stack
        assert!(engine.undo());
        assert_eq!(engine.stack(), &[]);
        assert_eq!(engine.undo_depth(), 0);

        // rcl 3 + undo: stack torna com'era
        engine.eval_line("5 sto 3").expect("5 sto 3");
        assert_eq!(engine.stack(), &[r(5.0)]);
        assert_eq!(engine.register(3), Some(r(5.0)));

        engine.eval_line("rcl 3").expect("rcl 3");
        assert_eq!(engine.stack(), &[r(5.0), r(5.0)]);

        assert!(engine.undo()); // annulla rcl 3
        assert_eq!(engine.stack(), &[r(5.0)]);
        assert_eq!(engine.register(3), Some(r(5.0)));
    }

    #[test]
    fn test_case_insensitivity_and_ten_is_number() {
        let mut engine = Engine::new();

        // 10 resta il numero dieci, non registro fuori scala: 10 sto 1 -> registro 1 = 10
        engine.eval_line("10 sto 1").expect("10 sto 1");
        assert_eq!(engine.register(1), Some(r(10.0)));
        assert_eq!(engine.stack(), &[r(10.0)]);

        // STO e RCL maiuscoli
        engine.eval_line("20 STO 2").expect("20 STO 2");
        assert_eq!(engine.register(2), Some(r(20.0)));

        engine.eval_line("RCL 1").expect("RCL 1");
        assert_eq!(engine.top(), Some(r(10.0)));

        engine.eval_line("Rcl 2").expect("Rcl 2");
        assert_eq!(engine.top(), Some(r(20.0)));
    }

    #[test]
    fn test_apply_delegates_to_apply_command() {
        let mut engine = Engine::new();
        engine.push(r(2.0));
        engine.push(r(3.0));

        let outcome = engine.apply(Op::Add).expect("apply Add");
        assert_eq!(
            outcome,
            Outcome::Applied {
                op: Op::Add,
                top: Some(r(5.0))
            }
        );
        assert_eq!(engine.top(), Some(r(5.0)));
    }

    #[test]
    fn test_scientific_new_unary_and_binary_ops() {
        let tol = 1e-12;
        let mut engine = Engine::new();

        // sq
        engine.eval_line("9 sq").expect("9 sq");
        assert_eq!(engine.top(), Some(r(81.0)));
        engine.clear();
        engine.eval_line("-4 sq").expect("-4 sq");
        assert_eq!(engine.top(), Some(r(16.0)));

        // cube
        engine.clear();
        engine.eval_line("3 cube").expect("3 cube");
        assert_eq!(engine.top(), Some(r(27.0)));
        engine.clear();
        engine.eval_line("-2 cube").expect("-2 cube");
        assert_eq!(engine.top(), Some(r(-8.0)));

        // cbrt
        engine.clear();
        engine.eval_line("27 cbrt").expect("27 cbrt");
        assert_eq!(engine.top(), Some(r(3.0)));
        engine.clear();
        engine.eval_line("-8 cbrt").expect("-8 cbrt");
        assert_eq!(engine.top(), Some(r(-2.0)));
        engine.clear();
        engine.eval_line("0 cbrt").expect("0 cbrt");
        assert_eq!(engine.top(), Some(r(0.0)));

        // exp10
        engine.clear();
        engine.eval_line("3 exp10").expect("3 exp10");
        assert_eq!(engine.top(), Some(r(1000.0)));
        engine.clear();
        engine.eval_line("0 exp10").expect("0 exp10");
        assert_eq!(engine.top(), Some(r(1.0)));
        engine.clear();
        engine.eval_line("-1 exp10").expect("-1 exp10");
        let val = engine.top().expect("top").as_f64();
        assert!((val - 0.1).abs() < tol);

        // sinh
        engine.clear();
        engine.eval_line("0 sinh").expect("0 sinh");
        assert_eq!(engine.top(), Some(r(0.0)));
        engine.clear();
        engine.eval_line("1 sinh").expect("1 sinh");
        let val = engine.top().expect("top").as_f64();
        assert!((val - 1.0_f64.sinh()).abs() < tol);

        // cosh
        engine.clear();
        engine.eval_line("0 cosh").expect("0 cosh");
        assert_eq!(engine.top(), Some(r(1.0)));
        engine.clear();
        engine.eval_line("1 cosh").expect("1 cosh");
        let val = engine.top().expect("top").as_f64();
        assert!((val - 1.0_f64.cosh()).abs() < tol);

        // tanh
        engine.clear();
        engine.eval_line("0 tanh").expect("0 tanh");
        assert_eq!(engine.top(), Some(r(0.0)));
        engine.clear();
        engine.eval_line("1 tanh").expect("1 tanh");
        let val = engine.top().expect("top").as_f64();
        assert!((val - 1.0_f64.tanh()).abs() < tol);

        // asin (Rad)
        engine.clear();
        engine.eval_line("0 asin").expect("0 asin");
        assert_eq!(engine.top(), Some(r(0.0)));
        engine.clear();
        engine.eval_line("1 asin").expect("1 asin");
        let val = engine.top().expect("top").as_f64();
        assert!((val - std::f64::consts::FRAC_PI_2).abs() < tol);

        // acos (Rad)
        engine.clear();
        engine.eval_line("1 acos").expect("1 acos");
        assert_eq!(engine.top(), Some(r(0.0)));
        engine.clear();
        engine.eval_line("0 acos").expect("0 acos");
        let val = engine.top().expect("top").as_f64();
        assert!((val - std::f64::consts::FRAC_PI_2).abs() < tol);

        // atan (Rad)
        engine.clear();
        engine.eval_line("0 atan").expect("0 atan");
        assert_eq!(engine.top(), Some(r(0.0)));
        engine.clear();
        engine.eval_line("1 atan").expect("1 atan");
        let val = engine.top().expect("top").as_f64();
        assert!((val - std::f64::consts::FRAC_PI_4).abs() < tol);

        // asinh
        engine.clear();
        engine.eval_line("0 asinh").expect("0 asinh");
        assert_eq!(engine.top(), Some(r(0.0)));
        engine.clear();
        engine.eval_line("1 asinh").expect("1 asinh");
        let val = engine.top().expect("top").as_f64();
        assert!((val - 1.0_f64.asinh()).abs() < tol);

        // acosh
        engine.clear();
        engine.eval_line("1 acosh").expect("1 acosh");
        assert_eq!(engine.top(), Some(r(0.0)));
        engine.clear();
        engine.eval_line("2 acosh").expect("2 acosh");
        let val = engine.top().expect("top").as_f64();
        assert!((val - 2.0_f64.acosh()).abs() < tol);

        // atanh
        engine.clear();
        engine.eval_line("0 atanh").expect("0 atanh");
        assert_eq!(engine.top(), Some(r(0.0)));
        engine.clear();
        engine.eval_line("0.5 atanh").expect("0.5 atanh");
        let val = engine.top().expect("top").as_f64();
        assert!((val - 0.5_f64.atanh()).abs() < tol);

        // fact and !
        engine.clear();
        engine.eval_line("0 fact").expect("0 fact");
        assert_eq!(engine.top(), Some(r(1.0)));
        engine.clear();
        engine.eval_line("0 !").expect("0 !");
        assert_eq!(engine.top(), Some(r(1.0)));
        engine.clear();
        engine.eval_line("1 fact").expect("1 fact");
        assert_eq!(engine.top(), Some(r(1.0)));
        engine.clear();
        engine.eval_line("5 fact").expect("5 fact");
        assert_eq!(engine.top(), Some(r(120.0)));
        engine.clear();
        engine.eval_line("5 !").expect("5 !");
        assert_eq!(engine.top(), Some(r(120.0)));

        // pow and ^
        engine.clear();
        engine.eval_line("2 3 pow").expect("2 3 pow");
        assert_eq!(engine.top(), Some(r(8.0)));
        engine.clear();
        engine.eval_line("2 3 ^").expect("2 3 ^");
        assert_eq!(engine.top(), Some(r(8.0)));
        engine.clear();
        engine.eval_line("4 0.5 pow").expect("4 0.5 pow");
        assert_eq!(engine.top(), Some(r(2.0)));

        // yroot
        engine.clear();
        engine.eval_line("8 3 yroot").expect("8 3 yroot");
        let val = engine.top().expect("top").as_f64();
        assert!((val - 2.0).abs() < tol);
        engine.clear();
        engine.eval_line("27 3 yroot").expect("27 3 yroot");
        let val = engine.top().expect("top").as_f64();
        assert!((val - 3.0).abs() < tol);

        // ee
        engine.clear();
        engine.eval_line("1 3 ee").expect("1 3 ee");
        assert_eq!(engine.top(), Some(r(1000.0)));
        engine.clear();
        engine.eval_line("2.5 2 ee").expect("2.5 2 ee");
        assert_eq!(engine.top(), Some(r(250.0)));
        engine.clear();
        engine.eval_line("5 -1 ee").expect("5 -1 ee");
        assert_eq!(engine.top(), Some(r(0.5)));
    }

    #[test]
    fn test_scientific_factorial_edge_cases() {
        let mut engine = Engine::new();

        // Negativi -> NaN
        engine.eval_line("-1 fact").expect("-1 fact");
        assert!(engine.top().expect("top").as_f64().is_nan());

        engine.clear();
        engine.eval_line("-5 !").expect("-5 !");
        assert!(engine.top().expect("top").as_f64().is_nan());

        // Non interi -> NaN
        engine.clear();
        engine.eval_line("2.5 fact").expect("2.5 fact");
        assert!(engine.top().expect("top").as_f64().is_nan());

        engine.clear();
        engine.eval_line("0.5 !").expect("0.5 !");
        assert!(engine.top().expect("top").as_f64().is_nan());

        engine.clear();
        engine.eval_line("-0.5 fact").expect("-0.5 fact");
        assert!(engine.top().expect("top").as_f64().is_nan());

        // 170! è finito
        engine.clear();
        engine.eval_line("170 fact").expect("170 fact");
        let top = engine.top().expect("top").as_f64();
        assert!(top.is_finite() && top > 0.0);

        // n > 170 -> inf
        engine.clear();
        engine.eval_line("171 fact").expect("171 fact");
        let top = engine.top().expect("top").as_f64();
        assert!(top.is_infinite() && top.is_sign_positive());

        engine.clear();
        engine.eval_line("200 !").expect("200 !");
        let top = engine.top().expect("top").as_f64();
        assert!(top.is_infinite() && top.is_sign_positive());
    }

    #[test]
    fn test_angle_mode_deg_and_rad() {
        let tol = 1e-12;
        let mut engine = Engine::new();

        // Default è Rad
        assert_eq!(engine.angle_mode(), AngleMode::Rad);

        // In radianti, sin(90) è 90.0_f64.sin() != 1
        engine.eval_line("90 sin").expect("90 sin in rad");
        let val_rad = engine.top().expect("top").as_f64();
        assert!((val_rad - 90.0_f64.sin()).abs() < tol);
        assert!((val_rad - 1.0).abs() > 0.1);

        // Passaggio a Deg tramite comando
        engine.clear();
        let outcomes = engine.eval_line("deg 90 sin").expect("deg 90 sin");
        assert_eq!(engine.angle_mode(), AngleMode::Deg);
        let val_deg = engine.top().expect("top").as_f64();
        // In Deg, sin(90°) è 1.0 esatto in f64
        assert!((val_deg - 1.0).abs() < tol);
        assert_eq!(
            outcomes,
            vec![
                Outcome::AngleModeChanged {
                    mode: AngleMode::Deg,
                    top: None,
                },
                Outcome::Pushed(r(90.0)),
                Outcome::Applied {
                    op: Op::Sin,
                    top: Some(r(val_deg)),
                },
            ]
        );

        // Altre funzioni trigonometriche in Deg
        engine.clear();
        engine.eval_line("60 cos").expect("60 cos in deg");
        let val = engine.top().expect("top").as_f64();
        assert!((val - 0.5).abs() < tol);

        engine.clear();
        engine.eval_line("45 tan").expect("45 tan in deg");
        let val = engine.top().expect("top").as_f64();
        assert!((val - 1.0).abs() < tol);

        // Inverse in Deg convertono l'uscita in gradi
        engine.clear();
        engine.eval_line("1 asin").expect("1 asin in deg");
        let val = engine.top().expect("top").as_f64();
        assert!((val - 90.0).abs() < tol);

        engine.clear();
        engine.eval_line("0.5 asin").expect("0.5 asin in deg");
        let val = engine.top().expect("top").as_f64();
        assert!((val - 30.0).abs() < tol);

        engine.clear();
        engine.eval_line("0.5 acos").expect("0.5 acos in deg");
        let val = engine.top().expect("top").as_f64();
        assert!((val - 60.0).abs() < tol);

        engine.clear();
        engine.eval_line("1 atan").expect("1 atan in deg");
        let val = engine.top().expect("top").as_f64();
        assert!((val - 45.0).abs() < tol);

        // Ritorno a Rad tramite comando
        engine.clear();
        engine.eval_line("rad").expect("rad");
        assert_eq!(engine.angle_mode(), AngleMode::Rad);

        engine.eval_line("0 sin").expect("0 sin in rad");
        assert_eq!(engine.top(), Some(r(0.0)));

        engine.clear();
        engine.eval_line("1 asin").expect("1 asin in rad");
        let val = engine.top().expect("top").as_f64();
        assert!((val - std::f64::consts::FRAC_PI_2).abs() < tol);

        // Metodi espliciti
        engine.set_angle_mode(AngleMode::Deg);
        assert_eq!(engine.angle_mode(), AngleMode::Deg);
        engine.set_angle_mode(AngleMode::Rad);
        assert_eq!(engine.angle_mode(), AngleMode::Rad);
        engine.set_angle_mode(AngleMode::Grad);
        assert_eq!(engine.angle_mode(), AngleMode::Grad);
    }

    #[test]
    fn test_angle_mode_grad() {
        let tol = 1e-12;
        let mut engine = Engine::new();

        // 1. grad 100 sin = 1
        let outcomes = engine.eval_line("grad 100 sin").expect("grad 100 sin");
        assert_eq!(engine.angle_mode(), AngleMode::Grad);
        let val_100 = engine.top().expect("top").as_f64();
        assert!(
            (val_100 - 1.0).abs() < tol,
            "grad 100 sin deve essere 1.0, ottenuto {val_100}"
        );
        assert_eq!(
            outcomes,
            vec![
                Outcome::AngleModeChanged {
                    mode: AngleMode::Grad,
                    top: None,
                },
                Outcome::Pushed(r(100.0)),
                Outcome::Applied {
                    op: Op::Sin,
                    top: Some(r(val_100)),
                },
            ]
        );

        // 2. grad 50 sin ≈ 0.7071067811865476
        engine.clear();
        engine.eval_line("50 sin").expect("50 sin in grad");
        let val_50 = engine.top().expect("top").as_f64();
        let expected_50 = std::f64::consts::FRAC_1_SQRT_2; // 0.7071067811865476
        assert!(
            (val_50 - expected_50).abs() < tol,
            "grad 50 sin deve essere ≈ 0.7071067811865476, ottenuto {val_50}"
        );

        // 3. deg 90 sin = 1
        engine.clear();
        engine.eval_line("deg 90 sin").expect("deg 90 sin");
        assert_eq!(engine.angle_mode(), AngleMode::Deg);
        let val_deg = engine.top().expect("top").as_f64();
        assert!(
            (val_deg - 1.0).abs() < tol,
            "deg 90 sin deve essere 1.0, ottenuto {val_deg}"
        );

        // 4. rad 90 sin invariato
        engine.clear();
        engine.eval_line("rad 90 sin").expect("rad 90 sin");
        assert_eq!(engine.angle_mode(), AngleMode::Rad);
        let val_rad = engine.top().expect("top").as_f64();
        assert!(
            (val_rad - 90.0_f64.sin()).abs() < tol,
            "rad 90 sin deve essere invariato"
        );

        // 5. Altre funzioni trigonometriche in Grad
        engine.clear();
        engine.eval_line("grad 200 cos").expect("200 cos in grad");
        let val = engine.top().expect("top").as_f64();
        assert!((val - (-1.0)).abs() < tol);

        engine.clear();
        engine.eval_line("50 tan").expect("50 tan in grad");
        let val = engine.top().expect("top").as_f64();
        assert!((val - 1.0).abs() < tol);

        // 6. Funzioni inverse in Grad
        engine.clear();
        engine.eval_line("1 asin").expect("1 asin in grad");
        let val = engine.top().expect("top").as_f64();
        assert!((val - 100.0).abs() < tol, "1 asin in grad deve dare 100.0");

        engine.clear();
        engine.eval_line("1 atan").expect("1 atan in grad");
        let val = engine.top().expect("top").as_f64();
        assert!((val - 50.0).abs() < tol, "1 atan in grad deve dare 50.0");

        engine.clear();
        engine.eval_line("0 acos").expect("0 acos in grad");
        let val = engine.top().expect("top").as_f64();
        assert!((val - 100.0).abs() < tol, "0 acos in grad deve dare 100.0");

        // 7. Anche il token grd imposta Grad
        engine.clear();
        engine.eval_line("deg").expect("deg");
        assert_eq!(engine.angle_mode(), AngleMode::Deg);
        engine.eval_line("grd").expect("grd");
        assert_eq!(engine.angle_mode(), AngleMode::Grad);
    }

    #[test]
    fn test_angle_mode_not_in_undo() {
        let mut engine = Engine::new();

        // Impostare deg non genera passi di undo
        engine.eval_line("deg").expect("deg");
        assert_eq!(engine.angle_mode(), AngleMode::Deg);
        assert_eq!(engine.undo_depth(), 0);
        assert!(!engine.can_undo());

        // Calcolo in deg
        engine.eval_line("90 sin").expect("90 sin");
        assert_eq!(engine.undo_depth(), 2); // 90, sin

        // Undo annulla sin: rimane 90 sullo stack, ma la modalità resta Deg
        assert!(engine.undo());
        assert_eq!(engine.top(), Some(r(90.0)));
        assert_eq!(engine.angle_mode(), AngleMode::Deg);

        // Undo annulla 90: stack vuoto, modalità resta Deg
        assert!(engine.undo());
        assert_eq!(engine.top(), None);
        assert_eq!(engine.angle_mode(), AngleMode::Deg);

        // Niente altro da annullare
        assert!(!engine.undo());
    }

    #[test]
    fn test_scientific_domains_ieee_new_ops() {
        let mut engine = Engine::new();

        // 2 asin -> NaN
        engine.eval_line("2 asin").expect("2 asin");
        assert!(engine.top().expect("top").as_f64().is_nan());

        // 2 acos -> NaN
        engine.clear();
        engine.eval_line("2 acos").expect("2 acos");
        assert!(engine.top().expect("top").as_f64().is_nan());

        // yroot con b == 0 -> DivisionByZero
        engine.clear();
        let err = engine.eval_line("4 0 yroot").unwrap_err();
        assert_eq!(err, RpnError::DivisionByZero);

        // yroot con -0.0 -> DivisionByZero
        engine.clear();
        let err = engine.eval_line("4 -0.0 yroot").unwrap_err();
        assert_eq!(err, RpnError::DivisionByZero);

        // base negativa con esponente/radice frazionaria -> NaN
        engine.clear();
        engine.eval_line("-4 0.5 pow").expect("-4 0.5 pow");
        assert!(engine.top().expect("top").as_f64().is_nan());

        engine.clear();
        engine.eval_line("-8 2 yroot").expect("-8 2 yroot");
        assert!(engine.top().expect("top").as_f64().is_nan());
    }

    #[test]
    fn test_number_mode_and_conversion() {
        let mut engine = Engine::new();
        assert_eq!(engine.number_mode(), NumberMode::Real);

        // 1.9 int -> stack [1]
        engine.eval_line("1.9 int").expect("1.9 int");
        assert_eq!(engine.number_mode(), NumberMode::Integer);
        assert_eq!(engine.stack(), &[Value::Int(1)]);
        assert_eq!(engine.top(), Some(Value::Int(1)));

        // Ritorno a real: [1] -> [1.0]
        engine.eval_line("real").expect("real");
        assert_eq!(engine.number_mode(), NumberMode::Real);
        assert_eq!(engine.stack(), &[Value::Real(1.0)]);

        // Conversione anche dei registri
        let mut engine_reg = Engine::new();
        engine_reg.eval_line("3.7 sto 0").expect("sto 0");
        assert_eq!(engine_reg.register(0), Some(Value::Real(3.7)));

        engine_reg.set_number_mode(NumberMode::Integer);
        // 3.7 troncato verso zero a 3
        assert_eq!(engine_reg.register(0), Some(Value::Int(3)));

        engine_reg.set_number_mode(NumberMode::Real);
        assert_eq!(engine_reg.register(0), Some(Value::Real(3.0)));

        // Saturazione di valori speciali (inf, -inf, nan) a finiti
        let mut engine_spec = Engine::new();
        engine_spec.push(Value::Real(f64::INFINITY));
        engine_spec.push(Value::Real(f64::NEG_INFINITY));
        engine_spec.push(Value::Real(f64::NAN));
        engine_spec.set_number_mode(NumberMode::Integer);
        assert_eq!(
            engine_spec.stack(),
            &[
                Value::Int(i64::MAX),
                Value::Int(i64::MIN),
                Value::Int(0), // in Rust NaN as i64 == 0
            ]
        );
    }

    #[test]
    fn test_base_settings_and_integer_mode_implication() {
        let mut engine = Engine::new();
        assert_eq!(engine.base(), Base::Dec);
        assert_eq!(engine.number_mode(), NumberMode::Real);

        // set_base con base diversa da Dec implica NumberMode::Integer
        engine.set_base(Base::Hex);
        assert_eq!(engine.base(), Base::Hex);
        assert_eq!(engine.number_mode(), NumberMode::Integer);

        engine.set_number_mode(NumberMode::Real);
        engine.set_base(Base::Bin);
        assert_eq!(engine.base(), Base::Bin);
        assert_eq!(engine.number_mode(), NumberMode::Integer);

        engine.set_number_mode(NumberMode::Real);
        engine.set_base(Base::Oct);
        assert_eq!(engine.base(), Base::Oct);
        assert_eq!(engine.number_mode(), NumberMode::Integer);

        // set_base(Dec) non forza Real: se era Integer resta Integer
        engine.set_base(Base::Dec);
        assert_eq!(engine.base(), Base::Dec);
        assert_eq!(engine.number_mode(), NumberMode::Integer);

        // Tramite comandi in eval_line
        let mut engine_cmd = Engine::new();
        engine_cmd.eval_line("hex").expect("hex");
        assert_eq!(engine_cmd.base(), Base::Hex);
        assert_eq!(engine_cmd.number_mode(), NumberMode::Integer);

        engine_cmd.eval_line("dec").expect("dec");
        assert_eq!(engine_cmd.base(), Base::Dec);
        assert_eq!(engine_cmd.number_mode(), NumberMode::Integer);
    }

    #[test]
    fn test_bases_read_and_write_roundtrip() {
        use crate::value::format_value;

        // Dec
        let mut engine = Engine::new();
        engine.eval_line("int 123").expect("int 123");
        assert_eq!(engine.top(), Some(Value::Int(123)));
        assert_eq!(format_value(&engine.top().unwrap(), engine.base()), "123");

        engine.eval_line("-123").expect("-123");
        assert_eq!(engine.top(), Some(Value::Int(-123)));
        assert_eq!(format_value(&engine.top().unwrap(), engine.base()), "-123");

        // Hex: lettura con e senza prefisso 0x/0X, maiuscole e minuscole
        let mut engine_hex = Engine::new();
        engine_hex.eval_line("hex ff").expect("hex ff");
        assert_eq!(engine_hex.top(), Some(Value::Int(255)));
        assert_eq!(
            format_value(&engine_hex.top().unwrap(), engine_hex.base()),
            "FF"
        );

        engine_hex.eval_line("0x10 0X20").expect("0x10 0X20");
        assert_eq!(engine_hex.top(), Some(Value::Int(32)));

        // Hex: lettura parola a 64 bit complemento a due
        engine_hex
            .eval_line("FFFFFFFFFFFFFF01")
            .expect("-255 in hex");
        assert_eq!(engine_hex.top(), Some(Value::Int(-255)));
        assert_eq!(
            format_value(&engine_hex.top().unwrap(), engine_hex.base()),
            "FFFFFFFFFFFFFF01"
        );

        // Round-trip hex -> dec: 'hex ff dec'
        let mut engine_rt = Engine::new();
        engine_rt.eval_line("hex ff dec").expect("hex ff dec");
        assert_eq!(engine_rt.base(), Base::Dec);
        assert_eq!(engine_rt.top(), Some(Value::Int(255)));
        assert_eq!(
            format_value(&engine_rt.top().unwrap(), engine_rt.base()),
            "255"
        );

        // Oct: lettura cifre 0-7 e formattazione
        let mut engine_oct = Engine::new();
        engine_oct.eval_line("oct 377").expect("oct 377");
        assert_eq!(engine_oct.top(), Some(Value::Int(255)));
        assert_eq!(
            format_value(&engine_oct.top().unwrap(), engine_oct.base()),
            "377"
        );

        // Bin: lettura cifre 0-1 e formattazione
        let mut engine_bin = Engine::new();
        engine_bin.eval_line("bin 11111111").expect("bin 11111111");
        assert_eq!(engine_bin.top(), Some(Value::Int(255)));
        assert_eq!(
            format_value(&engine_bin.top().unwrap(), engine_bin.base()),
            "11111111"
        );
    }

    #[test]
    fn test_integer_division_and_truncation() {
        let mut engine = Engine::new();
        // 99 / 10 -> 9
        engine.eval_line("int 99 10 /").expect("99 10 /");
        assert_eq!(engine.top(), Some(Value::Int(9)));

        // -9 / 2 -> -4 (troncamento verso zero)
        engine.clear();
        engine.eval_line("int -9 2 /").expect("-9 2 /");
        assert_eq!(engine.top(), Some(Value::Int(-4)));

        // 9 / -2 -> -4
        engine.clear();
        engine.eval_line("int 9 -2 /").expect("9 -2 /");
        assert_eq!(engine.top(), Some(Value::Int(-4)));

        // -9 / -2 -> 4
        engine.clear();
        engine.eval_line("int -9 -2 /").expect("-9 -2 /");
        assert_eq!(engine.top(), Some(Value::Int(4)));
    }

    #[test]
    fn test_integer_remainder() {
        let mut engine = Engine::new();
        // 99 10 % in modo intero -> 9 (99 * 10 / 100 = 9)
        engine.eval_line("int 99 10 %").expect("99 10 %");
        assert_eq!(engine.top(), Some(Value::Int(9)));

        // -9 20 % -> -1 (-9 * 20 / 100 = -180 / 100 = -1 con troncamento verso zero)
        engine.clear();
        engine.eval_line("int -9 20 %").expect("-9 20 %");
        assert_eq!(engine.top(), Some(Value::Int(-1)));

        // 9 -20 % -> -1 (9 * -20 / 100 = -180 / 100 = -1)
        engine.clear();
        engine.eval_line("int 9 -20 %").expect("9 -20 %");
        assert_eq!(engine.top(), Some(Value::Int(-1)));

        // -9 -20 % -> 1 (-9 * -20 / 100 = 180 / 100 = 1)
        engine.clear();
        engine.eval_line("int -9 -20 %").expect("-9 -20 %");
        assert_eq!(engine.top(), Some(Value::Int(1)));

        // Per il resto intero, l'operazione è MOD (col segno del divisore):
        engine.clear();
        engine.eval_line("int -9 2 mod").expect("-9 2 mod");
        assert_eq!(engine.top(), Some(Value::Int(1)));
    }

    #[test]
    fn test_integer_wrapping_arithmetic() {
        let mut engine = Engine::new();

        // i64::MAX + 1 -> i64::MIN
        engine
            .eval_line("int 9223372036854775807 1 +")
            .expect("MAX + 1");
        assert_eq!(engine.top(), Some(Value::Int(i64::MIN)));

        // i64::MIN - 1 -> i64::MAX
        engine.eval_line("1 -").expect("MIN - 1");
        assert_eq!(engine.top(), Some(Value::Int(i64::MAX)));

        // i64::MAX * 2 -> -2
        engine.clear();
        engine
            .eval_line("int 9223372036854775807 2 *")
            .expect("MAX * 2");
        assert_eq!(engine.top(), Some(Value::Int(-2)));

        // i64::MIN neg -> i64::MIN (wrapping_neg)
        engine.clear();
        engine.push(Value::Int(i64::MIN));
        engine.eval_line("neg").expect("MIN neg");
        assert_eq!(engine.top(), Some(Value::Int(i64::MIN)));

        // i64::MIN / -1 -> i64::MIN (wrapping_div non va in panico)
        engine.clear();
        engine.push(Value::Int(i64::MIN));
        engine.push(Value::Int(-1));
        engine.apply(Op::Div).expect("MIN / -1");
        assert_eq!(engine.top(), Some(Value::Int(i64::MIN)));

        // i64::MIN 100 % -> i64::MIN (100% di MIN resta MIN, senza panico né overflow)
        engine.clear();
        engine.push(Value::Int(i64::MIN));
        engine.push(Value::Int(100));
        engine.apply(Op::Percent).expect("MIN 100 %");
        assert_eq!(engine.top(), Some(Value::Int(i64::MIN)));
    }

    #[test]
    fn test_integer_division_by_zero() {
        let mut engine = Engine::new();
        assert_eq!(
            engine.eval_line("int 42 0 /"),
            Err(RpnError::DivisionByZero)
        );

        let mut engine_mod = Engine::new();
        assert_eq!(
            engine_mod.eval_line("int 42 0 mod"),
            Err(RpnError::DivisionByZero)
        );

        // Con % (percentuale di), il divisore è 100, quindi non c'è divisione per zero anche se X = 0: 42 0 % -> 0
        let mut engine_pct = Engine::new();
        engine_pct.eval_line("int 42 0 %").expect("int 42 0 %");
        assert_eq!(engine_pct.top(), Some(Value::Int(0)));
    }

    #[test]
    fn test_hex_token_1e_and_euler_e_trap() {
        let mut engine = Engine::new();

        // Trappola da rispettare: eval_line prova prima i comandi.
        // In esadecimale il token isolato 'e' resta la costante di Eulero.
        engine.eval_line("hex e").expect("hex e");
        assert_eq!(engine.top(), Some(Value::Real(std::f64::consts::E)));

        // Per scrivere 14 serve una cifra in più ('1E' è 30, '0e' / '0E' è 14)
        engine.clear();
        engine.eval_line("hex 1E").expect("hex 1E");
        assert_eq!(engine.top(), Some(Value::Int(30)));

        engine.clear();
        engine.eval_line("hex 0e").expect("hex 0e");
        assert_eq!(engine.top(), Some(Value::Int(14)));

        engine.clear();
        engine.eval_line("hex 0E").expect("hex 0E");
        assert_eq!(engine.top(), Some(Value::Int(14)));

        engine.clear();
        engine.eval_line("hex 0xE").expect("hex 0xE");
        assert_eq!(engine.top(), Some(Value::Int(14)));
    }

    #[test]
    fn test_mixed_operations_never_panic() {
        let mut engine = Engine::new();

        // 2 1.5 + (misto in modalità reale) -> 3.5
        engine.eval_line("2 1.5 +").expect("2 1.5 +");
        assert_eq!(engine.top(), Some(Value::Real(3.5)));

        // Operandi espliciti Int e Real
        let mut engine_mix = Engine::new();
        engine_mix.push(Value::Int(10));
        engine_mix.push(Value::Real(2.5));
        engine_mix.apply(Op::Add).expect("mix add");
        assert_eq!(engine_mix.top(), Some(Value::Real(12.5)));

        engine_mix.push(Value::Real(2.5));
        engine_mix.apply(Op::Sub).expect("mix sub");
        assert_eq!(engine_mix.top(), Some(Value::Real(10.0)));

        engine_mix.push(Value::Int(2));
        engine_mix.apply(Op::Mul).expect("mix mul");
        assert_eq!(engine_mix.top(), Some(Value::Real(20.0)));

        engine_mix.push(Value::Int(4));
        engine_mix.apply(Op::Div).expect("mix div");
        assert_eq!(engine_mix.top(), Some(Value::Real(5.0)));

        // Mixed % in Integer mode: 5.0 * 20.0 / 100.0 = 1.0
        engine_mix.set_number_mode(NumberMode::Integer);
        engine_mix.push(Value::Real(20.0));
        engine_mix.apply(Op::Percent).expect("mix percent");
        assert_eq!(engine_mix.top(), Some(Value::Real(1.0))); // 5.0 20.0 % = 1.0

        // Divisione per zero mista
        engine_mix.push(Value::Real(0.0));
        assert_eq!(engine_mix.apply(Op::Div), Err(RpnError::DivisionByZero));
    }

    #[test]
    fn test_integer_out_of_range_and_bad_tokens() {
        // Dec: fuori intervallo i64
        let mut engine_dec = Engine::new();
        engine_dec.set_number_mode(NumberMode::Integer);
        assert_eq!(
            engine_dec.eval_line("9223372036854775808"),
            Err(RpnError::BadNumber {
                token: "9223372036854775808".to_string()
            })
        );
        assert_eq!(
            engine_dec.eval_line("-9223372036854775809"),
            Err(RpnError::BadNumber {
                token: "-9223372036854775809".to_string()
            })
        );
        assert_eq!(
            engine_dec.eval_line("1.5"),
            Err(RpnError::BadNumber {
                token: "1.5".to_string()
            })
        );
        assert_eq!(
            engine_dec.eval_line("foo"),
            Err(RpnError::UnknownToken {
                token: "foo".to_string()
            })
        );

        // Hex: fuori intervallo (> 64 bit / 16 cifre hex)
        let mut engine_hex = Engine::new();
        engine_hex.set_base(Base::Hex);
        assert_eq!(
            engine_hex.eval_line("10000000000000000"),
            Err(RpnError::BadNumber {
                token: "10000000000000000".to_string()
            })
        );
        assert_eq!(
            engine_hex.eval_line("0x"),
            Err(RpnError::BadNumber {
                token: "0x".to_string()
            })
        );
        assert_eq!(
            engine_hex.eval_line("12G"),
            Err(RpnError::BadNumber {
                token: "12G".to_string()
            })
        );
        assert_eq!(
            engine_hex.eval_line("foo"),
            Err(RpnError::UnknownToken {
                token: "foo".to_string()
            })
        );

        // Oct: fuori intervallo o cifra invalida
        let mut engine_oct = Engine::new();
        engine_oct.set_base(Base::Oct);
        assert_eq!(
            engine_oct.eval_line("2000000000000000000000"),
            Err(RpnError::BadNumber {
                token: "2000000000000000000000".to_string()
            })
        );
        assert_eq!(
            engine_oct.eval_line("89"),
            Err(RpnError::BadNumber {
                token: "89".to_string()
            })
        );

        // Bin: fuori intervallo o cifra invalida
        let mut engine_bin = Engine::new();
        engine_bin.set_base(Base::Bin);
        let big_bin = "1".repeat(65);
        assert_eq!(
            engine_bin.eval_line(&big_bin),
            Err(RpnError::BadNumber { token: big_bin })
        );
        assert_eq!(
            engine_bin.eval_line("102"),
            Err(RpnError::BadNumber {
                token: "102".to_string()
            })
        );
    }

    #[test]
    fn test_mode_and_base_not_in_undo() {
        let mut engine = Engine::new();

        // int e hex non generano passi di undo
        engine.eval_line("int").expect("int");
        assert_eq!(engine.undo_depth(), 0);
        assert!(!engine.can_undo());

        engine.eval_line("hex").expect("hex");
        assert_eq!(engine.undo_depth(), 0);
        assert!(!engine.can_undo());

        // Azione calcolata: undo annulla il calcolo ma non la modalità o base
        engine.eval_line("10 20 +").expect("10 20 +");
        assert_eq!(engine.undo_depth(), 3);
        assert_eq!(engine.base(), Base::Hex);
        assert_eq!(engine.number_mode(), NumberMode::Integer);

        assert!(engine.undo()); // annulla +
        assert_eq!(engine.base(), Base::Hex);
        assert_eq!(engine.number_mode(), NumberMode::Integer);
    }

    #[test]
    fn test_bitwise_operations_basic() {
        let mut engine = Engine::new();

        // 12 and 10 -> 8
        engine.eval_line("int 12 10 and").expect("12 and 10");
        assert_eq!(engine.top(), Some(Value::Int(8)));

        // 12 or 10 -> 14
        engine.eval_line("12 10 or").expect("12 or 10");
        assert_eq!(engine.top(), Some(Value::Int(14)));

        // 12 xor 10 -> 6
        engine.eval_line("12 10 xor").expect("12 xor 10");
        assert_eq!(engine.top(), Some(Value::Int(6)));

        // not 0 -> -1
        engine.eval_line("0 not").expect("0 not");
        assert_eq!(engine.top(), Some(Value::Int(-1)));

        // 1 shl 4 -> 16
        engine.eval_line("1 4 shl").expect("1 shl 4");
        assert_eq!(engine.top(), Some(Value::Int(16)));

        // 1 shl 63 -> -9223372036854775808
        engine.eval_line("1 63 shl").expect("1 shl 63");
        assert_eq!(engine.top(), Some(Value::Int(i64::MIN)));

        // 1 shl 64 -> 0
        engine.eval_line("1 64 shl").expect("1 shl 64");
        assert_eq!(engine.top(), Some(Value::Int(0)));

        // -16 shr 2 -> -4 (shift aritmetico con segno)
        engine.eval_line("-16 2 shr").expect("-16 shr 2");
        assert_eq!(engine.top(), Some(Value::Int(-4)));

        // 1 rol 63 -> -9223372036854775808
        engine.eval_line("1 63 rol").expect("1 rol 63");
        assert_eq!(engine.top(), Some(Value::Int(i64::MIN)));

        // 1 ror 63 -> 2
        engine.eval_line("1 63 ror").expect("1 ror 63");
        assert_eq!(engine.top(), Some(Value::Int(2)));

        // 1 rol -1 -> -9223372036854775808 (modulo 64 per negativi: -1 euclid 64 = 63)
        engine.eval_line("1 -1 rol").expect("1 rol -1");
        assert_eq!(engine.top(), Some(Value::Int(i64::MIN)));

        // bswap di 0x0102030405060708 (decimale: 72623859790382856) -> 0x0807060504030201
        let val_in = 0x0102030405060708_i64;
        let val_out = 0x0807060504030201_i64;
        engine
            .eval_line(&format!("{val_in} bswap"))
            .expect("bswap 0x0102030405060708");
        assert_eq!(engine.top(), Some(Value::Int(val_out)));
    }

    #[test]
    fn test_bitwise_operations_edge_cases() {
        let mut engine = Engine::new();
        engine.set_number_mode(NumberMode::Integer);

        // shl con b >= 64 oppure b < 0 dà 0
        engine.eval_line("42 64 shl").expect("shl 64");
        assert_eq!(engine.top(), Some(Value::Int(0)));
        engine.eval_line("42 100 shl").expect("shl 100");
        assert_eq!(engine.top(), Some(Value::Int(0)));
        engine.eval_line("42 -1 shl").expect("shl -1");
        assert_eq!(engine.top(), Some(Value::Int(0)));

        // shr con b >= 64 oppure b < 0 dà 0
        engine.eval_line("42 64 shr").expect("shr 64");
        assert_eq!(engine.top(), Some(Value::Int(0)));
        engine.eval_line("42 100 shr").expect("shr 100");
        assert_eq!(engine.top(), Some(Value::Int(0)));
        engine.eval_line("42 -1 shr").expect("shr -1");
        assert_eq!(engine.top(), Some(Value::Int(0)));

        // shr 63: shift aritmetico estremo
        engine.eval_line("42 63 shr").expect("42 shr 63");
        assert_eq!(engine.top(), Some(Value::Int(0)));
        engine.eval_line("-16 63 shr").expect("-16 shr 63");
        assert_eq!(engine.top(), Some(Value::Int(-1)));

        // rotazioni modulo 64
        // rol di 64 = identità
        engine.eval_line("42 64 rol").expect("rol 64");
        assert_eq!(engine.top(), Some(Value::Int(42)));
        // ror di 64 = identità
        engine.eval_line("42 64 ror").expect("ror 64");
        assert_eq!(engine.top(), Some(Value::Int(42)));
        // ror -1 equivale a ror 63 (che equivale a rol 1)
        engine.eval_line("1 -1 ror").expect("1 ror -1");
        assert_eq!(engine.top(), Some(Value::Int(2)));
        // rol -65 equivale a rol 63 (-65.rem_euclid(64) == 63)
        engine.eval_line("1 -65 rol").expect("1 rol -65");
        assert_eq!(engine.top(), Some(Value::Int(i64::MIN)));

        // not di -1 -> 0
        engine.eval_line("-1 not").expect("-1 not");
        assert_eq!(engine.top(), Some(Value::Int(0)));

        // bswap di 0 -> 0; bswap di -1 -> -1; bswap(bswap(x)) == x
        engine.eval_line("0 bswap").expect("0 bswap");
        assert_eq!(engine.top(), Some(Value::Int(0)));
        engine.eval_line("-1 bswap").expect("-1 bswap");
        assert_eq!(engine.top(), Some(Value::Int(-1)));
        engine
            .eval_line("123456789 bswap bswap")
            .expect("double bswap");
        assert_eq!(engine.top(), Some(Value::Int(123456789)));
    }

    #[test]
    fn test_bitwise_operations_not_integer_error() {
        let mut engine = Engine::new();
        // Default mode è Real: 1.5 è un Real
        assert_eq!(
            engine.eval_line("1.5 not"),
            Err(RpnError::NotInteger { op: Op::BitNot })
        );
        assert_eq!(engine.depth(), 0);

        assert_eq!(
            engine.eval_line("1.5 2 and"),
            Err(RpnError::NotInteger { op: Op::BitAnd })
        );
        assert_eq!(engine.depth(), 0);

        assert_eq!(
            engine.eval_line("2 1.5 and"),
            Err(RpnError::NotInteger { op: Op::BitAnd })
        );
        assert_eq!(engine.depth(), 0);

        assert_eq!(
            engine.eval_line("1.5 2 or"),
            Err(RpnError::NotInteger { op: Op::BitOr })
        );
        assert_eq!(engine.depth(), 0);

        assert_eq!(
            engine.eval_line("1.5 2 xor"),
            Err(RpnError::NotInteger { op: Op::BitXor })
        );
        assert_eq!(engine.depth(), 0);

        assert_eq!(
            engine.eval_line("1.5 2 shl"),
            Err(RpnError::NotInteger { op: Op::Shl })
        );
        assert_eq!(engine.depth(), 0);

        assert_eq!(
            engine.eval_line("1.5 2 shr"),
            Err(RpnError::NotInteger { op: Op::Shr })
        );
        assert_eq!(engine.depth(), 0);

        assert_eq!(
            engine.eval_line("1.5 2 rol"),
            Err(RpnError::NotInteger { op: Op::RotateLeft })
        );
        assert_eq!(engine.depth(), 0);

        assert_eq!(
            engine.eval_line("1.5 2 ror"),
            Err(RpnError::NotInteger {
                op: Op::RotateRight
            })
        );
        assert_eq!(engine.depth(), 0);

        assert_eq!(
            engine.eval_line("1.5 bswap"),
            Err(RpnError::NotInteger { op: Op::ByteFlip })
        );
        assert_eq!(engine.depth(), 0);
    }

    #[test]
    fn test_bitwise_hex_representation() {
        let mut engine = Engine::new();

        // int 1 63 rol hex -> 8000000000000000 (1 rol 63 visto in hex)
        engine.eval_line("int 1 63 rol hex").expect("rol in hex");
        let top = engine.top().expect("top");
        assert_eq!(crate::format_value(&top, engine.base()), "8000000000000000");

        // hex 1 3F rol -> 8000000000000000 (3F hex = 63 dec)
        let mut engine_hex = Engine::new();
        engine_hex.eval_line("hex 1 3F rol").expect("hex 1 3F rol");
        let top_hex = engine_hex.top().expect("top");
        assert_eq!(
            crate::format_value(&top_hex, engine_hex.base()),
            "8000000000000000"
        );

        // int 72623859790382856 bswap hex -> 807060504030201
        // (72623859790382856 decimale = 0x0102030405060708; invertito fa 0x0807060504030201)
        let mut engine_bswap = Engine::new();
        engine_bswap
            .eval_line("int 72623859790382856 bswap hex")
            .expect("bswap in hex");
        let top_bswap = engine_bswap.top().expect("top");
        assert_eq!(
            crate::format_value(&top_bswap, engine_bswap.base()),
            "807060504030201"
        );

        // hex 0102030405060708 bswap -> 807060504030201
        let mut engine_hex_bswap = Engine::new();
        engine_hex_bswap
            .eval_line("hex 0102030405060708 bswap")
            .expect("hex bswap");
        let top_hex_bswap = engine_hex_bswap.top().expect("top");
        assert_eq!(
            crate::format_value(&top_hex_bswap, engine_hex_bswap.base()),
            "807060504030201"
        );
    }

    #[test]
    fn test_bitwise_tokens_shl_shr_and_case() {
        let mut engine = Engine::new();

        // Operatori token << e >>
        engine.eval_line("int 1 4 <<").expect("1 4 <<");
        assert_eq!(engine.top(), Some(Value::Int(16)));

        engine.eval_line("-16 2 >>").expect("-16 2 >>");
        assert_eq!(engine.top(), Some(Value::Int(-4)));

        // Case insensitivity
        engine.eval_line("12 10 AND").expect("AND");
        assert_eq!(engine.top(), Some(Value::Int(8)));

        engine.eval_line("12 10 OR").expect("OR");
        assert_eq!(engine.top(), Some(Value::Int(14)));

        engine.eval_line("12 10 XOR").expect("XOR");
        assert_eq!(engine.top(), Some(Value::Int(6)));

        engine.eval_line("0 NOT").expect("NOT");
        assert_eq!(engine.top(), Some(Value::Int(-1)));

        engine.eval_line("1 4 SHL").expect("SHL");
        assert_eq!(engine.top(), Some(Value::Int(16)));

        engine.eval_line("-16 2 SHR").expect("SHR");
        assert_eq!(engine.top(), Some(Value::Int(-4)));

        engine.eval_line("1 1 ROL").expect("ROL");
        assert_eq!(engine.top(), Some(Value::Int(2)));

        engine.eval_line("2 1 ROR").expect("ROR");
        assert_eq!(engine.top(), Some(Value::Int(1)));

        engine.eval_line("1 BSWAP").expect("BSWAP");
        assert_eq!(
            engine.top(),
            Some(Value::Int(0x0100000000000000_u64 as i64))
        );
    }

    #[test]
    fn test_bitwise_undo() {
        let mut engine = Engine::new();
        engine.eval_line("int 12 10 and").expect("12 10 and");
        assert_eq!(engine.top(), Some(Value::Int(8)));
        assert_eq!(engine.stack(), &[Value::Int(8)]);

        // Annulla l'operazione and
        assert!(engine.undo());
        assert_eq!(engine.stack(), &[Value::Int(12), Value::Int(10)]);

        // Annulla push 10
        assert!(engine.undo());
        assert_eq!(engine.stack(), &[Value::Int(12)]);

        // Annulla push 12
        assert!(engine.undo());
        assert_eq!(engine.stack(), &[]);
    }

    #[test]
    fn test_toggle_bit() {
        let mut engine = Engine::new();

        // 0 bit 63 -> i64::MIN (-9223372036854775808)
        engine.eval_line("int 0 bit 63").expect("0 bit 63");
        assert_eq!(engine.top(), Some(Value::Int(i64::MIN)));
        assert_eq!(engine.stack(), &[Value::Int(i64::MIN)]);

        // Annulla bit 63 -> torna a 0
        assert!(engine.undo());
        assert_eq!(engine.top(), Some(Value::Int(0)));

        // -1 bit 0 -> -2
        engine.eval_line("-1 bit 0").expect("-1 bit 0");
        assert_eq!(engine.top(), Some(Value::Int(-2)));

        // 0 bit 64 -> errore bit fuori scala
        let mut engine_err = Engine::new();
        assert_eq!(
            engine_err.eval_line("int 0 bit 64"),
            Err(RpnError::BadBit {
                token: "bit 64".to_string(),
            })
        );
        // Transazionalità: stack vuoto
        assert_eq!(engine_err.depth(), 0);

        // 1.5 bit 3 -> errore di tipo NotIntegerBit (1.5 è Real)
        let mut engine_real = Engine::new();
        assert_eq!(
            engine_real.eval_line("1.5 bit 3"),
            Err(RpnError::NotIntegerBit)
        );
        assert_eq!(engine_real.depth(), 0);

        // Underflow su stack vuoto
        let mut engine_empty = Engine::new();
        assert_eq!(
            engine_empty.apply_command(Command::ToggleBit(0)),
            Err(RpnError::CommandStackUnderflow {
                command: Command::ToggleBit(0),
                needed: 1,
                found: 0,
            })
        );

        // Errore BadBit se apply_command invocato direttamente con bit >= 64
        let mut engine_direct = Engine::new();
        engine_direct.push(Value::Int(0));
        assert_eq!(
            engine_direct.apply_command(Command::ToggleBit(64)),
            Err(RpnError::BadBit {
                token: "bit 64".to_string(),
            })
        );
    }

    #[test]
    fn test_hp_enter_and_lift_semantics() {
        // 5 enter + -> 10
        let mut e1 = Engine::new();
        e1.eval_line("5 enter +").expect("5 enter +");
        assert_eq!(e1.stack(), &[r(10.0)]);
        assert_eq!(e1.top(), Some(r(10.0)));
        assert!(e1.lift_enabled());

        // 5 enter enter -> tre livelli uguali a 5, cima 5
        let mut e2 = Engine::new();
        e2.eval_line("5 enter enter").expect("5 enter enter");
        assert_eq!(e2.stack(), &[r(5.0), r(5.0), r(5.0)]);
        assert_eq!(e2.top(), Some(r(5.0)));
        assert!(!e2.lift_enabled());

        // 2 enter 3 + -> 5
        let mut e3 = Engine::new();
        e3.eval_line("2 enter 3 +").expect("2 enter 3 +");
        assert_eq!(e3.stack(), &[r(5.0)]);

        // 5 enter 7 -> Y = 5, X = 7 (il 7 sostituisce, non impila)
        let mut e4 = Engine::new();
        e4.eval_line("5 enter 7").expect("5 enter 7");
        assert_eq!(e4.stack(), &[r(5.0), r(7.0)]);
        assert_eq!(e4.top(), Some(r(7.0)));
        assert!(e4.lift_enabled());

        // enter su stack vuoto -> due livelli a 0
        let mut e5 = Engine::new();
        e5.eval_line("enter").expect("enter su stack vuoto");
        assert_eq!(e5.stack(), &[r(0.0), r(0.0)]);
        assert_eq!(e5.top(), Some(r(0.0)));
        assert!(!e5.lift_enabled());

        // enter su stack vuoto in modalità intera -> due livelli a 0 intero
        let mut e6 = Engine::new();
        e6.set_number_mode(NumberMode::Integer);
        e6.eval_line("enter").expect("enter vuoto int");
        assert_eq!(e6.stack(), &[Value::Int(0), Value::Int(0)]);
        assert!(!e6.lift_enabled());

        // In modalità intera: 5 enter 7 -> Y = 5, X = 7
        let mut e7 = Engine::new();
        e7.eval_line("int 5 enter 7").expect("int 5 enter 7");
        assert_eq!(e7.stack(), &[Value::Int(5), Value::Int(7)]);
        assert_eq!(e7.top(), Some(Value::Int(7)));
    }

    #[test]
    fn test_hp_clx_semantics() {
        // 5 clx 7 -> un solo livello: 7 (CLX non lascia il suo 0 sotto)
        let mut e1 = Engine::new();
        e1.eval_line("5 clx 7").expect("5 clx 7");
        assert_eq!(e1.stack(), &[r(7.0)]);
        assert_eq!(e1.top(), Some(r(7.0)));
        assert!(e1.lift_enabled());

        // 5 clx -> cima = 0
        let mut e2 = Engine::new();
        e2.eval_line("5 clx").expect("5 clx");
        assert_eq!(e2.stack(), &[r(0.0)]);
        assert_eq!(e2.top(), Some(r(0.0)));
        assert!(!e2.lift_enabled());

        // clx su stack vuoto -> impila 0 e disabilita il lift
        let mut e3 = Engine::new();
        e3.eval_line("clx").expect("clx vuoto");
        assert_eq!(e3.stack(), &[r(0.0)]);
        assert!(!e3.lift_enabled());

        // clx su stack vuoto in modalità intera -> impila 0 intero
        let mut e4 = Engine::new();
        e4.set_number_mode(NumberMode::Integer);
        e4.eval_line("clx").expect("clx vuoto int");
        assert_eq!(e4.stack(), &[Value::Int(0)]);
        assert!(!e4.lift_enabled());

        // 5 clx 7 in modalità intera -> un solo livello: 7 intero
        let mut e5 = Engine::new();
        e5.eval_line("int 5 clx 7").expect("int 5 clx 7");
        assert_eq!(e5.stack(), &[Value::Int(7)]);
    }

    #[test]
    fn test_hp_lastx_semantics() {
        // Valore iniziale di last_x è 0.0
        let e0 = Engine::new();
        assert_eq!(e0.last_x(), r(0.0));
        assert!(e0.lift_enabled());

        // 2 sqrt lastx -> 2
        let mut e1 = Engine::new();
        e1.eval_line("2 sqrt lastx").expect("2 sqrt lastx");
        assert_eq!(e1.top(), Some(r(2.0)));
        assert_eq!(e1.stack(), &[r(2.0_f64.sqrt()), r(2.0)]);

        // 2 3 + lastx -> 3
        let mut e2 = Engine::new();
        e2.eval_line("2 3 + lastx").expect("2 3 + lastx");
        assert_eq!(e2.top(), Some(r(3.0)));
        assert_eq!(e2.stack(), &[r(5.0), r(3.0)]);

        // 2 enter 3 + lastx -> 3
        let mut e3 = Engine::new();
        e3.eval_line("2 enter 3 + lastx")
            .expect("2 enter 3 + lastx");
        assert_eq!(e3.top(), Some(r(3.0)));
        assert_eq!(e3.stack(), &[r(5.0), r(3.0)]);

        // 2 sqrt clx lastx -> 2 (CLX non tocca LAST X)
        let mut e4 = Engine::new();
        e4.eval_line("2 sqrt clx lastx").expect("2 sqrt clx lastx");
        assert_eq!(e4.top(), Some(r(2.0)));
        assert_eq!(e4.stack(), &[r(0.0), r(2.0)]);

        // 2 3 swap lastx -> 0: nessuna funzione numerica è ancora stata eseguita
        let mut e5 = Engine::new();
        e5.eval_line("2 3 swap lastx").expect("2 3 swap lastx");
        assert_eq!(e5.top(), Some(r(0.0)));
        assert_eq!(e5.stack(), &[r(3.0), r(2.0), r(0.0)]);

        // Operazioni di manipolazione dello stack non toccano LAST X (mentre abilitano il sollevamento, Fase 8l)
        let mut e6 = Engine::new();
        e6.eval_line("10 2 -").expect("10 2 -");
        assert_eq!(e6.last_x(), r(2.0));
        e6.eval_line("dup drop").expect("dup drop");
        assert_eq!(e6.last_x(), r(2.0));
        e6.eval_line("dup rd ru drop").expect("rotazioni stack");
        assert_eq!(e6.last_x(), r(2.0));

        // Registri sto/rcl non toccano LAST X
        e6.eval_line("sto 0 rcl 0").expect("sto rcl");
        assert_eq!(e6.last_x(), r(2.0));

        // Conversioni di modalità preservano last_x
        e6.set_number_mode(NumberMode::Integer);
        assert_eq!(e6.last_x(), Value::Int(2));
        e6.set_number_mode(NumberMode::Real);
        assert_eq!(e6.last_x(), r(2.0));
    }

    #[test]
    fn test_hp_dup_remains_available() {
        let mut engine = Engine::new();
        engine.eval_line("5 dup").expect("5 dup");
        assert_eq!(engine.stack(), &[r(5.0), r(5.0)]);

        // dup di un intero resta intero
        let mut engine_int = Engine::new();
        engine_int.eval_line("int 5 dup").expect("int 5 dup");
        assert_eq!(engine_int.stack(), &[Value::Int(5), Value::Int(5)]);
    }

    #[test]
    fn test_hp_undo_covers_lift_and_lastx() {
        let mut engine = Engine::new();

        // 1. Undo dopo enter ripristina lift_enabled = true
        engine.push_number(r(5.0));
        assert!(engine.lift_enabled());
        engine.apply(Op::Enter).expect("enter");
        assert_eq!(engine.stack(), &[r(5.0), r(5.0)]);
        assert!(!engine.lift_enabled());

        assert!(engine.undo());
        assert_eq!(engine.stack(), &[r(5.0)]);
        assert!(engine.lift_enabled());
        // Se ora impiliamo un numero, deve impilare e non sovrascrivere
        engine.push_number(r(7.0));
        assert_eq!(engine.stack(), &[r(5.0), r(7.0)]);

        // 2. Undo dopo clx ripristina lift_enabled e il valore originale di X
        let mut engine_clx = Engine::new();
        engine_clx.push_number(r(42.0));
        engine_clx.apply(Op::ClearX).expect("clx");
        assert_eq!(engine_clx.stack(), &[r(0.0)]);
        assert!(!engine_clx.lift_enabled());

        assert!(engine_clx.undo());
        assert_eq!(engine_clx.stack(), &[r(42.0)]);
        assert!(engine_clx.lift_enabled());
        engine_clx.push_number(r(99.0));
        assert_eq!(engine_clx.stack(), &[r(42.0), r(99.0)]);

        // 3. Undo dopo operazione numerica ripristina last_x
        let mut engine_num = Engine::new();
        assert_eq!(engine_num.last_x(), r(0.0));
        engine_num.eval_line("10 4 +").expect("10 4 +");
        assert_eq!(engine_num.last_x(), r(4.0));

        assert!(engine_num.undo());
        assert_eq!(engine_num.last_x(), r(0.0));
        assert_eq!(engine_num.stack(), &[r(10.0), r(4.0)]);
    }

    #[test]
    fn test_hp_push_number_method() {
        let mut engine = Engine::new();
        assert!(engine.lift_enabled());

        // push_number con lift abilitato impila
        engine.push_number(r(1.0));
        engine.push_number(r(2.0));
        assert_eq!(engine.stack(), &[r(1.0), r(2.0)]);

        // Simuliamo lift disabilitato (come dopo enter)
        engine.apply(Op::Enter).expect("enter");
        assert_eq!(engine.stack(), &[r(1.0), r(2.0), r(2.0)]);
        assert!(!engine.lift_enabled());

        // push_number ora sostituisce la cima e riabilita lift
        engine.push_number(r(3.0));
        assert_eq!(engine.stack(), &[r(1.0), r(2.0), r(3.0)]);
        assert!(engine.lift_enabled());

        // push() grezzo invece impila sempre e non tocca lift_enabled
        engine.apply(Op::ClearX).expect("clx");
        assert!(!engine.lift_enabled());
        engine.push(r(100.0));
        assert_eq!(engine.stack(), &[r(1.0), r(2.0), r(0.0), r(100.0)]);
        assert!(!engine.lift_enabled());
    }

    #[test]
    fn test_hp_lift_rule_phase_8l() {
        // 1. 5 enter swap 3 -> [5, 5, 3] (profondità 3: swap riabilita, 3 impila)
        let mut e1 = Engine::new();
        e1.eval_line("5 enter swap 3").expect("5 enter swap 3");
        assert_eq!(e1.stack().len(), 3);
        assert_eq!(e1.stack(), &[r(5.0), r(5.0), r(3.0)]);
        assert!(e1.lift_enabled());

        // 2. 5 enter drop 3 -> [5, 3] (profondità 2: drop toglie la cima e riabilita)
        let mut e2 = Engine::new();
        e2.eval_line("5 enter drop 3").expect("5 enter drop 3");
        assert_eq!(e2.stack().len(), 2);
        assert_eq!(e2.stack(), &[r(5.0), r(3.0)]);
        assert!(e2.lift_enabled());

        // 3a. 5 clx 3 -> [3] (profondità 1: clx disabilita e il 3 scrive sopra il livello azzerato)
        let mut e3a = Engine::new();
        e3a.eval_line("5 clx 3").expect("5 clx 3");
        assert_eq!(e3a.stack().len(), 1);
        assert_eq!(e3a.stack(), &[r(3.0)]);
        assert!(e3a.lift_enabled());

        // 3b. 5 enter clx 3 -> [5, 3] (profondità 2: enter duplica [5, 5], clx azzera X [5, 0] e disabilita, 3 scrive sopra [5, 3])
        let mut e3b = Engine::new();
        e3b.eval_line("5 enter clx 3").expect("5 enter clx 3");
        assert_eq!(e3b.stack().len(), 2);
        assert_eq!(e3b.stack(), &[r(5.0), r(3.0)]);
        assert!(e3b.lift_enabled());

        // 4. 5 enter 3 -> [5, 3] (profondità 2: enter disabilita, 3 scrive sopra la cima duplicata)
        let mut e4 = Engine::new();
        e4.eval_line("5 enter 3").expect("5 enter 3");
        assert_eq!(e4.stack().len(), 2);
        assert_eq!(e4.stack(), &[r(5.0), r(3.0)]);
        assert!(e4.lift_enabled());

        // 5. 2 3 + 7 -> [5, 7] (profondità 2: operazione riabilita, 7 impila)
        let mut e5 = Engine::new();
        e5.eval_line("2 3 + 7").expect("2 3 + 7");
        assert_eq!(e5.stack().len(), 2);
        assert_eq!(e5.stack(), &[r(5.0), r(7.0)]);
        assert!(e5.lift_enabled());

        // 6. 1 2 3 4 5 6 7 8 9 10 -> 10 livelli [1..10], swap scambia cima (9) e sottocima (10)
        let mut e6 = Engine::new();
        e6.eval_line("1 2 3 4 5 6 7 8 9 10").expect("1..10");
        assert_eq!(e6.stack().len(), 10);
        assert_eq!(
            e6.stack(),
            &[
                r(1.0),
                r(2.0),
                r(3.0),
                r(4.0),
                r(5.0),
                r(6.0),
                r(7.0),
                r(8.0),
                r(9.0),
                r(10.0)
            ]
        );
        e6.apply(Op::Swap).expect("swap");
        assert_eq!(e6.stack().len(), 10);
        assert_eq!(e6.top(), Some(r(9.0)));
        assert_eq!(e6.stack()[8], r(10.0));
        assert!(e6.lift_enabled());

        // 7. Altre operazioni stack prima neutre ora riabilitano: dup, rd, ru
        let mut e7_dup = Engine::new();
        e7_dup.eval_line("5 enter dup 3").expect("5 enter dup 3");
        assert_eq!(e7_dup.stack().len(), 4);
        assert_eq!(e7_dup.stack(), &[r(5.0), r(5.0), r(5.0), r(3.0)]);

        let mut e7_rd = Engine::new();
        e7_rd.eval_line("5 enter rd 3").expect("5 enter rd 3");
        assert_eq!(e7_rd.stack().len(), 3);
        assert_eq!(e7_rd.stack(), &[r(5.0), r(5.0), r(3.0)]);

        let mut e7_ru = Engine::new();
        e7_ru.eval_line("5 enter ru 3").expect("5 enter ru 3");
        assert_eq!(e7_ru.stack().len(), 3);
        assert_eq!(e7_ru.stack(), &[r(5.0), r(5.0), r(3.0)]);

        // 8. Comandi con argomento (sto, rcl) riabilitano il lift
        let mut e8 = Engine::new();
        e8.eval_line("5 enter sto 0 3").expect("5 enter sto 0 3");
        assert_eq!(e8.stack().len(), 3);
        assert_eq!(e8.stack(), &[r(5.0), r(5.0), r(3.0)]);
    }

    #[test]
    fn test_phase_8q_operations() {
        // 1. Motore: casi esatti
        let mut e = Engine::new();
        e.eval_line("5 2 ncr").expect("5 2 ncr");
        assert_eq!(e.top(), Some(Value::Int(10)));

        let mut e = Engine::new();
        e.eval_line("5 2 npr").expect("5 2 npr");
        assert_eq!(e.top(), Some(Value::Int(20)));

        let mut e = Engine::new();
        e.eval_line("7 3 mod").expect("7 3 mod");
        assert_eq!(e.top(), Some(Value::Int(1)));

        let mut e = Engine::new();
        e.eval_line("-7 3 mod").expect("-7 3 mod");
        assert_eq!(e.top(), Some(Value::Int(2)));

        let mut e = Engine::new();
        e.eval_line("50 200 dpct").expect("50 200 dpct");
        assert_eq!(e.top(), Some(Value::Real(300.0)));

        let mut e = Engine::new();
        e.eval_line("200 50 dpct").expect("200 50 dpct");
        assert_eq!(e.top(), Some(Value::Real(-75.0)));

        // 2. Errori di dominio
        let mut e = Engine::new();
        assert_eq!(e.eval_line("5 7 ncr"), Err(RpnError::DomainError));
        assert_eq!(e.eval_line("-5 2 ncr"), Err(RpnError::DomainError));
        assert_eq!(e.eval_line("5 -2 ncr"), Err(RpnError::DomainError));
        assert_eq!(e.eval_line("5 7 npr"), Err(RpnError::DomainError));
        assert_eq!(e.eval_line("-5 2 npr"), Err(RpnError::DomainError));

        // 3. Divisione per zero
        let mut e = Engine::new();
        assert_eq!(e.eval_line("5 0 mod"), Err(RpnError::DivisionByZero));
        assert_eq!(e.eval_line("0 50 dpct"), Err(RpnError::DivisionByZero));

        // 4. Operandi non interi
        let mut e = Engine::new();
        assert_eq!(
            e.eval_line("1.5 2 mod"),
            Err(RpnError::NotInteger { op: Op::Mod })
        );
        assert_eq!(
            e.eval_line("2 1.5 mod"),
            Err(RpnError::NotInteger { op: Op::Mod })
        );
        assert_eq!(
            e.eval_line("1.5 2 ncr"),
            Err(RpnError::NotInteger { op: Op::Comb })
        );
        assert_eq!(
            e.eval_line("1.5 2 npr"),
            Err(RpnError::NotInteger { op: Op::Perm })
        );

        // 5. last_x, undo e sollevamento per ciascuna operazione
        // ncr:
        let mut e = Engine::new();
        e.eval_line("5 2 ncr").expect("5 2 ncr");
        assert_eq!(e.top(), Some(Value::Int(10)));
        assert_eq!(e.last_x(), Value::Real(2.0));
        assert!(e.lift_enabled());
        e.eval_line("lastx").expect("lastx");
        assert_eq!(e.stack(), &[Value::Int(10), Value::Real(2.0)]);
        assert!(e.undo());
        assert_eq!(e.stack(), &[Value::Int(10)]);
        assert!(e.undo());
        assert_eq!(e.stack(), &[Value::Real(5.0), Value::Real(2.0)]);

        // npr:
        let mut e = Engine::new();
        e.eval_line("5 2 npr").expect("5 2 npr");
        assert_eq!(e.top(), Some(Value::Int(20)));
        assert_eq!(e.last_x(), Value::Real(2.0));
        assert!(e.lift_enabled());
        e.eval_line("3").expect("push 3");
        assert_eq!(e.stack(), &[Value::Int(20), Value::Real(3.0)]);
        assert!(e.undo());
        assert_eq!(e.stack(), &[Value::Int(20)]);
        assert!(e.undo());
        assert_eq!(e.stack(), &[Value::Real(5.0), Value::Real(2.0)]);

        // mod:
        let mut e = Engine::new();
        e.eval_line("7 3 mod").expect("7 3 mod");
        assert_eq!(e.top(), Some(Value::Int(1)));
        assert_eq!(e.last_x(), Value::Real(3.0));
        assert!(e.lift_enabled());
        assert!(e.undo());
        assert_eq!(e.stack(), &[Value::Real(7.0), Value::Real(3.0)]);

        // dpct:
        let mut e = Engine::new();
        e.eval_line("50 200 dpct").expect("50 200 dpct");
        assert_eq!(e.top(), Some(Value::Real(300.0)));
        assert_eq!(e.last_x(), Value::Real(200.0));
        assert!(e.lift_enabled());
        assert!(e.undo());
        assert_eq!(e.stack(), &[Value::Real(50.0), Value::Real(200.0)]);

        // 6. Traboccamento: calcolo esatto finché sta in i64, virgola mobile se supera
        // nPr: 20! sta in i64, 21! supera i64
        let mut e = Engine::new();
        e.eval_line("20 20 npr").expect("20 20 npr");
        assert_eq!(e.top(), Some(Value::Int(2432902008176640000)));

        let mut e = Engine::new();
        e.eval_line("21 21 npr").expect("21 21 npr");
        match e.top() {
            Some(Value::Real(v)) => {
                assert!((v - 5.109094217170944e19).abs() / v < 1e-12);
            }
            other => panic!("Previsto Real per 21 21 npr ma ottenuto {:?}", other),
        }

        // nCr: C(62, 31) sta in i64, C(67, 33) supera i64
        let mut e = Engine::new();
        e.eval_line("62 31 ncr").expect("62 31 ncr");
        assert_eq!(e.top(), Some(Value::Int(465428353255261088)));

        let mut e = Engine::new();
        e.eval_line("67 33 ncr").expect("67 33 ncr");
        match e.top() {
            Some(Value::Real(v)) => {
                assert!((v - 1.4226520737621574e19).abs() / v < 1e-12);
            }
            other => panic!("Previsto Real per 67 33 ncr ma ottenuto {:?}", other),
        }

        let mut e = Engine::new();
        e.eval_line("100 50 ncr").expect("100 50 ncr");
        match e.top() {
            Some(Value::Real(v)) => {
                assert!((v - 1.0089134454556415e29).abs() / v < 1e-12);
            }
            other => panic!("Previsto Real per 100 50 ncr ma ottenuto {:?}", other),
        }

        // 7. In modo intero
        let mut e = Engine::new();
        e.eval_line("int 7 3 mod").expect("int 7 3 mod");
        assert_eq!(e.top(), Some(Value::Int(1)));
        let mut e = Engine::new();
        e.eval_line("int -7 3 mod").expect("int -7 3 mod");
        assert_eq!(e.top(), Some(Value::Int(2)));
        let mut e = Engine::new();
        e.eval_line("int 5 2 ncr").expect("int 5 2 ncr");
        assert_eq!(e.top(), Some(Value::Int(10)));
        let mut e = Engine::new();
        e.eval_line("int 5 2 npr").expect("int 5 2 npr");
        assert_eq!(e.top(), Some(Value::Int(20)));
    }

    #[test]
    fn test_display_style_engine_and_eval_line() {
        let mut engine = Engine::new();
        assert_eq!(
            engine.display_style(),
            DisplayStyle {
                format: DisplayFormat::Norm,
                decimals: 4,
                max_denominator: 1000,
            }
        );

        engine.eval_line("1 3 /").expect("1 3 /");
        assert_eq!(
            engine.format_value(&engine.top().unwrap()),
            "0.3333333333333333"
        );

        // fix 2
        engine.eval_line("fix 2").expect("fix 2");
        assert_eq!(
            engine.display_style(),
            DisplayStyle {
                format: DisplayFormat::Fix,
                decimals: 2,
                max_denominator: 1000,
            }
        );
        assert_eq!(engine.format_value(&engine.top().unwrap()), "0.33");

        // sci 3
        engine.eval_line("sci 3").expect("sci 3");
        assert_eq!(
            engine.display_style(),
            DisplayStyle {
                format: DisplayFormat::Sci,
                decimals: 3,
                max_denominator: 1000,
            }
        );
        assert_eq!(engine.format_value(&engine.top().unwrap()), "3.333e-1");

        // eng 4
        engine.eval_line("eng 4").expect("eng 4");
        assert_eq!(
            engine.display_style(),
            DisplayStyle {
                format: DisplayFormat::Eng,
                decimals: 4,
                max_denominator: 1000,
            }
        );
        assert_eq!(engine.format_value(&engine.top().unwrap()), "333.3333e-3");

        // frac 1000
        engine.eval_line("frac 1000").expect("frac 1000");
        assert_eq!(
            engine.display_style(),
            DisplayStyle {
                format: DisplayFormat::Frac,
                decimals: 4,
                max_denominator: 1000,
            }
        );
        assert_eq!(engine.format_value(&engine.top().unwrap()), "1/3");

        // norm (preserva i decimali impostati e max_denominator)
        engine.eval_line("norm").expect("norm");
        assert_eq!(
            engine.display_style(),
            DisplayStyle {
                format: DisplayFormat::Norm,
                decimals: 4,
                max_denominator: 1000,
            }
        );
        assert_eq!(
            engine.format_value(&engine.top().unwrap()),
            "0.3333333333333333"
        );
    }

    #[test]
    fn test_display_style_not_in_undo() {
        let mut engine = Engine::new();
        engine.eval_line("10").expect("10");
        engine.eval_line("20").expect("20");
        assert_eq!(engine.stack().len(), 2);

        // Cambio impostazione: fix 2
        engine.eval_line("fix 2").expect("fix 2");
        assert_eq!(engine.display_style().format, DisplayFormat::Fix);
        assert_eq!(engine.display_style().decimals, 2);

        // Undo annulla l'inserimento di 20, MA non altera display_style
        assert!(engine.undo());
        assert_eq!(engine.stack().len(), 1);
        assert_eq!(engine.top(), Some(Value::Real(10.0)));
        assert_eq!(engine.display_style().format, DisplayFormat::Fix);
        assert_eq!(engine.display_style().decimals, 2);
    }

    #[test]
    fn test_eval_line_bad_decimals_transactional() {
        let mut engine = Engine::new();
        engine.eval_line("10 20 +").expect("10 20 +");
        assert_eq!(engine.stack(), &[Value::Real(30.0)]);

        let err = engine.eval_line("fix 10").unwrap_err();
        assert_eq!(
            err,
            RpnError::BadDecimals {
                token: "fix 10".to_string()
            }
        );
        // Lo stato non è cambiato
        assert_eq!(engine.stack(), &[Value::Real(30.0)]);
        assert_eq!(engine.display_style().format, DisplayFormat::Norm);
    }

    // =========================================================================
    // Test Fase 8t: conversioni gradi/ore ↔ minuti/secondi (→HMS e →H)
    // =========================================================================

    #[test]
    fn test_phase_8t_numeric_property_consumes_x() {
        let mut engine = Engine::new();
        engine.eval_line("10 20 1.5").expect("setup");
        assert_eq!(engine.stack().len(), 3);

        // hms consuma X (1.5) e mette il risultato in X (1.30), lasciando Y e Z invariati
        engine.eval_line("hms").expect("hms");
        assert_eq!(engine.stack().len(), 3);
        assert_eq!(engine.stack()[0], Value::Real(10.0));
        assert_eq!(engine.stack()[1], Value::Real(20.0));
        assert_eq!(engine.stack()[2], Value::Real(1.30));

        // h consuma X (1.30) e mette il risultato in X (1.5), lasciando Y e Z invariati
        engine.eval_line("h").expect("h");
        assert_eq!(engine.stack().len(), 3);
        assert_eq!(engine.stack()[0], Value::Real(10.0));
        assert_eq!(engine.stack()[1], Value::Real(20.0));
        assert_eq!(engine.stack()[2], Value::Real(1.5));
    }

    #[test]
    fn test_phase_8t_numeric_property_writes_last_x() {
        let mut engine = Engine::new();
        engine.eval_line("1.5").expect("setup");
        assert_eq!(engine.last_x(), Value::Real(0.0));

        // hms scrive in last_x il valore di X precedente (1.5)
        engine.eval_line("hms").expect("hms");
        assert_eq!(engine.last_x(), Value::Real(1.5));
        assert_eq!(engine.top(), Some(Value::Real(1.30)));

        // h scrive in last_x il valore di X precedente (1.30)
        engine.eval_line("h").expect("h");
        assert_eq!(engine.last_x(), Value::Real(1.30));
        assert_eq!(engine.top(), Some(Value::Real(1.5)));
    }

    #[test]
    fn test_phase_8t_numeric_property_enables_lift() {
        let mut engine = Engine::new();
        // enter disabilita il sollevamento (regola di 8l)
        engine.eval_line("5 enter").expect("5 enter");
        assert!(!engine.lift_enabled());

        // hms (essendo funzione numerica) riabilita il sollevamento dello stack
        engine.eval_line("hms").expect("hms");
        assert!(engine.lift_enabled());

        // Poiché il sollevamento è abilitato, il numero successivo impila (lift) anziché sovrascrivere
        engine.push_number(Value::Real(7.0));
        assert_eq!(engine.stack().len(), 3);
        assert_eq!(engine.top(), Some(Value::Real(7.0)));

        // Analogamente per 'h'
        engine.eval_line("enter").expect("enter");
        assert!(!engine.lift_enabled());
        engine.eval_line("h").expect("h");
        assert!(engine.lift_enabled());
        engine.push_number(Value::Real(9.0));
        assert_eq!(engine.top(), Some(Value::Real(9.0)));
    }

    #[test]
    fn test_phase_8t_real_outputs() {
        let mut engine = Engine::new();

        // 1.5 ->HMS = 1.30 (1 ora e 30 minuti)
        engine.eval_line("1.5 hms").expect("1.5 hms");
        assert_eq!(engine.top(), Some(Value::Real(1.30)));

        // 1.30 ->H = 1.5
        engine.eval_line("1.30 h").expect("1.30 h");
        assert_eq!(engine.top(), Some(Value::Real(1.5)));

        // 1.75 ->HMS = 1.45 (1 ora e 45 minuti)
        engine.eval_line("1.75 hms").expect("1.75 hms");
        assert_eq!(engine.top(), Some(Value::Real(1.45)));

        // 1.45 ->H = 1.75
        engine.eval_line("1.45 h").expect("1.45 h");
        let top = engine.top().unwrap().as_f64();
        assert!((top - 1.75).abs() < 1e-12);

        // 12.3459 ->H: 12 + 34/60 + 59/3600 = 12.583055555555555...
        engine.eval_line("12.3459 h").expect("12.3459 h");
        let dec_59 = engine.top().unwrap().as_f64();
        let expected_59 = 12.0 + 34.0 / 60.0 + 59.0 / 3600.0;
        assert!((dec_59 - expected_59).abs() < 1e-12);

        // 12.583055555555555 ->HMS = 12.3459
        engine.eval_line("hms").expect("back to hms");
        let hms_59 = engine.top().unwrap().as_f64();
        assert!((hms_59 - 12.3459).abs() < 1e-12);

        // 12.582222222222222 (12° 34' 56") ->HMS = 12.3456
        engine.clear();
        let dec_56 = 12.0 + 34.0 / 60.0 + 56.0 / 3600.0;
        engine.push(Value::Real(dec_56));
        engine.eval_line("hms").expect("dec_56 hms");
        let hms_56 = engine.top().unwrap().as_f64();
        assert!((hms_56 - 12.3456).abs() < 1e-12);

        // 12.5822222222 con 10 decimali ->HMS = 12.345599999992002...
        engine.clear();
        engine
            .eval_line("12.5822222222 hms")
            .expect("12.5822222222 hms");
        let val_real = engine.top().unwrap().as_f64();
        assert!((val_real - 12.345599999992002).abs() < 1e-11);
    }

    #[test]
    fn test_phase_8t_rollover_and_rounding() {
        let mut engine = Engine::new();

        // Riporto in ->H: 1.5960 ha 59 minuti e 60 secondi -> 2.0 ore
        engine.eval_line("1.5960 h").expect("1.5960 h");
        assert_eq!(engine.top(), Some(Value::Real(2.0)));

        // Riporto in ->HMS: valore con secondi al limite dei 60 (es. 1.99999999999999)
        // Il riporto a cascata fa salire i secondi a 0, i minuti da 59 a 0 e le ore da 1 a 2.00,
        // garantendo che NON venga mai prodotto 1.5960.
        engine.clear();
        engine
            .eval_line("1.99999999999999 hms")
            .expect("rollover hms");
        assert_eq!(engine.top(), Some(Value::Real(2.0)));

        // 1.999999 ->HMS reale (0.999999 * 3600 = 3599.9964 s = 59m 59.9964s -> 1.59599964)
        engine.clear();
        engine.eval_line("1.999999 hms").expect("1.999999 hms");
        let val_1999999 = engine.top().unwrap().as_f64();
        assert!((val_1999999 - 1.59599964).abs() < 1e-8);

        // E roundtrip di 1.59599964 ->H torna esattamente a 1.999999
        engine.eval_line("h").expect("back to h");
        let back = engine.top().unwrap().as_f64();
        assert!((back - 1.999999).abs() < 1e-12);
    }

    #[test]
    fn test_phase_8t_negative_values() {
        let mut engine = Engine::new();

        // -1.5 ->HMS = -1.30
        engine.eval_line("-1.5 hms").expect("-1.5 hms");
        assert_eq!(engine.top(), Some(Value::Real(-1.30)));

        // -1.30 ->H = -1.5
        engine.eval_line("h").expect("-1.30 h");
        assert_eq!(engine.top(), Some(Value::Real(-1.5)));

        // -1.5960 ->H = -2.0
        engine.eval_line("-1.5960 h").expect("-1.5960 h");
        assert_eq!(engine.top(), Some(Value::Real(-2.0)));

        // -1.99999999999999 ->HMS = -2.0
        engine
            .eval_line("-1.99999999999999 hms")
            .expect("neg rollover");
        assert_eq!(engine.top(), Some(Value::Real(-2.0)));
    }

    #[test]
    fn test_phase_8t_roundtrip_with_declared_tolerance() {
        // Tolleranza dichiarata:
        // 1 secondo d'arco / di tempo equivale a 1/3600 ore = circa 2.777777777777778e-4.
        // Poiché il motore conserva i secondi frazionari in floating-point a 64 bit,
        // la precisione del roundtrip x ->HMS ->H è nell'ordine di 1e-11, ampiamente
        // entro la precisione del secondo richiesta dalla semantica.
        let tol = 1e-11;

        let test_values = [
            0.0,
            0.5,
            1.0,
            1.25,
            1.5,
            1.75,
            12.345678,
            45.987654321,
            123.456,
            -0.5,
            -1.75,
            -12.345678,
            -89.12345,
        ];

        let mut engine = Engine::new();
        for &x in &test_values {
            engine.clear();
            engine.push(Value::Real(x));
            engine.eval_line("hms h").expect("roundtrip");
            let result = engine.top().unwrap().as_f64();
            let diff = (result - x).abs();
            assert!(
                diff < tol,
                "Fallito roundtrip per x = {x}: risultato = {result}, diff = {diff} >= {tol}"
            );
        }
    }

    #[test]
    fn test_phase_8t_non_finite_values_no_panic() {
        let mut engine = Engine::new();

        // 1000 exp -> +inf; +inf hms -> +inf, +inf h -> +inf
        engine.eval_line("1000 exp").expect("1000 exp");
        assert!(engine.top().unwrap().as_f64().is_infinite());

        engine.eval_line("hms").expect("inf hms");
        let top = engine.top().unwrap().as_f64();
        assert!(top.is_infinite() && top.is_sign_positive());

        engine.eval_line("h").expect("inf h");
        let top = engine.top().unwrap().as_f64();
        assert!(top.is_infinite() && top.is_sign_positive());

        // 1000 exp neg -> -inf
        engine.clear();
        engine.eval_line("1000 exp neg").expect("-inf");
        engine.eval_line("hms").expect("-inf hms");
        let top = engine.top().unwrap().as_f64();
        assert!(top.is_infinite() && top.is_sign_negative());

        engine.eval_line("h").expect("-inf h");
        let top = engine.top().unwrap().as_f64();
        assert!(top.is_infinite() && top.is_sign_negative());

        // -1 sqrt -> NaN
        engine.clear();
        engine.eval_line("-1 sqrt").expect("-1 sqrt");
        engine.eval_line("hms").expect("nan hms");
        assert!(engine.top().unwrap().as_f64().is_nan());

        engine.eval_line("h").expect("nan h");
        assert!(engine.top().unwrap().as_f64().is_nan());
    }

    #[test]
    fn test_phase_8t_undo() {
        let mut engine = Engine::new();
        engine.eval_line("1.5 hms").expect("1.5 hms");
        assert_eq!(engine.top(), Some(Value::Real(1.30)));

        // Undo ripristina 1.5
        assert!(engine.undo());
        assert_eq!(engine.top(), Some(Value::Real(1.5)));

        // Con h
        engine.eval_line("1.30 h").expect("1.30 h");
        assert_eq!(engine.top(), Some(Value::Real(1.5)));
        assert!(engine.undo());
        assert_eq!(engine.top(), Some(Value::Real(1.30)));
    }

    #[test]
    fn test_phase_8u_percent_exact_cases() {
        let mut engine = Engine::new();

        // 1. 200 10 % -> [200, 20], cima 20 (Y sopravvive)
        engine.eval_line("200 10 %").expect("200 10 %");
        assert_eq!(engine.top(), Some(Value::Real(20.0)));
        assert_eq!(
            engine.stack(),
            &[Value::Real(200.0), Value::Real(20.0)],
            "200 10 % deve lasciare [200, 20]"
        );

        // 2. 50 10 % -> [50, 5], cima 5
        engine.clear();
        engine.eval_line("50 10 %").expect("50 10 %");
        assert_eq!(engine.top(), Some(Value::Real(5.0)));
        assert_eq!(engine.stack(), &[Value::Real(50.0), Value::Real(5.0)]);

        // 3. modo intero: 200 10 % -> [200, 20], cima 20
        engine.clear();
        engine.eval_line("int 200 10 %").expect("int 200 10 %");
        assert_eq!(engine.top(), Some(Value::Int(20)));
        assert_eq!(engine.stack(), &[Value::Int(200), Value::Int(20)]);

        // 4. modo intero: 7 50 % -> [7, 3], cima 3 (7 * 50 / 100 = 350 / 100 = 3.5 -> 3 troncato)
        engine.clear();
        engine.eval_line("int 7 50 %").expect("int 7 50 %");
        assert_eq!(engine.top(), Some(Value::Int(3)));
        assert_eq!(engine.stack(), &[Value::Int(7), Value::Int(3)]);

        // 5. modo intero con negativi: -7 50 % -> [-7, -3] (troncamento verso zero)
        engine.clear();
        engine.eval_line("int -7 50 %").expect("int -7 50 %");
        assert_eq!(engine.top(), Some(Value::Int(-3)));
        assert_eq!(engine.stack(), &[Value::Int(-7), Value::Int(-3)]);

        // 6. 2 3 + 50 % -> [5, 2.5], cima 2.5
        let mut engine_real = Engine::new();
        engine_real.eval_line("2 3 + 50 %").expect("2 3 + 50 %");
        assert_eq!(engine_real.top(), Some(Value::Real(2.5)));
        assert_eq!(engine_real.stack(), &[Value::Real(5.0), Value::Real(2.5)]);

        // 7. 200 10 % 5 % -> [200, 20, 1] (200 10 % lascia [200, 20], poi il 5% di 20 è 1 su [200, 20, 1])
        engine_real.clear();
        engine_real.eval_line("200 10 % 5 %").expect("200 10 % 5 %");
        assert_eq!(engine_real.top(), Some(Value::Real(1.0)));
        assert_eq!(
            engine_real.stack(),
            &[Value::Real(200.0), Value::Real(20.0), Value::Real(1.0)]
        );

        // 8. 200 10 % % -> [200, 40] (seconda percentuale calcolata sul 200 ancora in Y)
        engine_real.clear();
        engine_real.eval_line("200 10 % %").expect("200 10 % %");
        assert_eq!(engine_real.top(), Some(Value::Real(40.0)));
        assert_eq!(
            engine_real.stack(),
            &[Value::Real(200.0), Value::Real(40.0)]
        );

        // 9. Idioma dell'aumento: 200 10 % + -> [220]
        engine_real.clear();
        engine_real.eval_line("200 10 % +").expect("200 10 % +");
        assert_eq!(engine_real.top(), Some(Value::Real(220.0)));
        assert_eq!(engine_real.stack(), &[Value::Real(220.0)]);

        // 10. Idioma dell'aumento: 2 3 + 50 % + -> [7.5]
        engine_real.clear();
        engine_real.eval_line("2 3 + 50 % +").expect("2 3 + 50 % +");
        assert_eq!(engine_real.top(), Some(Value::Real(7.5)));
        assert_eq!(engine_real.stack(), &[Value::Real(7.5)]);
    }

    #[test]
    fn test_phase_8u_lastx_and_lift() {
        let mut engine = Engine::new();

        // 2 3 + 50 % lastx -> [5.0, 2.5, 50.0], cima 50
        engine
            .eval_line("2 3 + 50 % lastx")
            .expect("2 3 + 50 % lastx");
        assert_eq!(engine.top(), Some(Value::Real(50.0)));
        assert_eq!(
            engine.stack(),
            &[Value::Real(5.0), Value::Real(2.5), Value::Real(50.0)],
            "Stack deve contenere [5.0, 2.5, 50.0]"
        );
        assert_eq!(engine.last_x(), Value::Real(50.0));

        // Il sollevamento deve essere abilitato dopo %: il numero successivo impila e non sovrascrive
        assert!(engine.lift_enabled());
        engine.eval_line("7").expect("push 7");
        assert_eq!(
            engine.stack(),
            &[
                Value::Real(5.0),
                Value::Real(2.5),
                Value::Real(50.0),
                Value::Real(7.0)
            ]
        );

        // Modo intero: lastx dopo %
        let mut engine_int = Engine::new();
        engine_int
            .eval_line("int 200 10 % lastx")
            .expect("int 200 10 % lastx");
        assert_eq!(engine_int.top(), Some(Value::Int(10)));
        assert_eq!(
            engine_int.stack(),
            &[Value::Int(200), Value::Int(20), Value::Int(10)]
        );
        assert_eq!(engine_int.last_x(), Value::Int(10));

        // LAST X in 200 10 % lastx è il valore che era in X (10), non il 200
        let mut engine_check_lastx = Engine::new();
        engine_check_lastx
            .eval_line("200 10 % lastx")
            .expect("200 10 % lastx");
        assert_eq!(engine_check_lastx.top(), Some(Value::Real(10.0)));
        assert_eq!(
            engine_check_lastx.stack(),
            &[Value::Real(200.0), Value::Real(20.0), Value::Real(10.0)]
        );
        assert_eq!(engine_check_lastx.last_x(), Value::Real(10.0));
    }

    #[test]
    fn test_phase_8u_arity_and_stack_consumption() {
        let mut engine = Engine::new();

        // Fase 8u2: % richiede 2 operandi ma ne consuma 1 (Y sopravvive, X sostituito):
        // 200 10 % lascia [200.0, 20.0] (lunghezza 2)
        engine.eval_line("200 10 %").expect("200 10 %");
        assert_eq!(engine.stack().len(), 2);
        assert_eq!(engine.stack(), &[Value::Real(200.0), Value::Real(20.0)]);

        // '5 %' (un solo elemento presente) fallisce con carenza di stack: richiesti 2, presenti 1
        let mut engine_underflow = Engine::new();
        let err = engine_underflow.eval_line("5 %").unwrap_err();
        assert_eq!(
            err,
            RpnError::StackUnderflow {
                op: Op::Percent,
                needed: 2,
                found: 1,
            }
        );
        assert_eq!(
            format!("{err}"),
            "stack insufficiente per '%': richiesti 2, presenti 1"
        );

        // '%' su stack vuoto fallisce con carenza: richiesti 2, presenti 0
        let err_empty = engine_underflow.eval_line("%").unwrap_err();
        assert_eq!(
            err_empty,
            RpnError::StackUnderflow {
                op: Op::Percent,
                needed: 2,
                found: 0,
            }
        );

        // 200 10 % + -> 220 (funziona direttamente senza aggiungere operandi extra)
        let mut engine_add = Engine::new();
        engine_add.eval_line("200 10 % +").expect("200 10 % +");
        assert_eq!(engine_add.top(), Some(Value::Real(220.0)));
        assert_eq!(engine_add.stack(), &[Value::Real(220.0)]);

        // 200 10 % % -> 40
        let mut engine_pct_pct = Engine::new();
        engine_pct_pct.eval_line("200 10 % %").expect("200 10 % %");
        assert_eq!(engine_pct_pct.top(), Some(Value::Real(40.0)));
        assert_eq!(
            engine_pct_pct.stack(),
            &[Value::Real(200.0), Value::Real(40.0)]
        );
    }

    #[test]
    fn test_phase_8u2_table_and_real_stack_outputs() {
        // Tabella esatta della semantica di Fase 8u2 da verificare una per una:
        // 1. 200 10 % -> pila [200, 20], cima 20
        let mut e1 = Engine::new();
        e1.eval_line("200 10 %").expect("200 10 %");
        assert_eq!(e1.stack(), &[Value::Real(200.0), Value::Real(20.0)]);
        assert_eq!(e1.top(), Some(Value::Real(20.0)));

        // 2. 200 10 % + -> pila [220], cima 220
        let mut e2 = Engine::new();
        e2.eval_line("200 10 % +").expect("200 10 % +");
        assert_eq!(e2.stack(), &[Value::Real(220.0)]);
        assert_eq!(e2.top(), Some(Value::Real(220.0)));

        // 3. 200 10 % % -> pila [200, 40], cima 40
        let mut e3 = Engine::new();
        e3.eval_line("200 10 % %").expect("200 10 % %");
        assert_eq!(e3.stack(), &[Value::Real(200.0), Value::Real(40.0)]);
        assert_eq!(e3.top(), Some(Value::Real(40.0)));

        // 4. 2 3 + 50 % -> pila [5, 2.5], cima 2.5
        let mut e4 = Engine::new();
        e4.eval_line("2 3 + 50 %").expect("2 3 + 50 %");
        assert_eq!(e4.stack(), &[Value::Real(5.0), Value::Real(2.5)]);
        assert_eq!(e4.top(), Some(Value::Real(2.5)));

        // 5. 2 3 + 50 % + -> pila [7.5], cima 7.5
        let mut e5 = Engine::new();
        e5.eval_line("2 3 + 50 % +").expect("2 3 + 50 % +");
        assert_eq!(e5.stack(), &[Value::Real(7.5)]);
        assert_eq!(e5.top(), Some(Value::Real(7.5)));

        // 6. 5 % (un solo valore) -> errore «stack insufficiente per '%': richiesti 2, presenti 1»
        let mut e6 = Engine::new();
        let err = e6.eval_line("5 %").unwrap_err();
        assert_eq!(
            err,
            RpnError::StackUnderflow {
                op: Op::Percent,
                needed: 2,
                found: 1,
            }
        );
        assert_eq!(
            format!("{err}"),
            "stack insufficiente per '%': richiesti 2, presenti 1"
        );

        // 7. modo intero int 200 10 % -> pila [200, 20], cima 20
        let mut e7 = Engine::new();
        e7.eval_line("int 200 10 %").expect("int 200 10 %");
        assert_eq!(e7.stack(), &[Value::Int(200), Value::Int(20)]);
        assert_eq!(e7.top(), Some(Value::Int(20)));

        // 8. modo intero int 7 50 % -> pila [7, 3], cima 3 (7 × 50 / 100 = 3,5 -> troncato)
        let mut e8 = Engine::new();
        e8.eval_line("int 7 50 %").expect("int 7 50 %");
        assert_eq!(e8.stack(), &[Value::Int(7), Value::Int(3)]);
        assert_eq!(e8.top(), Some(Value::Int(3)));

        // 9. 200 10 % lastx -> pila [200, 20, 10], cima 10 (LAST X è 10, non 200)
        let mut e9 = Engine::new();
        e9.eval_line("200 10 % lastx").expect("200 10 % lastx");
        assert_eq!(
            e9.stack(),
            &[Value::Real(200.0), Value::Real(20.0), Value::Real(10.0)]
        );
        assert_eq!(e9.top(), Some(Value::Real(10.0)));
        assert_eq!(e9.last_x(), Value::Real(10.0));
    }

    #[test]
    fn test_phase_8u_no_division_by_zero() {
        let mut engine = Engine::new();

        // Y = 0 non dà divisione per zero
        engine.eval_line("0 50 %").expect("0 50 %");
        assert_eq!(engine.top(), Some(Value::Real(0.0)));
        assert_eq!(engine.stack(), &[Value::Real(0.0), Value::Real(0.0)]);

        // X = 0 non dà divisione per zero (formula divide per 100 fisso)
        engine.clear();
        engine.eval_line("50 0 %").expect("50 0 %");
        assert_eq!(engine.top(), Some(Value::Real(0.0)));
        assert_eq!(engine.stack(), &[Value::Real(50.0), Value::Real(0.0)]);

        // Modo intero: 0 50 % e 50 0 %
        let mut engine_int = Engine::new();
        engine_int.eval_line("int 0 50 %").expect("int 0 50 %");
        assert_eq!(engine_int.top(), Some(Value::Int(0)));
        assert_eq!(engine_int.stack(), &[Value::Int(0), Value::Int(0)]);

        engine_int.clear();
        engine_int.eval_line("int 50 0 %").expect("int 50 0 %");
        assert_eq!(engine_int.top(), Some(Value::Int(0)));
        assert_eq!(engine_int.stack(), &[Value::Int(50), Value::Int(0)]);

        engine_int.clear();
        engine_int.eval_line("int 0 0 %").expect("int 0 0 %");
        assert_eq!(engine_int.top(), Some(Value::Int(0)));
        assert_eq!(engine_int.stack(), &[Value::Int(0), Value::Int(0)]);
    }

    #[test]
    fn test_phase_8u_mod_remains_unchanged() {
        let mut engine = Engine::new();

        // MOD resta il resto col segno del divisore
        engine.eval_line("-7 3 mod").expect("-7 3 mod");
        assert_eq!(engine.top(), Some(Value::Int(2)));

        engine.eval_line("7 3 mod").expect("7 3 mod");
        assert_eq!(engine.top(), Some(Value::Int(1)));

        // Divisione per zero su MOD resta attiva
        assert_eq!(engine.eval_line("5 0 mod"), Err(RpnError::DivisionByZero));

        // MOD richiede operandi interi
        assert_eq!(
            engine.eval_line("1.5 2 mod"),
            Err(RpnError::NotInteger { op: Op::Mod })
        );
    }

    #[test]
    fn test_phase_8u_undo() {
        let mut engine = Engine::new();
        engine.eval_line("200 10 %").expect("200 10 %");
        assert_eq!(engine.top(), Some(Value::Real(20.0)));
        assert_eq!(engine.stack(), &[Value::Real(200.0), Value::Real(20.0)]);
        assert_eq!(engine.last_x(), Value::Real(10.0));

        // Undo annulla l'applicazione di % ripristinando [200, 10]
        assert!(engine.undo());
        assert_eq!(engine.stack(), &[Value::Real(200.0), Value::Real(10.0)]);
        assert_eq!(engine.last_x(), Value::Real(0.0));
    }

    #[test]
    fn test_phase_9d_linear_conversions() {
        let mut engine = Engine::new();

        // 1 m → ft (3,28084): valore atteso 1/0.3048 = 3.2808398950131233...
        engine.eval_line("1 conv m ft").expect("1 conv m ft");
        let ft = engine.top().unwrap().as_f64();
        assert!((ft - (1.0 / 0.3048)).abs() < 1e-12);
        assert!((ft - 3.280839895013123).abs() < 1e-12);

        // La forma è solo `conv <da> <a>`; il postfisso `1 m ft conv` non esiste
        // (vedi `command::tests::test_conv_only_prefix_form`).

        // 1 kg → lb (2,20462): valore atteso 1/0.45359237 = 2.2046226218487757...
        engine.clear();
        engine.eval_line("1 conv kg lb").expect("1 conv kg lb");
        let lb = engine.top().unwrap().as_f64();
        assert!((lb - (1.0 / 0.45359237)).abs() < 1e-12);
        assert!((lb - 2.2046226218487757).abs() < 1e-12);

        // 1 km/h → m/s (0,2777…): valore atteso 1/3.6 = 0.2777777777777778...
        engine.clear();
        engine
            .eval_line("1 conv km/h m/s")
            .expect("1 conv km/h m/s");
        let ms = engine.top().unwrap().as_f64();
        assert!((ms - (1.0 / 3.6)).abs() < 1e-12);

        // 1 mi → km (1,609344): esatto per definizione internazionale
        engine.clear();
        engine.eval_line("1 conv mi km").expect("1 conv mi km");
        assert_eq!(engine.top().unwrap().as_f64(), 1.609344);

        // 1 in → cm (2,54): esatto per definizione (25.4 mm)
        engine.clear();
        engine.eval_line("1 conv in cm").expect("1 conv in cm");
        assert_eq!(engine.top().unwrap().as_f64(), 2.54);

        // 1 GB → MiB (953,674…): esatto 10^9 / 2^20 = 953.67431640625
        engine.clear();
        engine.eval_line("1 conv GB MiB").expect("1 conv GB MiB");
        assert_eq!(engine.top().unwrap().as_f64(), 953.67431640625);
    }

    #[test]
    fn test_phase_9d_temperature_fixed_points_and_roundtrip() {
        let mut engine = Engine::new();

        // 0 °C → 32 °F
        engine.eval_line("0 conv °C °F").expect("0 °C -> °F");
        assert_eq!(engine.top().unwrap().as_f64(), 32.0);

        // 100 °C → 212 °F
        engine.clear();
        engine.eval_line("100 conv °C °F").expect("100 °C -> °F");
        assert_eq!(engine.top().unwrap().as_f64(), 212.0);

        // 0 °C → 273.15 K
        engine.clear();
        engine.eval_line("0 conv °C K").expect("0 °C -> K");
        assert_eq!(engine.top().unwrap().as_f64(), 273.15);

        // Giro completo °C → °F → °C con tolleranza dichiarata 1e-12
        // Giustificazione tolleranza: 5/9 e 9/5 in virgola mobile binaria IEEE 754 accumulano ~1-2 ulp.
        engine.clear();
        engine.eval_line("37.0 conv °C °F").expect("37 °C -> °F");
        let deg_f = engine.top().unwrap().as_f64();
        assert!((deg_f - 98.6).abs() < 1e-12);
        engine.eval_line("conv °F °C").expect("°F -> °C");
        let deg_c_back = engine.top().unwrap().as_f64();
        assert!((deg_c_back - 37.0).abs() < 1e-12);
    }

    #[test]
    fn test_phase_9d_linear_roundtrip() {
        let mut engine = Engine::new();

        // Giro completo lineare: 1 m → ft → m
        // Tolleranza dichiarata: 1e-14
        // Giustificazione: precisione doppia IEEE 754 con epsilon 2.22e-16; una divisione
        // per 0.3048 seguita da moltiplicazione per 0.3048 accumula al più 2 ulp (~4.4e-16).
        engine.eval_line("1.0 conv m ft").expect("1 m -> ft");
        engine.eval_line("conv ft m").expect("ft -> m");
        let back = engine.top().unwrap().as_f64();
        assert!((back - 1.0).abs() < 1e-14);
    }

    #[test]
    fn test_phase_9d_si_constants_exact() {
        let mut engine = Engine::new();

        // I primi 5 valori SI (2019) esatti bit a bit
        engine.eval_line("const c").expect("const c");
        assert_eq!(engine.top().unwrap().as_f64(), 299_792_458.0);

        engine.clear();
        engine.eval_line("const h").expect("const h");
        assert_eq!(engine.top().unwrap().as_f64(), 6.626_070_15e-34);

        engine.clear();
        engine.eval_line("const e").expect("const e");
        assert_eq!(engine.top().unwrap().as_f64(), 1.602_176_634e-19);

        engine.clear();
        engine.eval_line("const k_B").expect("const k_B");
        assert_eq!(engine.top().unwrap().as_f64(), 1.380_649e-23);

        engine.clear();
        engine.eval_line("const N_A").expect("const N_A");
        assert_eq!(engine.top().unwrap().as_f64(), 6.022_140_76e23);

        // Altre costanti richieste
        engine.clear();
        engine.eval_line("const g").expect("const g");
        assert_eq!(engine.top().unwrap().as_f64(), 9.80665);

        engine.clear();
        engine.eval_line("const G").expect("const G");
        assert_eq!(engine.top().unwrap().as_f64(), 6.67430e-11);

        engine.clear();
        engine.eval_line("const m_e").expect("const m_e");
        assert_eq!(engine.top().unwrap().as_f64(), 9.109_383_701_5e-31);

        engine.clear();
        engine.eval_line("const m_p").expect("const m_p");
        assert_eq!(engine.top().unwrap().as_f64(), 1.672_621_923_69e-27);

        engine.clear();
        engine.eval_line("const R").expect("const R");
        assert_eq!(engine.top().unwrap().as_f64(), 8.314_462_618_153_24);
    }

    #[test]
    fn test_phase_9d_lastx_and_lifting() {
        let mut engine = Engine::new();

        // 1. LAST X e sollevamento dopo `conv`:
        // La conversione consuma X, scrive LAST X, abilita il sollevamento e lascia il risultato in X.
        engine.eval_line("100 50").expect("100 50");
        assert_eq!(engine.stack(), &[Value::Real(100.0), Value::Real(50.0)]);

        engine.eval_line("conv m ft").expect("conv m ft");
        let ft = engine.top().unwrap().as_f64();
        assert!((ft - (50.0 / 0.3048)).abs() < 1e-12);
        // LAST X contiene il valore di X precedente alla conversione (50.0)
        assert_eq!(engine.last_x(), Value::Real(50.0));

        // Invocando lastx, 50.0 viene rimesso in cima
        engine.eval_line("lastx").expect("lastx");
        assert_eq!(engine.top(), Some(Value::Real(50.0)));
        assert_eq!(engine.depth(), 3);

        // Sollevamento abilitato dopo conv: inserire un nuovo numero NON sovrascrive X ma fa push
        engine.clear();
        engine.eval_line("10 conv m ft").expect("10 conv m ft");
        assert_eq!(engine.depth(), 1);
        engine.eval_line("42").expect("42");
        assert_eq!(engine.depth(), 2);
        assert_eq!(engine.top(), Some(Value::Real(42.0)));

        // 2. LAST X e sollevamento dopo `const`:
        // La costante impila (spinge il valore) e abilita il sollevamento; non tocca LAST X.
        engine.clear();
        engine.eval_line("10 20 +").expect("10 20 +");
        assert_eq!(engine.last_x(), Value::Real(20.0));
        assert_eq!(engine.depth(), 1);

        engine.eval_line("const c").expect("const c");
        assert_eq!(engine.depth(), 2);
        assert_eq!(engine.top(), Some(Value::Real(299_792_458.0)));
        // LAST X è inalterato (ancora 20.0)
        assert_eq!(engine.last_x(), Value::Real(20.0));

        // Sollevamento abilitato dopo const: nuovo numero fa push
        engine.eval_line("7").expect("7");
        assert_eq!(engine.depth(), 3);
        assert_eq!(engine.top(), Some(Value::Real(7.0)));
    }

    #[test]
    fn test_phase_9d_underflow_and_errors() {
        let mut engine = Engine::new();

        // Underflow per conv su stack vuoto
        let err = engine.eval_line("conv m ft").unwrap_err();
        match err {
            RpnError::StackUnderflow { op, needed, found } => {
                assert_eq!(op, Op::Conv(0));
                assert_eq!(needed, 1);
                assert_eq!(found, 0);
            }
            _ => panic!("atteso StackUnderflow, ottenuto {:?}", err),
        }

        // Unità sconosciuta
        let err = engine.eval_line("1 conv nonesisto ft").unwrap_err();
        assert_eq!(
            err,
            RpnError::UnknownUnit {
                token: "nonesisto".to_string()
            }
        );
        assert_eq!(
            err.to_string(),
            "unità sconosciuta: 'nonesisto'. Usa 'conv' per l'elenco delle conversioni disponibili"
        );

        // Conversione non disponibile tra unità incompatibili
        let err = engine.eval_line("1 conv m kg").unwrap_err();
        assert_eq!(
            err,
            RpnError::UnknownConversion {
                from: "m".to_string(),
                to: "kg".to_string()
            }
        );
        assert_eq!(
            err.to_string(),
            "conversione non disponibile da 'm' a 'kg'. Usa 'conv' per l'elenco delle conversioni disponibili"
        );

        // Costante sconosciuta
        let err = engine.eval_line("const nonesisto").unwrap_err();
        assert_eq!(
            err,
            RpnError::UnknownConstant {
                token: "nonesisto".to_string()
            }
        );
        assert_eq!(
            err.to_string(),
            "costante sconosciuta: 'nonesisto'. Usa 'const' per l'elenco delle costanti disponibili"
        );

        // Indice fuori catalogo per Op::Conv e Op::Const non causa panico
        let err = engine.apply(Op::Conv(9999)).unwrap_err();
        assert_eq!(
            err,
            RpnError::StackUnderflow {
                op: Op::Conv(9999),
                needed: 1,
                found: 0
            }
        );

        engine.eval_line("1").unwrap();
        let err = engine.apply(Op::Conv(9999)).unwrap_err();
        assert_eq!(err, RpnError::BadConversionIndex(9999));
        assert_eq!(err.to_string(), "indice di conversione non valido: 9999");

        let err = engine.apply(Op::Const(9999)).unwrap_err();
        assert_eq!(err, RpnError::BadConstantIndex(9999));
        assert_eq!(err.to_string(), "indice di costante non valido: 9999");
    }

    #[test]
    fn test_fase_9m1_restore_registers_values_readable() {
        let mut engine = Engine::new();
        let new_regs = [
            Value::Int(42),
            Value::Real(1.5),
            Value::Int(-7),
            Value::Real(-0.5),
            Value::Int(i64::MAX),
            Value::Real(0.0),
            Value::Real(2.5),
            Value::Int(100),
            Value::Real(-7.25),
            Value::Int(-1),
        ];

        engine.restore_registers(new_regs);

        assert_eq!(engine.registers(), &new_regs);
        for (i, val) in new_regs.iter().enumerate() {
            assert_eq!(engine.register(i), Some(*val));
        }
        assert_eq!(engine.register(10), None);
    }

    #[test]
    fn test_fase_9m1_restore_registers_preserves_stack_lift_and_lastx() {
        // Caso 1: Engine all'avvio (stack vuoto, last_x 0.0, lift_enabled true)
        let mut engine = Engine::new();
        assert!(engine.stack().is_empty());
        assert_eq!(engine.last_x(), Value::Real(0.0));
        assert!(engine.lift_enabled());

        let new_regs = [Value::Real(1.0); REGISTERS];
        engine.restore_registers(new_regs);

        // La pila è vuota come prima, nessun valore aggiunto
        assert!(engine.stack().is_empty());
        // last_x è quello di prima
        assert_eq!(engine.last_x(), Value::Real(0.0));
        // lift_enabled non viene toccato (resta true)
        assert!(engine.lift_enabled());

        // Caso 2: Engine con sollevamento disattivato e last_x impostato (es. dopo enter)
        // Dimostra che restore_registers NON riabilita il sollevamento (a differenza di Command::Store)
        let mut engine_dis = Engine::new();
        engine_dis.eval_line("5 3 +").expect("5 3 +");
        assert_eq!(engine_dis.last_x(), Value::Real(3.0));
        engine_dis.apply(Op::Enter).expect("enter");
        assert!(!engine_dis.lift_enabled());
        let stack_before = engine_dis.stack().to_vec();
        let last_x_before = engine_dis.last_x();

        engine_dis.restore_registers(new_regs);

        assert_eq!(engine_dis.stack(), &stack_before);
        assert_eq!(engine_dis.last_x(), last_x_before);
        assert!(!engine_dis.lift_enabled());
    }

    #[test]
    fn test_fase_9m1_restore_registers_undo_depth_grows_by_one() {
        let mut engine = Engine::new();
        assert_eq!(engine.undo_depth(), 0);

        engine.restore_registers([Value::Int(10); REGISTERS]);
        assert_eq!(engine.undo_depth(), 1);

        engine.restore_registers([Value::Int(20); REGISTERS]);
        assert_eq!(engine.undo_depth(), 2);
    }

    #[test]
    fn test_fase_9m1_restore_registers_single_undo_reverts() {
        let mut engine = Engine::new();
        // Scriviamo un registro con valore diverso da zero prima del ripristino
        engine.eval_line("42 sto 0").expect("42 sto 0");
        let initial_regs = *engine.registers();
        assert_eq!(engine.register(0), Some(Value::Real(42.0)));
        let depth_before = engine.undo_depth();

        let new_regs = [Value::Int(99); REGISTERS];
        engine.restore_registers(new_regs);
        assert_eq!(engine.registers(), &new_regs);
        assert_eq!(engine.undo_depth(), depth_before + 1);

        // Un solo undo riporta tutti e dieci i registri ai valori precedenti
        assert!(engine.undo());
        assert_eq!(engine.registers(), &initial_regs);
        assert_eq!(engine.register(0), Some(Value::Real(42.0)));
        assert_eq!(engine.undo_depth(), depth_before);
    }

    #[test]
    fn test_fase_9m1_restore_registers_respects_max_undo_depth() {
        let mut engine = Engine::new();
        // Riempiamo la storia fino al limite MAX_UNDO_DEPTH
        for i in 0..MAX_UNDO_DEPTH {
            engine.push_number(Value::Int(i as i64));
        }
        assert_eq!(engine.undo_depth(), MAX_UNDO_DEPTH);

        // Il ripristino inserisce lo snapshot senza superare il tetto massimo
        engine.restore_registers([Value::Int(777); REGISTERS]);
        assert_eq!(engine.undo_depth(), MAX_UNDO_DEPTH);
        assert_eq!(engine.register(0), Some(Value::Int(777)));

        // Un undo ripristina comunque lo stato precedente
        assert!(engine.undo());
        assert_eq!(engine.register(0), Some(Value::Real(0.0)));
    }

    #[test]
    fn test_fase_9n1_engine_workflow_digitazione_e_finalizzazione() {
        let mut engine = Engine::new();
        // 1.23 EE 5 -> valore 123000 messo in X
        engine.entry_digit('1');
        engine.entry_comma();
        engine.entry_digit('2');
        engine.entry_digit('3');
        assert_eq!(engine.entry_display(), Some("1.23".to_string()));

        engine.entry_ee();
        assert_eq!(engine.entry_display(), Some("1.23e".to_string()));

        engine.entry_digit('5');
        assert_eq!(engine.entry_display(), Some("1.23e5".to_string()));

        // Finalizzazione: mette il valore in X
        let val = engine.finalize_entry().expect("finalizzazione riuscita");
        assert_eq!(val, Some(Value::Real(123000.0)));
        assert_eq!(engine.top(), Some(Value::Real(123000.0)));
        assert_eq!(engine.entry_display(), None);

        // Un'operazione successiva opera sul valore finalizzato
        engine.apply(Op::Square).expect("square");
        assert_eq!(engine.top(), Some(Value::Real(15129000000.0)));
    }

    #[test]
    fn test_fase_9n1_engine_ee_campo_vuoto_nessun_effetto() {
        let mut engine = Engine::new();
        // EE su campo vuoto: né display né pila cambiano
        engine.entry_ee();
        assert_eq!(engine.entry_display(), None);
        assert!(engine.stack().is_empty());

        // Anche con elementi già presenti nello stack
        engine.push_number(Value::Real(42.0));
        engine.entry_ee();
        assert_eq!(engine.entry_display(), None);
        assert_eq!(engine.stack(), &[Value::Real(42.0)]);
    }

    #[test]
    fn test_fase_9n1_engine_esponente_negativo_e_segni_indipendenti() {
        let mut engine = Engine::new();
        // 1.23 EE +/- 5 -> 0.0000123
        engine.entry_digit('1');
        engine.entry_comma();
        engine.entry_digit('2');
        engine.entry_digit('3');
        engine.entry_ee();
        engine.entry_toggle_sign();
        engine.entry_digit('5');
        assert_eq!(engine.entry_display(), Some("1.23e-5".to_string()));

        let val = engine.finalize_entry().expect("finalizzazione");
        assert_eq!(val, Some(Value::Real(0.0000123)));
        assert_eq!(engine.top(), Some(Value::Real(0.0000123)));
    }

    #[test]
    fn test_fase_9n1_engine_backspace_esponente_vuoto_torna_alla_mantissa() {
        let mut engine = Engine::new();
        // 1.23 EE 5 -> toglie 5 -> esponente vuoto -> torna a mantissa -> toglie 3
        engine.entry_digit('1');
        engine.entry_comma();
        engine.entry_digit('2');
        engine.entry_digit('3');
        engine.entry_ee();
        engine.entry_digit('5');
        assert_eq!(engine.entry_display(), Some("1.23e5".to_string()));

        // Toglie cifra
        engine.entry_backspace();
        assert_eq!(engine.entry_display(), Some("1.23e".to_string()));

        // Con esponente vuoto torna alla mantissa
        engine.entry_backspace();
        assert_eq!(engine.entry_display(), Some("1.23".to_string()));

        // Cancella mantissa
        engine.entry_backspace();
        assert_eq!(engine.entry_display(), Some("1.2".to_string()));
    }

    #[test]
    fn test_fase_9n1_engine_overflow_e_underflow_errore_esplicito() {
        let mut engine = Engine::new();
        // Overflow: 1e500 produce errore BadNumber, non inf
        engine.entry_digit('1');
        engine.entry_ee();
        engine.entry_digit('5');
        engine.entry_digit('0');
        engine.entry_digit('0');

        let res = engine.finalize_entry();
        assert_eq!(
            res,
            Err(RpnError::BadNumber {
                token: "1e500".to_string()
            })
        );
        assert!(engine.stack().is_empty(), "Stack intatto, mai inf");
        assert_eq!(engine.entry_display(), None);

        // Underflow: 1e-500 produce errore BadNumber, non 0
        engine.entry_digit('1');
        engine.entry_ee();
        engine.entry_toggle_sign();
        engine.entry_digit('5');
        engine.entry_digit('0');
        engine.entry_digit('0');

        let res2 = engine.finalize_entry();
        assert_eq!(
            res2,
            Err(RpnError::BadNumber {
                token: "1e-500".to_string()
            })
        );
        assert!(engine.stack().is_empty(), "Stack intatto, mai 0 silenzioso");
        assert_eq!(engine.entry_display(), None);
    }

    #[test]
    fn test_fase_9n1_engine_clear_azzera_digit_entry() {
        let mut engine = Engine::new();
        engine.entry_digit('9');
        engine.entry_ee();
        engine.entry_digit('2');
        assert!(engine.entry_display().is_some());

        engine.clear();
        assert_eq!(engine.entry_display(), None);
        assert!(engine.digit_entry().is_empty());
    }

    #[test]
    fn test_fase_9n2_core_operatore_chiude_valore_in_battitura() {
        let mut engine = Engine::new();
        // Stack con 1000 iniziale
        engine.push_number(Value::Real(1000.0));

        // Digita 1.23 EE 5
        engine.entry_digit('1');
        engine.entry_comma();
        engine.entry_digit('2');
        engine.entry_digit('3');
        assert_eq!(engine.entry_display(), Some("1.23".to_string()));

        engine.entry_ee();
        assert_eq!(engine.entry_display(), Some("1.23e".to_string()));

        engine.entry_digit('5');
        assert_eq!(engine.entry_display(), Some("1.23e5".to_string()));

        // Operatore + chiude 1.23e5 (123000) e calcola 1000 + 123000 = 124000
        engine.apply(Op::Add).expect("+ applicato con successo");

        assert_eq!(engine.entry_display(), None);
        assert_eq!(engine.top(), Some(Value::Real(124000.0)));
        assert_eq!(engine.stack(), &[Value::Real(124000.0)]);
        assert_eq!(engine.last_x(), Value::Real(123000.0));
    }

    #[test]
    fn test_fase_9n2_core_enter_chiude_valore_in_battitura() {
        let mut engine = Engine::new();

        // Digita 1.23 EE 5
        engine.entry_digit('1');
        engine.entry_comma();
        engine.entry_digit('2');
        engine.entry_digit('3');
        engine.entry_ee();
        engine.entry_digit('5');
        assert_eq!(engine.entry_display(), Some("1.23e5".to_string()));

        // ENTER chiude 1.23e5 (123000) e duplica il registro X
        engine
            .apply(Op::Enter)
            .expect("Enter applicato con successo");

        assert_eq!(engine.entry_display(), None);
        assert_eq!(engine.top(), Some(Value::Real(123000.0)));
        assert_eq!(
            engine.stack(),
            &[Value::Real(123000.0), Value::Real(123000.0)]
        );
        assert!(!engine.lift_enabled());
    }

    #[test]
    fn test_fase_9n2_core_nuovo_numero_chiude_precedente() {
        let mut engine = Engine::new();

        // Digita 1.23 EE 5
        engine.entry_digit('1');
        engine.entry_comma();
        engine.entry_digit('2');
        engine.entry_digit('3');
        engine.entry_ee();
        engine.entry_digit('5');
        assert_eq!(engine.entry_display(), Some("1.23e5".to_string()));

        // Nuovo numero inserito via push_number: chiude il precedente 123000 e impila 2
        engine.push_number(Value::Real(2.0));

        assert_eq!(engine.entry_display(), None);
        assert_eq!(engine.stack(), &[Value::Real(123000.0), Value::Real(2.0)]);
        assert_eq!(engine.top(), Some(Value::Real(2.0)));
    }

    #[test]
    fn test_fase_9n2_core_errore_fuori_portata_transazionale() {
        let mut engine = Engine::new();
        engine.push_number(Value::Real(42.0));

        // Digita 1e999 (fuori portata f64)
        engine.entry_digit('1');
        engine.entry_ee();
        engine.entry_digit('9');
        engine.entry_digit('9');
        engine.entry_digit('9');
        assert_eq!(engine.entry_display(), Some("1e999".to_string()));

        // Operatore + tenta di finalizzare ed esce con errore
        let res = engine.apply(Op::Add);
        assert!(matches!(res, Err(RpnError::BadNumber { .. })));

        // Pila non alterata (transazionale), stato di digitazione azzerato
        assert_eq!(engine.entry_display(), None);
        assert_eq!(engine.stack(), &[Value::Real(42.0)]);
        assert_eq!(engine.top(), Some(Value::Real(42.0)));
    }

    #[test]
    fn test_fase_9n2_core_programmer_bit_value_lettura_digitazione() {
        let mut engine = Engine::new();
        engine.set_number_mode(NumberMode::Integer);
        engine.set_base(Base::Dec);

        // A pila vuota, digitando 42 la funzione legge 42
        assert_eq!(engine.programmer_bit_value(), None);
        engine.entry_digit('4');
        engine.entry_digit('2');
        assert_eq!(engine.programmer_bit_value(), Some(42));

        // Finalizza con Enter: ora è in pila, la funzione legge ancora 42
        engine.apply(Op::Enter).unwrap();
        assert_eq!(engine.programmer_bit_value(), Some(42));

        // In HEX digita FF: legge 255 prioritariamente rispetto alla pila
        engine.set_base(Base::Hex);
        engine.entry_digit('F');
        engine.entry_digit('F');
        assert_eq!(engine.programmer_bit_value(), Some(255));
    }
}
