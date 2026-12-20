# RPN — calcolatrice in notazione polacca inversa

Calcolatrice RPN scritta in Rust: **un motore** e **tre interfacce native** — macOS (AppKit), Linux
(GTK4 + libadwaita) e Windows (Win32) — più una **CLI** per il terminale. Con frazioni approssimate,
conversioni di unità di misura e costanti fisiche.

```console
$ rpn "3 4 +"
7
$ rpn "frac 1000 3.14159265358979"
3 16/113
```

Versione pubblicata: **0.10.0**.

## Struttura

| Crate | Cos'è |
|---|---|
| `crates/rpn-core` | il **motore**: pila, operazioni, modi numerici, formati, frazioni, errori. Non conosce nessuna interfaccia. |
| `crates/rpn-catalog` | il **catalogo**: 10 famiglie di unità (78 conversioni) e 10 costanti fisiche. Solo dati. |
| `crates/rpn-layout` | la **tavola condivisa**: tasti, etichette, azioni, coppie inverse, capsule, geometrie, cicli. |
| `crates/rpn-prefs` | le **preferenze su file** (INI), con percorso iniettabile così i test non toccano quelle vere. |
| `crates/rpn-cli` | la CLI, binario `rpn`. |
| `crates/rpn-ui-macos` | l'app macOS, binario `rpn-app`. |
| `crates/rpn-ui-gtk` | l'app Linux, binario `rpn-app-gtk`. |
| `crates/rpn-ui-win32` | l'app Windows, binario `rpn-app-win32`. |

**La regola delle dipendenze**: le interfacce e la CLI dipendono dal motore e dal catalogo, mai il contrario.
Tavola, preferenze e catalogo sono condivisi: un'etichetta, un tasto o un'unità di misura si aggiungono **in un
posto solo**, e le tre interfacce li mostrano senza sapere niente dei dettagli.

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
| `rpn-<ver>-1-x86_64.pkg.tar.zst` | il pacchetto Arch Linux |
| `rpn_<ver>-1_amd64.deb` | il pacchetto Debian / Ubuntu |
| `rpn-<ver>-1.fcNN.x86_64.rpm` | il pacchetto Fedora |

Gli eseguibili **non sono ancora firmati**: Windows mostrerà l'avviso di SmartScreen («Ulteriori informazioni» →
«Esegui comunque») e macOS chiederà conferma per un'app non identificata. È la conseguenza normale di
distribuire senza certificato di firma, non un segno che qualcosa non va. Il progetto ha una
[politica di firma](CODE_SIGNING.md) e ha in corso la richiesta di firma gratuita per l'open source alla
SignPath Foundation: da lì in poi gli eseguibili Windows saranno firmati.

## Installare su Arch Linux

Il pacchetto è in `packaging/arch/` e si costruisce dalle sorgenti del tag:

```bash
git clone https://github.com/smanelli/RPN.git && cd RPN/packaging/arch
makepkg -si          # compila, impacchetta e installa
```

