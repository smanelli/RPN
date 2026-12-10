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

Fuori dall'MVP, ma **in programma**: la UI nativa (fasi 4–5, vedi §9), le funzioni scientifiche,
i registri/memoria, storia e undo, la precisione decimale.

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

### D9 — UI nativa: Rust con i widget di sistema, in una crate separata
Scelta di Stefano (1/12/2026) fra tre strade poste sul tavolo (widget di sistema in Rust / shell
SwiftUI + FFI / un solo frontend Tauri 2). Vince la prima: **`objc2-app-kit`**, quindi i controlli
sono quelli di AppKit (`NSButton`, `NSTextField`, `NSMenu`, …) e il look & feel è quello del Mac
per costruzione, non per imitazione. Su Windows e Linux la stessa forma con `windows-rs` e
`gtk4-rs`.

Il vincolo che accompagna la scelta, dettato da Stefano: **il codice di UI deve restare separato
dal resto**, perché la scelta non è definitiva («proviamo ma non sono convintissimo»). Quindi la UI
vive in una crate a sé che dipende dal motore, mai il contrario: sostituirla (SwiftUI, Tauri, web)
significa aggiungere una crate `rpn-ui-*` e togliere la precedente.

Perché no: `egui`/`iced`/`slint` disegnano i widget da sé, quindi sono identici su ogni sistema
operativo — l'opposto del requisito; `cacao` (l'unico wrapper "comodo" di AppKit in Rust) è fermo
al 2023 e non va usato. Versioni verificate su crates.io il 1/12/2026: `objc2` 0.6.5,
`objc2-app-kit` 0.3.2, `gtk4` 0.11.5, `windows` 0.101, `uniffi` 0.33, `tauri` 2.13.

**Come tornare indietro:** è il caso d'uso per cui esiste D10 — la via di ritorno è una nuova
crate `rpn-ui-*` sopra `rpn-core`. Se un giorno il problema fosse la *resa* e non il linguaggio, la
seconda candidata è `rpn-ui-macos-swift` (SwiftUI + `uniffi`): Xcode è già installata, ma servono
`sudo xcode-select -s /Applications/Xcode.app/Contents/Developer` e un secondo build system.

### D10 — Layout: cargo workspace, dipendenze in un verso solo
```
crates/rpn-core/      motore: stack, operazioni, errori — zero dipendenze
crates/rpn-cli/       binario `rpn` — frontend testuale
crates/rpn-ui-macos/  app macOS con objc2-app-kit — frontend grafico (fase 4)
```

`rpn-core` non dipende da nessuno; i frontend dipendono da lui. La regola è meccanica e non
affidata alla disciplina: **Cargo non ammette il verso opposto**, quindi il motore non può
conoscere per sbaglio un pulsante. `[workspace] members` elenca i membri uno per uno (non
`crates/*`), così una directory senza `Cargo.toml` non rompe il workspace.

**Come tornare indietro:** un frontend che invecchia si elimina — via `crates/rpn-ui-macos`,
aggiornato `members`, fatto. Nessun'altra crate lo nomina, quindi non resta codice morto.

### D11 — Verifica automatica: uno script, un hook, una pipeline

