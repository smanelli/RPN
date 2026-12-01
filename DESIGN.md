# DESIGN — calcolatrice RPN

Documento di progetto: cosa si costruisce, cosa si è deciso e **cosa fare se un giorno si
decidesse il contrario**. Le decisioni sono numerate (`D1`, `D2`, …) e referenziate dal codice
nei commenti dove servono.

## 1. Scopo

Un eseguibile `rpn` che valuta espressioni in notazione polacca inversa (postfissa):

```
3 4 + 2 *   ->  14
```

Non è un esercizio: è un pezzo di software da estendere nel tempo (scientifica, registri,
storia/undo), quindi il vincolo vero è che **aggiungere un'operazione costi poco e non tocchi
i frontend**.

## 2. Ambito MVP (fase 2–3)

Dentro:

- operazioni binarie `+ - * /` su interi e decimali;
- operazioni sullo stack: `dup`, `swap`, `drop`;
- due frontend: one-shot da argomenti/`-e`, e REPL riga per riga;
- errori tipizzati e non fatali (stack sotto il minimo, divisione per zero, token invalido);
- suite di test unitari + integrazione end-to-end, senza dipendenze esterne.

Fuori (fasi successive, 4+): funzioni scientifiche, registri/memoria, storia e undo,
precisione decimale, GUI o web.

## 3. Decisioni

### D1 — Linguaggio: Rust, non C
Rust è compilato (binario nativo, avvio immediato, nessun runtime) e porta con sé quello che
in C si costruisce a mano: `cargo test`, `Option`/`Result`, aritmetica con overflow controllato.

**Come tornare indietro:** la macchina ha già Apple clang 21, quindi una riscrittura in C è
possibile senza installare nulla; il vincolo di progetto è tenere il motore in un solo modulo
(`src/engine.rs`) così che la logica sia ritrascrivibile senza toccare il frontend.
Per disinstallare Rust: `rustup self uninstall` (rimuove `~/.cargo`, `~/.rustup` e la riga in `~/.zshrc`).

### D2 — Tipo numerico: `f64`, dietro un alias
`pub type Num = f64;` in `src/lib.rs`. Tutto il motore usa `Num`, mai `f64` direttamente.

**Come tornare indietro:** se serve precisione decimale (soldi, `rust_decimal`) o interi
arbitrari (`num-bigint`), si cambia **una riga** e si adegua la lettura dei token. È il motivo
dell'alias: il giorno del cambio i punti da toccare sono l'alias e i test, non venti funzioni.

### D3 — Struttura: libreria + binario
`src/lib.rs` (motore, testabile in isolamento) e `src/main.rs` (interfaccia a riga di comando).
Un frontend futuro (web, GUI, TUI) si aggancia alla libreria senza toccare il motore.

### D4 — API del motore: enum di operazioni con arità dichiarata
Il tipo delle operazioni è un `enum` con `arity()` e una `match` centrale che le esegue.
Per l'MVP (7 operazioni, tutte senza parametri) è la forma più leggibile.