Installa **due binari** — `rpn-app-gtk` (l'interfaccia) e `rpn` (la CLI) — più la voce di menu e l'icona.
Dipendenze: `gtk4` e `libadwaita`. Ogni pacchetto nasce **dalla stessa sorgente del tag**, non da binari
ripacchettizzati.

## Installare su Debian / Ubuntu

Il pacchetto `.deb` è fra i file della release; le dipendenze (`libgtk-4-1`, `libadwaita-1-0`) le
risolve il gestore dei pacchetti:

```bash
sudo apt install ./rpn_<ver>-1_amd64.deb
```

Si costruisce dal repository con:

```bash
bash packaging/debian/build.sh     # produce dist/rpn_<ver>-1_<arch>.deb
```

## Installare su Fedora

Il pacchetto `.rpm` è fra i file della release:

```bash
sudo dnf install ./rpn-<ver>-1.fcNN.x86_64.rpm
```

La ricetta è `packaging/fedora/rpn.spec`; si costruisce in un sistema Fedora con
`bash packaging/fedora/build.sh` (servono `rpm-build cargo rust gtk4-devel libadwaita-devel`).

## Costruire dai sorgenti

```bash
bash scripts/check.sh              # fmt + clippy + test: la stessa cosa che girano l'hook e la CI
cargo build --release              # CLI in target/release/rpn
bash scripts/make-app-bundle.sh    # bundle macOS in target/RPN.app (solo su macOS)
bash scripts/install-hooks.sh      # una volta per clone: check.sh a ogni commit
```

Le UI richiedono le rispettive librerie di sistema: **gtk4** e **libadwaita** (pacchetti di sviluppo) per la
Linux, il solo SDK di sistema per macOS e Windows. Motore, catalogo e CLI non hanno dipendenze.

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
`asinh acosh atanh`, `exp`, `exp10`, `ln`, `log`, `pi`, `e`, `ee` (mantissa ed esponente: `2 enter 3 ee` → 2000).

**Bit a bit** (in modo intero) — `not and or xor`, `shl`, `shr`, `rol`, `ror`, `bswap`.

**Comandi** — `deg`/`rad`/`grad` (unità angolare), `int`/`real` (modo numerico), `hex`/`dec`/`oct`/`bin` (base),
`sto n` e `rcl n` (registri; il numero va **dopo** il comando), `sto+ n`, `sto− n`, `sto× n`, `sto÷ n`
(aritmetica sui registri), `hms` e `h` (ore/gradi ↔ minuti/secondi).

**Formati numerici** — `norm`, `fix n`, `sci n`, `eng n`, e **`frac n`** per le frazioni approssimate con
denominatore massimo `n`:

```console
$ rpn "frac 1000 3.14159265358979"     # 3 16/113   (π con denominatore fino a 1000)
$ rpn "frac 1000 -3"                   # -3
$ rpn "frac 10 0.123456789"            # 1/8
$ rpn "norm 1 3 /"                     # 0.3333333333333333
```

La frazione è **una scelta di formato**, non un tasto: vale per ogni numero finché non si torna a `norm`.

**Conversioni di unità** — `x conv <da> <a>`:

```console
$ rpn "1 conv m ft"         # 3.280839895013123
$ rpn "32 conv °F K"        # 273.15
$ rpn "-40 conv °F °C"      # -40
$ rpn "1 conv km/h m/s"     # 0.2777777777777778
$ rpn conv                  # elenca tutte le 78 conversioni
```

Le dieci famiglie: **lunghezza** (`m ft in cm mi km yd nmi`), **massa** (`kg lb g oz t`), **temperatura**
(`°C °F K` — l'unica **affine**: scala *e* scostamento, quindi i punti fissi tornano nei due sensi), **volume**
(`l gal qt m3 ml fl-oz`), **velocità** (`km/h m/s mph kn`), **pressione** (`bar psi atm kPa torr`), **energia**
(`J cal kWh MJ eV btu kJ`), **angolo** (`deg rad grad`), **tempo** (`h min s d ms`), **dati**
(`B b KB KiB MB MiB GB GiB TB TiB`).

Le conversioni sono **coppie esplicite**, non una matrice completa: esiste `qt → l` ma non `qt → ml`. Per
sapere esattamente cosa è disponibile: `rpn conv`, che le elenca tutte con famiglia, simboli e nomi.

**Costanti fisiche** — `const <simbolo>`:

```console
$ rpn "const c 2 *"         # 599584916        (c = 299 792 458 m/s, esatto)
$ rpn "const R"             # 8.31446261815324 (J/(mol·K))
$ rpn const                 # elenca le costanti con i loro valori
```

Sono dieci, con i valori **esatti** delle definizioni SI dove esistono: `c`, `h`, `e` (carica elementare),
`k_B`, `N_A`, `g`, `G`, `m_e`, `m_p`, `R`.

## La tastiera

- **Base a cinque colonne**: i numeri nelle prime quattro, e nella quinta `EE`, `MOD`, `nCr`, `nPr`, `Δ%`.
  `π` ed `e` sono le **seconde funzioni** di `1` e `2`; `⌫` ha `CLX` come seconda funzione.
- **Pagina scientifica a 12 tasti, ognuno con le due funzioni visibili insieme**: `x²`/`√x`, `x³`/`∛x`,
  `xʸ`/`ʸ√x`, `10ˣ`/`log`, `eˣ`/`ln`, `sin`/`sin⁻¹`, `cos`/`cos⁻¹`, `tan`/`tan⁻¹`, `sinh`/`sinh⁻¹`,
  `cosh`/`cosh⁻¹`, `tanh`/`tanh⁻¹`, `1/x`/`x!`. Il tasto `2º` arma la seconda funzione.
- **Capsule**: `x⇄y`, `LSTx`, `drop`, `STO`, `RCL`.
- **Display**: quattro righe etichettate `T:`, `Z:`, `Y:`, `X:` e il numero di valori nella pila in alto a
  destra; l'indicatore del formato (`FIX 2`, `SCI 3`, …) compare solo quando il formato non è quello normale.
- **Aspetto**: tre stati — *Sistema*, *Chiaro*, *Scuro*.

### Menu

Le tre interfacce hanno gli stessi comandi nei loro menu, e le voci che dipendono dai dati sono **generate dal
catalogo** (aggiungere un'unità là la fa comparire nei menu, senza toccare le interfacce):

- *Formato numerico* — normale, fisso, scientifico, ingegneria, **frazioni** e i quattro denominatori massimi
  (10, 100, 1000, 10000).
- *Conversioni* — un sottomenu per ognuna delle dieci famiglie.
- *Costanti* — le dieci costanti fisiche.
- *Angolo* — gradi, radianti, gradi centesimali.
- *Aspetto* — sistema, chiaro, scuro.

## Qualità e processo

- `bash scripts/check.sh` = `fmt` + `clippy` (con i warning trattati come errori) + test. È **la stessa cosa**
  che l'hook di pre-commit e la CI eseguono a ogni push, su **tre** piattaforme — Windows compresa, dove clippy
  gira per il target `x86_64-pc-windows-msvc`.
- I test sono **ermetici**: non scrivono mai nelle preferenze vere dell'utente (il percorso è iniettabile), e
  non dipendono l'uno dall'altro.
- Le release nascono **automaticamente** dai tag `v*`: pacchetti per le tre piattaforme e pubblicazione.
- Ogni decisione di progetto è in `DESIGN.md` **con la sua via di ritorno**: cosa fare se un giorno si decidesse
  il contrario.

## Documenti

- `DESIGN.md` — ambito, decisioni (D1…D22) con la via di ritorno, API e fasi di lavoro.
- `CODE_SIGNING.md` — la politica di firma: cosa è firmato, da chi, e cosa non lo è.
- `LICENSE` — MIT. Autore: Stefano Manelli.