- **Un solo punto d'ingresso**: `scripts/check.sh` = `cargo fmt --all -- --check`, `cargo clippy
  --workspace --all-targets -- -D warnings`, `cargo test --workspace`. Lo chiamano l'hook git, la CI
  e la tua mano: "verde" ha **una definizione sola**, quindi la pipeline non può divergere dalla
  macchina (una suite che passa in locale e fallisce in CI è quasi sempre questo: due definizioni).
- **A ogni commit**: `.githooks/pre-commit`, **versionato** (`.git/hooks` non lo è) e agganciato con
  `bash scripts/install-hooks.sh`, che imposta `git config core.hooksPath .githooks`. Con l'hook
  attivo un test rosso non entra in un commit. Eccezione esplicita: `git commit --no-verify`, da
  usare dichiarando il motivo nel messaggio.
- **A ogni push e ogni pull request**: `.github/workflows/ci.yml`, matrice `ubuntu-latest` +
  `macos-latest` (macOS serve da quando entra `rpn-ui-macos`, fase 4), più un job `release` sui tag
  `v*` che costruisce il binario, esegue `rpn -e "3 4 +"` e archivia l'artifact.
- **Toolchain**: `rust-toolchain.toml` pinna `stable` con `clippy` e `rustfmt`, così locale e CI
  usano lo stesso compilatore invece di due `stable` diversi a distanza di mesi.
- **Perché non "a ogni `cargo build`"**: Rust non ha un hook pre-build, e mettere i test in
  `build.rs` significherebbe eseguire i test *dentro* la compilazione dei test (ricorsione) e
  rallentare ogni build. I punti dove i test si possono davvero imporre sono **commit** e
  **push/PR**: sono quelli dove li ho messi.
- **Come tornare indietro:** hook fuori: `git config --unset core.hooksPath` (i file restano
  versionati ma inerti). CI fuori: cancellare `.github/workflows/ci.yml`. Se lo script diventasse
  lento, la prima cosa da togliere è `cargo test` dall'**hook** (resta in CI) — mai da entrambi:
  toglierlo da tutti e due è come non averlo.

### D12 — Input numerico: solo valori finiti
Deciso da Stefano il 1/12/2026. Un token è un numero valido solo se `f64::from_str` lo accetta **e**
il valore è **finito**: quindi `inf`, `-inf`, `nan`, `infinity` e `1e999` (che satura a `inf`) danno
`RpnError::BadNumber`. Motivo: un `1e999` che diventa `inf` in silenzio è una trappola, e un `nan`
che entra nello stack semina risultati invalidi senza dirlo.
Il motore potrà comunque **produrre** valori non finiti (le funzioni scientifiche della fase 6): la
regola vale sui **token in ingresso**, non sul risultato delle operazioni — non aggiungere controlli
sul risultato.
Riga da toccare: `eval_line` in `crates/rpn-core/src/engine.rs`.
**Come tornare indietro:** si eliminano il controllo `is_finite()` e il test
`test_non_finite_tokens_are_rejected`, e si aggiorna il commento. Trappola da ricordare: `f64::from_str`
accetta anche `"infinity"`, `"INF"`, `"+inf"` e satura gli esponenti enormi, quindi la verifica va fatta
**sul valore**, mai sul testo del token.

### D13 — One-shot con lo stack vuoto: silenzio, uscita 0
Deciso da Stefano il 1/12/2026. `rpn -e "3 drop"` esce con `0` e **non stampa nulla** su stdout: il
silenzio significa "lo stack è vuoto". Quando servisse vederlo, lo dirà `--stack` in REPL (`[]`).
Nessuna modifica al codice: il comportamento di oggi diventa quello voluto e va **bloccato con un
test**, per non cambiarlo per sbaglio.
**Come tornare indietro:** il punto è il ramo `Ok(_)` di `crates/rpn-cli/src/main.rs` quando
`engine.top()` è `None` — lì sta un marcatore su stderr, oppure un codice di uscita dedicato; insieme
va aggiornato il test `test_empty_stack_output`.

### D14 — Quattro operazioni in più, e la regola dei quattro livelli
Serve alla UI stile Calcolatrice di macOS (fase 5c): `+/−`, `%`, `R↓`, `R↑`. Stanno **nel motore**,
non nella UI, perché sono aritmetica (regola D3).

- `neg` (arità 1): X ← −X · `%` (arità 2, Fase 8u/8u2): percentuale di un valore (Y × X / 100); legge Y senza consumarlo (comportamento HP: richiede 2 operandi, consuma 1 e lascia [Y, ris]), scrive LAST X e abilita il sollevamento.
- `rd` (R↓) e `ru` (R↑), arità 1 ma **almeno 2 elementi** (`StackUnderflow { needed: 2 }`: ruotare un
  solo elemento sarebbe un no-op silenzioso, e un errore esplicito è meglio).
- **Regola della rotazione**: la pila del motore è illimitata, ma R↓/R↑ sono gesti della calcolatrice a
  quattro registri, quindi ruotano **solo i primi quattro elementi in cima** e lasciano fermo tutto ciò
  che sta sotto. Con `stack()` dal basso alla cima `[a,b,c,d]` (d = cima): `rd` → `[d,a,b,c]`,
  `ru` → `[b,c,d,a]`. Con meno di quattro elementi ruota tutto lo stack.
  Difeso dal test `test_rotations_preserve_elements_below_top_4`.

**Come tornare indietro:** sono quattro varianti dell'enum `Op` (D4) più voci nelle tabelle `arity`,
`from_token`, `symbol`, `Display` e `apply` — si tolgono da lì. Nella UI sono cinque pulsanti e le loro
scorciatoie: se si togliesse `rd`/`ru`, la riga dello stack resterebbe con `x↔y`, `dup`, `drop`.
Verifica: `./target/debug/rpn -e "1 2 3 4 5 rd"` deve stampare `4`, e con `--stack` mostrare
`[1, 5, 2, 3, 4]` (il primo valore **non** si muove).

### D15 — Storia e undo: un passo per token, tetto di 100, `clear` annullabile
Fase 6a. Il motore tiene la storia internamente (`VecDeque<Vec<Num>>`, più
`pub const MAX_UNDO_DEPTH: usize = 100;`), esposta da `undo() -> bool`, `can_undo()`, `undo_depth()`.

- **Granularità: un passo per token applicato** (un numero impilato, un'operazione eseguita, un `clear`).
  È la granularità degli `Outcome`, quindi la UI potrà fare «un ⌘Z per ogni pressione di tasto» senza
  contare i token: `1 2 3 + +` sono cinque passi, e l'undo torna indietro uno alla volta.
- **Coerente con D5**: i passi dei token riusciti si accodano **al commit** della riga; una riga che
  fallisce non cambia né lo stack né la storia (`undo_depth()` resta invariato).
- **`clear()` è annullabile**: azzerare è un'azione come le altre, e chi sbaglia a premere `C` deve poter
  tornare indietro. Per questo l'enum ha guadagnato `Op::Clear` (arità 0, token `clear`): così `clear` è
  raggiungibile anche dalla riga di comando e produce un normale `Outcome::Applied { op: Op::Clear, top: None }`.
- **Tetto**: 100 passi, i più vecchi si scartano. Una calcolatrice non è un database.
- **Niente redo**, per ora (scelta mia, non richiesta): dopo un undo, una nuova azione è semplicemente una
  nuova azione. Se un giorno serve il redo, si aggiunge qui.
- **REPL**: comandi `u` e `undo` (case-insensitive). Storia vuota → `niente da annullare` su **stderr** e la
  sessione continua.

**Stato attuale dell'enum `Op`** (cresciuto oltre l'elenco di §4, che resta la specifica della fase 2):
`Add Sub Mul Div Dup Swap Drop` · `Neg Percent` · `RollDown RollUp` (D14) · `Clear` (arità 0). Le
scientifiche della fase 6b si aggiungono a questo elenco.

**Come tornare indietro:** la storia vive in `Engine` (`engine.rs`: il campo, i tre metodi pubblici e
l'accodamento nei punti di mutazione); nel REPL è un ramo di `crates/rpn-cli/src/main.rs` più il test.
Tolto quello, il resto del motore non se ne accorge. `Op::Clear` invece resta utile di suo: se lo si
togliesse, `clear` tornerebbe raggiungibile solo via `Engine::clear()`.
Verifica: `printf '1 2 clear\nu\n' | ./target/debug/rpn --stack` deve stampare `[]` e poi `[1, 2]`.

### D16 — Funzioni scientifiche: radianti, domini IEEE, `inv 0` è divisione per zero
Fase 6b. Dieci operazioni nuove nell'enum `Op`, tutte **senza parametri** — quindi la soglia di D4 non si
tocca: `Sqrt Ln Log10 Exp Inv Sin Cos Tan` (arità 1) e `Pi E` (arità **0**: impilano una costante e non
possono dare carenza di stack).

- **Radianti** per `sin`/`cos`/`tan`: è la convenzione matematica, e un eventuale selettore gradi/radianti
  appartiene alla UI, non al motore.
- **Domini IEEE, nessun errore nuovo**: `sqrt` di negativo → `NaN`; `ln`/`log` di 0 → −∞ e di negativo →
  `NaN`; `exp` enorme → ∞. Coerente con D12, che vale sui **token in ingresso**, non sui risultati: il
  motore *produce* NaN e infiniti senza accettarli come numeri digitati.
- **Unica eccezione voluta**: `inv` con X = 0 → `RpnError::DivisionByZero`, perché è la stessa operazione
  di `/` e sarebbe incoerente rifiutare l'infinito da un tasto e produrlo dall'altro.
- **Nessuna dipendenza**: solo `f64::sqrt/ln/log10/exp/sin/cos/tan` e `std::f64::consts::{PI, E}`.

**Come tornare indietro:** si tolgono le varianti dalle tabelle (`Op`, `arity`, `from_token`, `symbol`,
`Display`) e dal `match` in `apply`; nessun'altra parte del motore le conosce. La UI le userà in 6d.
Verifica: `./target/debug/rpn -e "0 ln"` → `-inf`, `-1 sqrt` → `NaN`, `0 inv` → uscita 1 con
`divisione per zero`, `pi 2 / sin` → `1`.

### D17 — Registri e memoria: il livello dei comandi (la soglia di D4, pagata)
Fase 6c. I registri hanno un **parametro** (`sto 3`, `rcl 3`): è esattamente la soglia prevista da D4,
quindi l'enum `Op` non basta più. La migrazione si fa nella forma **minima che regge questo motore** — un
livello di comandi, non una tabella di chiusure.

- Nuovo modulo `crates/rpn-core/src/command.rs`: `pub enum Command { Op(Op), Store(usize), Recall(usize) }`,
  `pub const REGISTERS: usize = 10;`, `Command::arity()` (rispetto allo **stack**: `Store` 1, `Recall` 0) e
  `pub fn parse(tokens: &[&str]) -> Result<Option<(Command, usize)>, RpnError>` che dice **quanti token
  consuma** il comando trovato in testa (2 per `sto`/`rcl`, 1 per le operazioni).
- `Engine::apply_command(&mut self, command: Command) -> Result<Outcome, RpnError>` è il punto unico di
  esecuzione; `apply(op)` conserva la firma e **delega** a lui.
- `Engine` guadagna `registers: [Num; 10]`, tutti a `0`: una `rcl` su un registro mai scritto dà `0`, non
  un errore. `sto` **copia X senza toccare lo stack**; `rcl` **impila** il registro.
- Errori: due varianti nuove di `RpnError`, **nessun simbolo finto nell'enum `Op`**:
  `BadRegister { token }` (es. `sto 12`, `sto`, `sto x`) e
  `CommandStackUnderflow { command, needed, found }`. Quest'ultima esiste proprio per non inventare un `Op`
  per `sto`/`rcl`: `StackUnderflow { op, … }` resta quello delle operazioni e i test esistenti non si toccano.
- `Outcome` guadagna `Stored { register, top }` e `Recalled { register, value, top }`.
- **Undo (D15)**: lo snapshot di un passo ora contiene **anche i registri**. Annullare uno `sto` rimette il
  registro al valore precedente — difeso dal test che verifica `5 sto 3` + `undo` + `rcl 3` → `0`.
- `sto`/`rcl` case-insensitive (`STO`, `Rcl`); `10` resta il numero dieci.

**Come tornare indietro:** i registri sono il modulo `command.rs`, il campo in `Engine`, le due varianti di
`RpnError`/`Outcome` e, in `eval_line`, il consumo dell'argomento. Togliendo quello, il motore torna a `Op`
puro e i test dei registri si cancellano; nient'altro se ne accorge.
Verifica: `printf '5 sto 3\nrcl 3\n' | ./target/debug/rpn --stack` → `[5]` poi `[5, 5]`;
`printf '5 sto 3\nu\n7 rcl 3\n' | ./target/debug/rpn --stack` → finisce con `[5, 7, 0]`.

### D18 — UI: ⌘Z, tastierino scientifico con commutatore, registri in due tempi
Fase 6d.

- **⌘Z = Annulla**: voce `Annulla` nel menu Modifica (selettore `undo:`, ⌘Z) che svuota buffer e attesa,
  chiama `engine.undo()` e aggiorna il display; storia vuota → `niente da annullare` su stderr, come il
  REPL. **Nessun `Ripristina`**: il redo non esiste (D15) e una voce che non fa niente è peggio di una
  voce assente.
- **Tastierino scientifico**: pulsante `sci` 36×36 in alto a destra in una fascia in cima alla contentView
  (che passa da 620 a **660** di altezza) che alterna le due viste. In **standard** la finestra è larga
  **360** con 4 colonne (`x = 16, 100, 184, 268`); in **scientifica** è larga **528** con **6 colonne**, le
  prime due ospitano le dieci funzioni, il tastierino standard **trasla in blocco** di 168 punti e il
  display si allarga a 496. L'angolo in alto a sinistra resta fermo (`setFrameTopLeftPoint` dopo
  `setContentSize`): senza quello la finestra salta, e si vede.
- **Scorciatoie nel namespace `⌥`**, per non collidere con quelle piane e con `⇧`: `⌥Q` √ · `⌥L` ln ·
  `⌥G` log · `⌥X` e^x · `⌥I` 1/x · `⌥P` π · `⌥S` sin · `⌥C` cos · `⌥T` tan · `⌥E` e · `⌥M` STO · `⌥R` RCL.
  `charactersIgnoringModifiers()` **ignora Option** (tiene solo Shift), quindi il controllo su
  `modifierFlags().contains(Option)` va fatto **prima** della mappa piana.
- **Registri in due tempi**: capsule `STO` e `RCL` (7 in tutto, 40×28); premere mette in attesa e la riga X
  mostra `STO _` / `RCL _`; la cifra successiva esegue `Command::Store(n)` / `Recall(n)`; `Esc` annulla;
  **ogni altro tasto annulla l'attesa e viene ignorato** — la regola più prevedibile, e va tenuta così. Se
  c'era un numero in corso, viene impilato **prima** di entrare in attesa.
- **Verificabile senza occhi**: la crate UI ha 8 test che asseriscono i **38 pulsanti** (ognuno con tooltip
  nel formato `descrizione — scorciatoia` e scorciatoia non vuota), la geometria delle due viste, le mappe
  `⌥`, la macchina a stati dell'attesa e il commutatore.

**Come tornare indietro:** ogni pezzo è isolato nella crate UI — ⌘Z è una voce di menu più l'action `undo:`
sulla vista dei tasti; il mondo scientifico è la lista dei dieci tasti, il commutatore e le due larghezze;
i registri sono le due capsule più lo stato di attesa. In nessuno dei tre casi il motore va toccato.
Verifica: con `cargo run -p rpn-ui-macos`, `⌘K` mostra e nasconde le due colonne, `9` poi `⌥Q` dà `3`,
`STO`+`3` memorizza, `RCL`+`3` richiama, `⌘Z` annulla. E `bash scripts/check.sh` verde.

### D19 — UI macOS: pagina scientifica completa a due livelli (2º) e commutatore gradi/radianti
Fase 8e.

- **12 tasti scientifici su due livelli (24 funzioni)**: 2 colonne × 6 righe di tasti 76×76. Livello 1
  (predefinito) e Livello 2 (quando il tasto `2º` è attivo). Ogni posizione cambia titolo, tooltip e azione
  in base al livello attivo. I tooltip seguono rigorosamente il formato `descrizione — scorciatoia`.
- **Tasto `2º`**: pulsante 76×28 collocato sopra la colonna scientifica a `x = 16.0, y = 524.0` (allineato
  alle capsule a destra e alla colonna 0 sotto). Si evidenzia con tinta arancione quando attivo; al click o
  tramite scorciatoia `⌥2` inverte i 12 tasti scientifici.
- **Commutatore gradi/radianti**: pulsante 44×24 posto nell'angolo inferiore sinistro del display
  (`x = 20.0, y = 568.0`, scorciatoia `⌥A`). L'etichetta mostra lo stato corrente (`Deg` o `Rad`) e al click
  commuta `engine.set_angle_mode(..)`. Nessuna conversione aritmetica avviene nella UI.
- **Angolo all'avvio: default `Deg` nella UI**: all'apertura la UI imposta esplicitamente `engine.set_angle_mode(AngleMode::Deg)`
  per parità immediata con la Calcolatrice nativa di macOS. Il motore `rpn-core` resta comunque con default
  `Real` + `Rad` (Fase 8b).
  *Via di ritorno*: se si preferisce partire in radianti, la riga è una sola: la chiamata a `set_angle_mode` all'avvio
  in `RpnController::new()`.
- **Geometria finestra e traslazione**: per fare spazio alla sesta riga di tasti scientifici (`y = 436.0`,
  passo 84), tutto il contenuto superiore trasla verso l'alto di 84 punti: capsule a `y = 524.0`, display a
  `y = 564.0..688.0`, pulsante `sci` a `y = 704.0`, altezza contentView `WINDOW_HEIGHT = 744.0`.
- **Namespace scorciatoie `⌥` a 28 tasti senza collisioni**: le 24 funzioni scientifiche + 2 comandi di
  memoria (`⌥M`, `⌥R`) + tasto `2º` (`⌥2`) + commutatore angolare (`⌥A`) coprono l'intero alfabeto inglese
  (26 lettere) più due cifre (`2` e `3`), senza collisioni tra livello 1 e livello 2. Le scorciatoie da tastiera
  invocano direttamente la funzione indipendentemente dal livello attivo a video.
- **Verificabilità e test**: `all_button_specs()` asserisce **41 pulsanti** (20 tastierino + 7 capsule + 12
  scientifici + 1 commutatore sci + 1 tasto 2º). Test dedicati verificano l'assenza di collisioni tra le
  scorciatoie dei due livelli e la presenza del pulsante del commutatore angolare con i suoi tooltip.

### D20 — Frazioni approssimate: `a b/c`, denominatore massimo configurabile
Fase 9b (motore, CLI, tre UI).

- **Il valore mostrato diventa la frazione più vicina** con denominatore non superiore al massimo scelto:
  `0.5 → 1/2`, `1.5 → 1 1/2`, `π` con limite 1000 → `3 16/113`, `0.123456789` con limite 10 → `1/8`.
  La conversione usa le **frazioni continue** (`crates/rpn-core/src/value/fraction.rs`), vale per i soli
  `Value::Real` e **non** introduce un tipo razionale esatto: il modello `Value { Real, Int }` non cambia.
- **Denominatore massimo**: `{10, 100, 1000, 10000}`, default **1000**. Valore ignoto o corrotto → 1000,
  senza panic. Comando `frac <n>` (CLI e motore), indicatore `FRAC n` nel display, preferenza
  `display_max_denominator` nei file INI/`NSUserDefaults`.
- **Menu Formato**: voce `Frazione` più le quattro voci del denominatore, nelle tre UI; la voce denominate
  agisce con l'indice numerico, non con il testo della voce.
- **Il segno si applica anche agli interi**: `-3` è `-3`, non `3` (difetto misurato e corretto).
  *Come tornare indietro*: si toglie `DisplayFormat::Frac` da `value.rs` (e dai `match` esaustivi: `value.rs`,
  `rpn-prefs::display_format_as_str`/`from_str_lossy`, `rpn-ui-macos::display_format_as_str`), il comando
  `frac` da `command.rs`, e i campi `max_denominator` da `DisplayStyle` — che però è costruito in un
  centinaio di punti: conviene tenere il campo e togliere solo la voce di menu. Il motore torna allo stato
  precedente con `git revert` del commit della fase.

### D21 — Catalogo di conversioni e costanti in una crate di soli dati
Fase 9d (dati, motore, CLI).

- **`rpn-catalog`**: 10 famiglie (lunghezza, massa, temperatura, volume, velocità, pressione, energia, angolo,
  tempo, dati), **78 conversioni** nei due sensi e **10 costanti**. Una tabella, non un'interfaccia: aggiungere
  una conversione = una riga.
- **La temperatura è affine, non lineare**: `°C→°F` = `x·9/5 + 32`, `°C→K` = `x + 273.15`; trattarla come le
  altre è l'errore classico ed è verificata sui punti fissi (0 °C → 32 °F, 100 °C → 212 °F, 0 °C → 273.15 K,
  −40 nei due sensi).
- **I cinque valori SI 2019 sono esatti** (`c`, `h`, `e`, `k_B`, `N_A`): i test li confrontano per uguaglianza,
  non a tolleranza. Gli altri (G, m_e, m_p, g, R) sono CODATA.
- **Motore**: `Op::Conv(u16)` e `Op::Const(u16)`, indici `Copy` e leggeri. La conversione consuma X, scrive
  LAST X e abilita il sollevamento; la costante impila. Indice fuori catalogo → errore, mai panic.
- **CLI**: `conv <da> <a>` e `const <simbolo>`, **solo in forma prefissa** (come `fix 2`). Le forme postfisse
  `<da> <a> conv` e `<simbolo> const` sono state tolte: guardavano un token fisso della riga senza sapere dove
  si trova la scansione e rompevano `2 1 conv m ft` («unità sconosciuta: '2'»). `conv`/`const` senza argomenti
  elencano.
  *Come tornare indietro*: i dati stanno in `crates/rpn-catalog/src/lib.rs` (tabelle `FAMILIES`, `CONVERSIONS`,
  `CONSTANTS`); le operazioni in `rpn-core/src/op.rs` e il dispatch in `engine.rs`; i token in `command.rs`.
  Un tipo razionale esatto al posto di `f64` cambierebbe il motore, non il catalogo.

### D22 — I menu delle tre UI si generano dal catalogo
Fase 9e (menu macOS, GTK, Win32).

- **Nessuna lista scritta a mano**: ogni UI costruisce le voci iterando `FAMILIES` → conversioni e `CONSTANTS`,
  con una funzione **pura** (`build_conversion_menu_spec`, `build_constant_menu_spec`) testabile senza finestra.
  Un test per UI confronta **numero** e **etichette** con il catalogo e un altro aggiunge una voce in memoria e
  verifica che il menu cambi: se il catalogo e il menu divergono, il test è rosso.
- **Le etichette stanno nel catalogo** (`Conversion::menu_label` → `m → ft`, `Constant::menu_label` →
  `c — velocità della luce`, `Family::menu_title`), così le tre UI dicono la stessa cosa.
- **L'azione si risolve da un indice numerico**, mai dal testo mostrato: `tag` dell'`NSMenuItem` su macOS,
  `IDM_CONV_BASE`/`IDM_CONST_BASE` + indice su Win32, parametro `INT32` del `SimpleAction` su GTK. Un test
  cambia l'etichetta e verifica che l'azione non cambi (regola pagata in 4b: aspetto e azione non devono passare
  per la stessa stringa).
- **Dove si vede e dove no**: i dump GTK (`RPN_DUMP_PNG`) fotografano la finestra, **non il popover aperto**; la
  correttezza delle voci è coperta dai test headless. Su Win32 da questo Mac non si può catturare niente: la
  prova è la compilazione cross-target e i test.
  *Come tornare indietro*: le funzioni pure stanno in `spec.rs` di ogni UI (GTK e Win32) e in un modulo della
  macOS; sostituirle con una lista letterale è possibile, ma si perde la garanzia «una riga di tabella → le tre
  interfacce».

### D23 — Etichette dei tasti: `Clear`, `Mod`, `Enter`, e il `CLX` nel programmatore
Fase 9z (richiesta di Stefano, scritta nel messaggio del commit `7618118`).

- **Il testo sul tasto è anche la chiave dell'azione** in macOS e GTK (`handle_action` fa `match action`), quindi
  le grafie nuove si **aggiungono** a quelle vecchie invece di sostituirle: `"C" | "Clear"`, `"MOD" | "Mod"`,
  `"enter" | "Enter" | "ENTER↑"`. Una funzione che riconosce solo la grafia nuova spegne in silenzio il tasto,
  e i test non se ne accorgono perché guardano le tavole, non il dispatch.
- **I token del motore e della CLI non cambiano**: `rpn-core` continua a leggere e stampare `enter`, `MOD`,
  `clear`. Cambia la superficie, non il linguaggio della riga di comando.
- **La `C` esadecimale del programmatore resta `C`**: è un tasto diverso, con l'azione `C_hex`. Con il tasto di
  azzeramento rinominato, la collisione che costringeva a distinguerli per posizione (`sender.tag`) sparisce.
- **La lista interattiva e il catalogo sono due strade per lo stesso fatto**, e devono coincidere in **ogni**
  vista: nel programmatore la lista scriveva `secondary_label: None` a mano, quindi il `⌫` restava senza il `CLX`
  che il catalogo dichiara. La guardia è
  `test_seconda_etichetta_dal_catalogo_in_ogni_vista` (crate Win32), vista **fallire** sul difetto.
- *Come tornare indietro*: le etichette stanno in `crates/rpn-layout/src/catalog.rs` (voce `primary_label`) e in
  `spec.rs` (`title`); le due copie vanno cambiate **insieme**, perché la ricerca della voce di catalogo avviene
  per `primary_label == spec.title`. Le grafie accettate sono in `action.rs` (`action_to_op`, `key_to_action`) e
  nei `handle_action` delle tre UI. La posizione del `Clear` nel programmatore è fissata dal test
  `test_programmer_clear_position_and_clx_fase_9z` in `crates/rpn-layout/src/lib.rs`.

### D24 — Il `2º` è one-shot: si disarma dopo un solo uso
Fase 9z3 (decisione di Stefano, 10/12/2026).

- **Un tasto premuto consuma l'armamento**, sia che abbia eseguito la funzione *seconda* sia la *primaria*:
  è uno *shift*, vale per il tasto successivo (`2º` poi `+` esegue `+` e il `2º` si spegne). Il tasto `2º`
  stesso non consuma, e il **cambio di vista continua a disarmare** come prima.
- **I tasti di modalità e le voci di menu non consumano**: l'angolo (Deg/Rad/Grad), le basi, i 64 bit, il
  commutatore di vista, e le voci di menu (Formato, Aspetto, Conversioni, Costanti, Annulla) hanno metodi
  propri e non passano dall'imbuto dei tasti. Nel codice l'imbuto è `handle_action` nelle tre UI, e il
  disarmo sta in coda a **ogni sua uscita**, escludendo `"2º"` e le pochissime voci di menu che ci
  arrivano davvero (`→HMS`, `→H`, Annulla: vedi `is_menu_action`).
- **Sostituisce la scelta della fase 9k**, che teneva il `2º` armato finché non lo si disarmava a mano.
- *Come tornare indietro*: il disarmo è in coda a `handle_action` — `crates/rpn-ui-macos/src/main.rs`
  (`disarm_second_function`, chiamata nei due punti di uscita), `crates/rpn-ui-gtk/src/ui.rs`
  (`handle_action_core`, che riceve `is_second: &mut bool`, più `disarm_second_function`),
  `crates/rpn-ui-win32/src/spec.rs` (`handle_action`). Togliere quei due richiami per UI riporta al
  comportamento precedente. Le attese sono in `test_second_function_one_shot_dispatch` (macOS),
  `test_gtk_second_function_one_shot_semantics` (GTK) e `test_win32_second_function_one_shot_semantics`
  (Win32, che copre anche il caso dell'angolo), tutte viste **fallire** sul comportamento vecchio.
  Trappola: la GTK passa `is_second` **per riferimento** e riscrive lo stato solo se è cambiato
  (`was_second != is_second`); un chiamante nuovo deve leggere quel valore, non una copia locale.

### D25 — I tasti di memoria sono il registro 0, e i registri si salvano
Fase 9m (specifica: `docs/memory-keys.md`, decisa con Stefano l'8/12/2026; implementazione 9m1–9m3).

- **`MS`/`MR`/`M+`/`M−` non aggiungono niente al motore**: sono `Command::Store(0)`, `Recall(0)`,
  `StoreOp { Add, 0 }` e `StoreOp { Sub, 0 }`. `STO 0` e `MS` scrivono la stessa cella, e questa
  coincidenza si tiene. I registri restano **dieci**, e `STO`/`RCL` restano «tasto, poi una cifra».
- **Il vuoto non esiste** (scelta di Stefano, 10/12/2026: «se mai scritto consideralo 0»): un registro mai
  scritto vale `Real(0.0)`, i registri restano `[Value; REGISTERS]` senza `Option`, e la `M` sul display
  si accende quando il registro 0 è **diverso da zero**.
- **I registri si salvano con le preferenze** e si rileggono all'avvio. Formato: una chiave per registro
  (`register_0 … register_9`) col tipo davanti al valore (`int:42`, `real:1.5`), perché `Value::Int(42)` e
  `Value::Real(42.0)` devono tornare **diversi**: un registro torna uguale, non «uguale a meno della
  formattazione». Un valore corrotto o assente riporta quel registro a `Real(0.0)` senza toccare gli altri,
  e un file scritto prima di questa fase continua a leggersi.
- **Il ripristino è UN SOLO passo di undo** (`Engine::restore_registers`). Stefano aveva scelto che il
  primo `⌘Z` dopo l'avvio annulli la rilettura, il che esclude il metodo muto; ma nemmeno `Command::Store`
  va bene per dieci registri: scrive X, quindi servirebbero dieci `push` più dieci `store` e l'app si
  aprirebbe con dieci valori sulla pila e venti passi di undo. Il metodo prende uno snapshot e lo mette in
  storia una volta sola, e **non tocca pila, `last_x` né sollevamento**.
- *Come tornare indietro*: il metodo sta in `crates/rpn-core/src/engine.rs` (`restore_registers`), il
  formato in `crates/rpn-prefs/src/lib.rs` (`format_register_value`/`parse_register_value`, chiavi
  `register_N`). Per tornare al ripristino muto basta togliere le due righe dello snapshot; per far
  accendere la `M` su «mai scritto» servirebbe `Option<Value>` nei registri, cioè la modifica che questa
  decisione **scarta**. I test sono in `engine.rs` (5 casi, compreso il tetto della storia) e in
  `rpn-prefs` (giro completo con varianti miste, corrotto, file vecchio).

## 4. API proposta — crate `rpn-core` (fase 2)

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

REPL (fase 3): dopo ogni riga valida stampa la cima dello stack; con `--stack` (o `-s`) stampa tutto
lo stack dal basso alla cima (`[3, 4]`, `[]` se vuoto); `q` / `quit` / `exit` esce con 0 (anche in
maiuscolo: la riga viene ripulita dagli spazi e confrontata senza distinzione di caso); `?` stampa
l'aiuto; una riga vuota non fa nulla; **un errore non chiude la sessione** (messaggio su stderr e si
continua con la riga dopo); EOF (Ctrl-D) esce con 0. **`u`** (o `undo`, in qualunque combinazione di
maiuscole) annulla l'ultimo passo e ristampa la cima; con la storia vuota scrive `niente da annullare`
su stderr e **non** chiude la sessione (D15).
Il prompt `rpn> ` si stampa **solo se stdin è un terminale** (`std::io::IsTerminal`), così la sessione
si può alimentare da una pipe senza inquinare l'output.
`--stack` e `-s` valgono **solo in REPL**: insieme a un'espressione one-shot escono con 2
(`errore: l'opzione '--stack' è valida solo in modalità REPL`). Scelta presa in fase 3 e *riportata* dal
delegato invece che fissata dal brief — quindi resta un punto su cui si può tornare.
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
- Comando unico: `bash scripts/check.sh` (fmt + clippy + test). Lo stesso comando gira nell'hook
  pre-commit e nella CI — vedi D11.