**Soglia di migrazione:** alla **prima operazione con parametro** (es. `round(2)`, o
`sto 3` per il registro 3) l'enum non basta più: si passa a una tabella `OpSpec { token, arity,
apply }` costruita una volta e consultata dal parser. Vedi §5.
**Come tornare indietro:** l'enum resta l'implementazione di quella tabella se non si è mai
superata la soglia; nessun altro modulo conosce `Op` al di fuori di `from_token` e `apply`.

### D5 — `eval_line` transazionale
Una riga viene valutata su una **copia** dello stack: se un token fallisce, si riporta l'errore
e lo stack resta **identico a prima della riga**. Così una riga sbagliata in REPL non lascia
lo stack in uno stato intermedio che l'utente non può ricostruire.

**Come tornare indietro:** se si volesse l'applicazione parziale (come alcune calcolatrici
fisiche: i token buoni entrano, quello rotto viene segnalato), si rimuove il clone in
`eval_line` — l'errore viene restituito *dopo* aver applicato i token precedenti. Il test
`eval_line_is_transactional` è quello che va cambiato insieme.

### D6 — Errori tipizzati, non stringhe
`RpnError` è un enum con `Display` in italiano. Serve a due cose: messaggi utili in CLI, e test
che asserzionano *quale* errore è stato prodotto invece di confrontare testo.

### D7 — Output: `Display` di `f64`, nessun arrotondamento nell'MVP
`7` stampa `7`, `3.5` stampa `3.5`, e `0.1 + 0.2` stampa `0.30000000000000004` (verità del
binario, non un difetto da nascondere).
**Come tornare indietro:** se l'output "sporco" dà fastidio, si aggiunge il flag `--precision N`
che formatta in uscita **senza** cambiare il valore sullo stack (la formattazione è del
frontend, non del motore: vedi D3).

### D8 — Zero dipendenze
Nessun crate nell'MVP, nemmeno per i test: l'integrazione end-to-end lancia il binario con
`std::process::Command`. Una dipendenza si aggiunge solo quando toglie più codice di quanto
ne porti, e va motivata nel commit.

## 4. API proposta (fase 2)

```rust
// src/lib.rs
pub mod engine;
pub mod error;
pub mod op;

pub use engine::{Engine, Outcome};
pub use error::RpnError;
pub use op::Op;

/// Tipo dei numeri sullo stack. Vedi D2.
pub type Num = f64;

// src/op.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op { Add, Sub, Mul, Div, Dup, Swap, Drop }

impl Op {
    /// Quanti operandi consuma dallo stack.
    pub fn arity(self) -> usize;
    /// `"+" -> Add`, `"DUP" -> Dup` (case-insensitive), `"pi" -> None` finché non esiste.
    pub fn from_token(token: &str) -> Option<Op>;
    /// Simbolo canonico per i messaggi d'errore: `"+"`, `"dup"`, …
    pub fn symbol(self) -> &'static str;
}

// src/error.rs
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RpnError {
    /// Lo stack non ha abbastanza operandi: `needed` richiesti, `found` presenti.
    StackUnderflow { op: Op, needed: usize, found: usize },
    DivisionByZero,
    /// Il token sembra un numero ma non lo è: `"1,5"`, `"3..2"`.
    BadNumber { token: String },
    /// Il token non è né un numero né un'operazione: `"foo"`.
    UnknownToken { token: String },
}

impl std::fmt::Display for RpnError { /* messaggi in italiano */ }
impl std::error::Error for RpnError {}

// src/engine.rs
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Il token era un numero: è stato impilato.
    Pushed(Num),
    /// Un'operazione è stata eseguita; `top` è la nuova cima (`None` se lo stack è vuoto, es. dopo `drop`).
    Applied { op: Op, top: Option<Num> },
}

#[derive(Debug, Default, Clone)]
pub struct Engine { stack: Vec<Num> }

