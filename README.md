# RPN — calcolatrice in notazione polacca inversa

Calcolatrice RPN scritta in Rust: **un motore** e **tre interfacce native** — macOS (AppKit), Linux
(GTK4 + libadwaita) e Windows (Win32) — più una **CLI** per il terminale.

```console
$ rpn "3 4 +"
7
```

Versione corrente: **0.6.0**. Motore completo, le tre interfacce descritte dalla stessa tavola di tasti, test e
clippy su tre piattaforme, release automatiche sui tag.

## Struttura

| Crate | Cos'è |
|---|---|
| `crates/rpn-core` | il **motore**: pila, operazioni, modi numerici, formati, errori. Non conosce nessuna interfaccia. |
| `crates/rpn-layout` | la **tavola condivisa**: tasti, etichette, azioni, coppie inverse, capsule, geometrie, cicli. |
| `crates/rpn-prefs` | le **preferenze su file** (INI), con percorso iniettabile così i test non toccano quelle vere. |
| `crates/rpn-cli` | la CLI, binario `rpn`. |
| `crates/rpn-ui-macos` | l'app macOS, binario `rpn-app`. |
| `crates/rpn-ui-gtk` | l'app Linux, binario `rpn-app-gtk`. |
| `crates/rpn-ui-win32` | l'app Windows, binario `rpn-app-win32`. |

**La regola delle dipendenze**: le interfacce e la CLI dipendono dal motore, mai il contrario. Tavola e
preferenze sono condivise, così le tre interfacce mostrano gli stessi tasti e leggono le stesse impostazioni:
cambiare un'etichetta o un tasto si fa **in un posto solo**.

## Scaricare ed eseguire

Dalla pagina delle [Release](https://github.com/smanelli/RPN/releases), per ogni versione:

| file | cos'è |
|---|---|
| `RPN.app.zip` | l'app macOS: scompatta e trascina `RPN.app` dove vuoi |
| `RPN-linux-x86_64.tar.gz` | l'app Linux (GTK4) |
| `RPN-windows-x86_64.zip` | l'app Windows dentro lo zip |
| `rpn-cli-macos-arm64` | la CLI per macOS |
| `rpn-cli-linux-x86_64` | la CLI per Linux |
| `rpn-cli-windows-x86_64.exe` | la CLI per Windows |

Gli eseguibili **non sono firmati**: Windows mostrerà l'avviso di SmartScreen («Ulteriori informazioni» →
«Esegui comunque») e macOS chiederà conferma per un'app non identificata. È la conseguenza normale di
distribuire senza certificato di firma, non un segno che qualcosa non va.

## Costruire dai sorgenti

```bash
bash scripts/check.sh              # fmt + clippy + test: la stessa cosa che girano l'hook e la CI
cargo build --release              # CLI in target/release/rpn
bash scripts/make-app-bundle.sh    # bundle macOS in target/RPN.app (solo su macOS)
bash scripts/install-hooks.sh      # una volta per clone: check.sh a ogni commit
```

Le UI richiedono le rispettive librerie di sistema: **gtk4** e **libadwaita** (pacchetti di sviluppo) per la
Linux, il solo SDK di sistema per macOS e Windows. Il motore e la CLI non hanno dipendenze.

## La CLI

```bash
rpn "3 4 +"          # 7         un'espressione dagli argomenti
rpn -e "3 4 + 2 *"   # 14        un'espressione come stringa
rpn -s               # REPL con la pila mostrata dopo ogni riga
rpn                  # REPL
rpn -V               # versione
```

Nel REPL: `?` mostra l'aiuto, `u` annulla l'ultimo passo, `q` esce.

**Aritmetica e pila** — `+ - * /`, `neg`, `inv`, `sq`, `sqrt`, `cube`, `cbrt`, `pow`, `yroot`, `%` (percentuale
di un valore), `ncr`, `npr`, `mod`, `dpct` (variazione percentuale), `fact`, `dup`, `swap`, `drop`, `enter`,
`lastx`, `clx`, `clear`.

**Scientifiche** — `sin cos tan` e le inverse `asin acos atan`, le iperboliche `sinh cosh tanh` e le inverse
`asinh acosh atanh`, `exp`, `exp10`, `ln`, `log`, `pi`, `e`, `ee`.

**Bit a bit** (in modo intero) — `not and or xor`, `shl`, `shr`, `rol`, `ror`, `bswap`.

**Comandi** — `deg`/`rad`/`grad` (unità angolare), `int`/`real` (modo numerico), `hex`/`dec`/`oct`/`bin` (base),
`sto n` e `rcl n` (registri), `sto+ n`, `sto− n`, `sto× n`, `sto÷ n` (aritmetica sui registri),
`norm`, `fix n`, `sci n`, `eng n` (formati numerici), `hms` e `h` (ore/gradi ↔ minuti/secondi).

## La tastiera

- **Base a cinque colonne**: i numeri nelle prime quattro, e nella quinta `EE`, `MOD`, `nCr`, `nPr`, `Δ%`.
  `π` ed `e` sono le **seconde funzioni** di `1` e `2`; `⌫` ha `CLX` come seconda funzione.
- **Pagina scientifica a 12 tasti, ognuno con le due funzioni visibili insieme**: `x²`/`√x`, `x³`/`∛x`,
  `xʸ`/`ʸ√x`, `10ˣ`/`log`, `eˣ`/`ln`, `sin`/`sin⁻¹`, `cos`/`cos⁻¹`, `tan`/`tan⁻¹`, `sinh`/`sinh⁻¹`,
  `cosh`/`cosh⁻¹`, `tanh`/`tanh⁻¹`, `1/x`/`x!`. Il tasto `2º` arma la seconda funzione.
- **Capsule**: `x⇄y`, `LSTx`, `drop`, `STO`, `RCL`.
- **Display**: quattro righe etichettate `T:`, `Z:`, `Y:`, `X:` e il numero di valori nella pila in alto a
  destra; l'indicatore del formato compare solo quando il formato non è quello normale.
- **Aspetto**: tre stati — *Sistema*, *Chiaro*, *Scuro* — su tutte e tre le interfacce.

## Qualità e processo

- `bash scripts/check.sh` = `fmt` + `clippy` (con i warning trattati come errori) + test. È **la stessa cosa**
  che l'hook di pre-commit e la CI eseguono a ogni push, su **tre** piattaforme.
- I test sono **ermetici**: non scrivono mai nelle preferenze vere dell'utente (il percorso è iniettabile), e
  non dipendono l'uno dall'altro.
- Le release nascono **automaticamente** dai tag `v*`: pacchetti per le tre piattaforme e pubblicazione.

## Documenti

- `DESIGN.md` — ambito, decisioni prese **con la via di ritorno**, API e fasi di lavoro.
- `LICENSE` — MIT. Autore: Stefano Manelli.