## 8. Fasi

| Fase | Contenuto | Verifica |
|---|---|---|
| **1** | progetto, repo git + GitHub, toolchain Rust, design, workspace a crate | `cargo build` verde *(fatto)* |
| **2** | `rpn-core` (`engine`/`op`/`error`) + `rpn-cli` one-shot (`rpn 3 4 +`, `-e`) | **fatto**: 27 test verdi, `clippy -D warnings` pulito, demo `7` e `14` |
| **3** | REPL (errori non fatali, `--stack`, `?`, `q`, prompt solo se stdin è un terminale) + **D12** (solo valori finiti) | **fatto**: 36 test verdi, REPL provato a mano, `rpn -e inf` → `BadNumber` |
| **4** | **sonda UI**: finestra macOS minima (display + tastierino) agganciata a `rpn-core` | l'app si apre e calcola: screenshot della finestra + test del motore |
| **5** | UI macOS completa: tastiera, menu con Copia/Incolla, Dark Mode, bundle `.app`, icona | **fatto** (`2672ff9`): bundle aperto e registrato `Foreground`, CI verde |
| **5c** | resa stile Calcolatrice di macOS: display a 4 righe, quadrati arrotondati, tooltip e scorciatoia su ogni tasto (+ le 4 operazioni di D14 nel motore) | **fatto** (`b2ab48e`, 38 pulsanti con tooltip e scorciatoia *asseriti* da test) |
| **6a** | storia e undo nel motore (un passo per token, tetto 100 passi) + `u`/`undo` nel REPL | **fatto** (`4c853c1`, D15) |
| **6b** | funzioni scientifiche: `sqrt ln log exp inv sin cos tan pi e` — radianti, domini IEEE | **fatto** (`2d7e082`, D16) |
| **6c** | registri e memoria: livello dei comandi con argomento (la soglia di D4, pagata) | **fatto** (`f42116c`, D17) |
| **6d** | UI: ⌘Z, tastierino scientifico (`⌥`+lettera), registri in due tempi | **fatto** (`07c76f8`, D18) |
| **7** | Windows e Linux (`rpn-ui-windows`, `rpn-ui-linux`) | **non verificabili qui**: servono macchine reali |
| **8a** | refactor puro Value { Real, Int } nel motore | **fatto** (`73afd26`) |
| **8b** | funzioni scientifiche nel motore e modalità angolare (deg/rad) | **fatto** (`99856b3`) |
| **8c** | modalità intera a 64 bit e basi numeriche (bin, oct, dec, hex) nel motore | **fatto** (`107edd6`) |
| **8d** | operazioni sui bit a 64 bit nel motore ed errore NotInteger | **fatto** (`32b0f81`) |
| **8e** | UI macOS: pagina scientifica completa (2º) a 24 funzioni e commutatore gradi/radianti | **fatto** (D19, 41 tasti asseriti dai test, 125 test totali) |