impl Engine {
    pub fn new() -> Self;
    /// Vista sullo stack, dal basso alla cima.
    pub fn stack(&self) -> &[Num];
    pub fn depth(&self) -> usize;
    pub fn top(&self) -> Option<Num>;
    pub fn push(&mut self, value: Num);
    pub fn clear(&mut self);
    /// Applica una sola operazione, mutando lo stack.
    pub fn apply(&mut self, op: Op) -> Result<Outcome, RpnError>;
    /// Valuta una riga intera (token separati da spazi). Vedi D5 per la transazionalità.
    /// Ogni `Outcome` corrisponde a un token riuscito: è la granularità su cui si
    /// costruiranno storia e undo in fase 4, senza cambiare questa firma.
    pub fn eval_line(&mut self, line: &str) -> Result<Vec<Outcome>, RpnError>;
}
```

Punti su cui voglio la tua valutazione, perché costano cari se sbagliati:

1. `eval_line` torna `Vec<Outcome>` (uno per token) invece del solo risultato finale. È in più
   per l'MVP, ma è esattamente ciò che rende undo/storia un'aggiunta interna al motore.
2. `Outcome::Applied { top: Option<Num> }` — `Option` perché `drop` può svuotare lo stack.
3. Gli errori **non** interrompono il REPL: si stampano su stderr e il ciclo continua.

## 5. Superficie CLI

```
rpn 3 4 +                 -> 7            (one-shot: token dagli argomenti)
rpn -e "3 4 + 2 *"        -> 14           (one-shot: espressione come stringa)
rpn                       -> REPL         (prompt "rpn> ", una riga per volta)
```

REPL: dopo ogni riga stampa la cima dello stack; `--stack` (o `-s`) fa stampare tutto lo stack
dal basso alla cima (`[3, 4]`); `q` / `quit` / `exit` esce; `?` stampa l'aiuto.
`-h/--help`, `-V/--version`.

Codici di uscita: `0` ok, `1` errore di valutazione, `2` uso errato (argomenti incompatibili).

## 6. Come si estende (e quando il design va cambiato)

| Estensione | Cosa tocca | Cosa **non** tocca |
|---|---|---|
| Operazione scientifica (`sqrt`, `ln`, `sin`) | `Op`: variante + `arity()` + match in `apply` | CLI, `Engine::eval_line`, formati di errore |
| Operazione **con parametro** (`round(2)`, `sto 3`) | soglia di D4: si passa a `OpSpec { token, arity, apply }` e il parser produce comandi con argomento | il REPL e `Outcome`, che restano "un esito per token" |
| Registri / memoria | `Engine`: campo `registers: [_; 16]` + `Op::Store(n)`/`Op::Recall(n)` | CLI (a parte i token nuovi), `RpnError` |
| Storia e undo | `Engine`: `undo: Vec<Vec<Num>>` alimentato dagli `Outcome` | `Op`, CLI, `eval_line` (firma invariata) |
| Precisione decimale o bigint | D2: l'alias `Num` + lettura dei token + test | struttura, CLI, errori |
| Frontend web/GUI | nuovo crate/bin che usa la libreria | tutto il motore |

## 7. Test e verifica

- **unitari** (nei moduli): arità di ogni `Op`, `from_token` per ogni simbolo e per token
  invalidi, underflow per ogni operazione, divisione per zero, `0.1 + 0.2`, `swap`/`drop` su
  stack corto, parse numeri (`-0.5`, `1e3`, `.5`, `1,5` -> errore), transazionalità di `eval_line`.
- **integrazione** (`tests/cli.rs`, `std::process::Command` sul binario): tabella
  `(argomenti, stdout atteso, codice di uscita)` che copre one-shot, `-e`, errore su stderr,
  uso errato, REPL alimentato da stdin.
- Comando unico: `cargo test`. Più `cargo clippy -- -D warnings`.

## 8. Fasi

| Fase | Contenuto | Verifica |
|---|---|---|
| **1** | progetto, repo git, toolchain Rust, questo design | `cargo build` verde *(fatto)* |
| **2** | `engine`/`op`/`error`, one-shot (`rpn 3 4 +`, `-e`) | `cargo test` verde, `clippy -D warnings` pulito, demo `rpn 3 4 + -> 7` |
| **3** | REPL con errori non fatali, `--stack`, `?`, `q` | sessione REPL registrata + test su stdin |
| **4** | scientifica, registri, undo (brief separati) | per estensione: test propri + verifica dei casi limite |

Fase 2 e 3 sono scritte da **Gemini CLI locale** (`gemini-3.8-flash`), ognuna seguita dal giro
di verifica: rileggo il diff, rieseguo io `cargo test` e la demo, e correggo con brief mirati.
Nessuna fase si considera chiusa sul resoconto del delegato.
