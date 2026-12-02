//! Motore di calcolo RPN.
//!
//! Vedi DESIGN.md, §4 e decisioni D4, D5, D12.

use std::collections::VecDeque;

use crate::command::{Command, REGISTERS};
use crate::error::RpnError;
use crate::op::Op;
use crate::value::{Num, Value};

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
}

impl Outcome {
    /// La cima dello stack dopo questo passo, se presente.
    #[must_use]
    pub fn top(&self) -> Option<Value> {
        match self {
            Self::Pushed(n) => Some(*n),
            Self::Applied { top, .. } | Self::Stored { top, .. } | Self::Recalled { top, .. } => {
                *top
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Snapshot {
    stack: Vec<Value>,
    registers: [Value; REGISTERS],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Engine {
    stack: Vec<Value>,
    registers: [Value; REGISTERS],
    history: VecDeque<Snapshot>,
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
        }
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

    fn push_history(&mut self, prev_stack: Vec<Value>, prev_registers: [Value; REGISTERS]) {
        if self.history.len() >= MAX_UNDO_DEPTH {
            self.history.pop_front();
        }
        self.history.push_back(Snapshot {
            stack: prev_stack,
            registers: prev_registers,
        });
    }

    /// Un passo annullabile. Granularità: una azione, cioè un `Outcome` (un token applicato).
    /// Ritorna `true` se ha annullato qualcosa, `false` se la storia è vuota.
    pub fn undo(&mut self) -> bool {
        if let Some(prev) = self.history.pop_back() {
            self.stack = prev.stack;
            self.registers = prev.registers;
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
        let prev_stack = self.stack.clone();
        let prev_registers = self.registers;
        self.push_history(prev_stack, prev_registers);
        self.stack.push(value);
    }

    pub fn clear(&mut self) {
        let prev_stack = self.stack.clone();
        let prev_registers = self.registers;
        self.push_history(prev_stack, prev_registers);
        self.stack.clear();
    }

    /// Applica una sola operazione, mutando lo stack.
    /// Delega a `apply_command`.
    pub fn apply(&mut self, op: Op) -> Result<Outcome, RpnError> {
        self.apply_command(Command::Op(op))
    }

    /// Applica un comando (operazione senza parametri o comando con argomento), mutando lo stato.
    pub fn apply_command(&mut self, command: Command) -> Result<Outcome, RpnError> {
        match command {
            Command::Op(op) => {
                let needed = op.arity();
                let found = self.stack.len();
                if found < needed {
                    return Err(RpnError::StackUnderflow { op, needed, found });
                }

                let prev_stack = self.stack.clone();
                let prev_registers = self.registers;

                let outcome = match op {
                    Op::Add => {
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
                        let res = Value::Real(a + b);
                        self.stack.push(res);
                        Outcome::Applied { op, top: Some(res) }
                    }
                    Op::Sub => {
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
                        let res = Value::Real(a - b);
                        self.stack.push(res);
                        Outcome::Applied { op, top: Some(res) }
                    }
                    Op::Mul => {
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
                        let res = Value::Real(a * b);
                        self.stack.push(res);
                        Outcome::Applied { op, top: Some(res) }
                    }
                    Op::Div => {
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
                        let res = Value::Real(a / b);
                        self.stack.push(res);
                        Outcome::Applied { op, top: Some(res) }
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
                        let res = Value::Real(-self.stack[last].as_f64());
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Percent => {
                        let last = found - 1;
                        let res = Value::Real(self.stack[last].as_f64() / 100.0);
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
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
                        let res = Value::Real(self.stack[last].as_f64().sin());
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Cos => {
                        let last = found - 1;
                        let res = Value::Real(self.stack[last].as_f64().cos());
                        self.stack[last] = res;
                        let top = Some(res);
                        Outcome::Applied { op, top }
                    }
                    Op::Tan => {
                        let last = found - 1;
                        let res = Value::Real(self.stack[last].as_f64().tan());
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
                };

                self.push_history(prev_stack, prev_registers);
                Ok(outcome)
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
                let prev_stack = self.stack.clone();
                let prev_registers = self.registers;
                self.registers[register] = val;
                self.push_history(prev_stack, prev_registers);
                Ok(Outcome::Stored {
                    register,
                    top: Some(val),
                })
            }
            Command::Recall(register) => {
                if register >= REGISTERS {
                    return Err(RpnError::BadRegister {
                        token: format!("rcl {register}"),
                    });
                }
                let val = self.registers[register];
                let prev_stack = self.stack.clone();
                let prev_registers = self.registers;
                self.stack.push(val);
                self.push_history(prev_stack, prev_registers);
                Ok(Outcome::Recalled {
                    register,
                    value: val,
                    top: Some(val),
                })
            }
        }
    }

    /// Valuta una riga intera (token separati da spazi). Vedi D5 per la transazionalità
    /// e D12 per l'accettazione esclusiva di valori finiti.
    /// Ogni `Outcome` corrisponde a un token riuscito: è la granularità su cui si
    /// costruiranno storia e undo in fase 4, senza cambiare questa firma.
    pub fn eval_line(&mut self, line: &str) -> Result<Vec<Outcome>, RpnError> {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let mut working = self.clone();
        let mut outcomes = Vec::new();
        let mut idx = 0;

        while idx < tokens.len() {
            if let Some((command, consumed)) = crate::command::parse(&tokens[idx..])? {
                let outcome = working.apply_command(command)?;
                outcomes.push(outcome);
                idx += consumed;
            } else {
                let token = tokens[idx];
                if let Ok(num) = token.parse::<Num>() {
                    // D12: un token numerico è valido solo se finito.
                    if !num.is_finite() {
                        return Err(RpnError::BadNumber {
                            token: token.to_string(),
                        });
                    }
                    let val = Value::Real(num);
                    working.push(val);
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
        }

        *self = working;
        Ok(outcomes)
    }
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
            engine.apply(Op::Percent),
            Err(RpnError::StackUnderflow {
                op: Op::Percent,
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
        let outcomes_pct = engine.eval_line("50 %").expect("50 %");
        assert_eq!(engine.stack(), &[r(0.5)]);
        assert_eq!(engine.top(), Some(r(0.5)));
        assert_eq!(
            outcomes_pct,
            vec![
                Outcome::Pushed(r(50.0)),
                Outcome::Applied {
                    op: Op::Percent,
                    top: Some(r(0.5))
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
                needed: 1,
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

        // 1 elemento per rd e ru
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
            .eval_line("1e308 1e308 * %")
            .expect("1e308 1e308 * % deve essere consentito");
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
            ("%", &[50.0], &[0.5]),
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
        let ops = ["sqrt", "ln", "log", "exp", "inv", "sin", "cos", "tan"];
        for op_token in ops {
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
}