La fase 4 è una **sonda**, non la UI: serve a giudicare la resa di `objc2-app-kit` su una finestra
sola, *prima* di investire nella UI completa. Se il look & feel non convince, si cambia strada
(D9) pagando un prototipo, non un mese di lavoro.

Fase 2 e 3 sono scritte da **Gemini CLI locale** (`gemini-3.8-flash`), ognuna seguita dal giro di
verifica: rileggo il diff, rieseguo io `cargo test` e la demo, e correggo con brief mirati.
Nessuna fase si considera chiusa sul resoconto del delegato.

## 9. UI nativa (fasi 4–5)

Target: **macOS**. Crate `crates/rpn-ui-macos`, binario `rpn-app`.

- **Widget di sistema**: `NSApplication` + `NSWindow`; il display è un `NSTextField` di sola
  lettura (monospaziato, allineato a destra); il tastierino è una `NSGridView` di `NSButton`; la
  barra dei menu è `NSMenu` (`⌘Q`, e `⌘Z` per l'undo quando arriverà).
- **L'aritmetica resta solo nel motore**: la UI tiene un `rpn_core::Engine` e traduce i click in
  `Op`/token; nessuna operazione aritmetica nella crate di UI. Un pulsante nuovo si fa aggiungendo
  un `Op` in `rpn-core` e un `NSButton` che lo invoca.
- **Solo macOS**: la crate è `#[cfg(target_os = "macos")]`; sugli altri sistemi non entra nei
  membri del workspace (D10) e il resto continua a compilare.
- **Avvio**: `cargo run -p rpn-ui-macos`. Il `.app` vero (bundle, icona, `Info.plist`) è un passo a
  sé della fase 5.
- **Verifica**: la UI non si testa a unità. Si verifica con uno **screenshot della finestra** (la
  cattura la fa l'agente pilotando il desktop) più i test del motore, che restano l'unica prova
  dell'aritmetica: un pulsante che calcola male è un difetto del motore, e lì c'è il test.
