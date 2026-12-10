# tools/layout — banco di prova della disposizione dei tasti

Serve a proporre e a provare spostamenti di tasti **senza ricompilare a ogni tentativo**, senza
perdere di vista che la verità resta `crates/rpn-layout/src/geometry.rs`.

Perché non Figma: le tre UI sono native (AppKit, GTK, Win32 GDI) e le posizioni sono costanti Rust.
Gli editor grafici esportano CSS/HTML per il web, e qui non esiste un punto in cui atterrerebbe.
Questo banco invece disegna **i numeri veri**, presi dalle stesse funzioni che usano le app.

## Il giro

```bash
# 1. i numeri del codice  ->  tools/layout/dump.json
cargo run -p rpn-layout --example dump_layout -- tools/layout/dump.json

# 2. i numeri dentro la pagina  ->  tools/layout/studio.html
python3 tools/layout/make_studio.py
open tools/layout/studio.html            # oppure aprila nella finestra di anteprima
```

Nella pagina: scegli la vista, trascina un tasto (o una colonna / una riga, col pulsante
`Muovi:`), ridimensiona dalle maniglie o scrivi i numeri nei campi. In basso, a destra,
`Copia testo per la chat` o `Scarica proposta .json`: quello è quello che si applica.

```bash
# 3. la proposta  ->  il piano di modifica (candidati in geometry.rs, funzioni in spec.rs)
python3 tools/layout/export.py proposta-layout.json

# 4. dopo aver modificato il codice: il codice fa davvero quello che la pagina chiedeva?
cargo run -q -p rpn-layout --example dump_layout -- tools/layout/dump.json
python3 tools/layout/verify.py proposta-layout.json
cargo test -p rpn-layout
```

`verify.py` è il controllo che chiude il giro: confronta il dump **rigenerato** con i valori della
proposta, e non sa nulla di costanti o blocchi. Se un numero non torna, la modifica è sbagliata
(probabilmente hai toccato la costante giusta nel posto sbagliato, o serve la formula in `spec.rs`).

## I file

| file | che cos'è |
|---|---|
| `dump.json` | **generato**: le tre viste, i gruppi, i tasti con x/y/larghezza/altezza, coordinate canoniche (origine in basso a sinistra) |
| `studio_template.html` | la pagina (l'unico file da modificare a mano) |
| `studio.html` | **generato**: la pagina col dump incorporato, così si apre anche da `file://` |
| `make_studio.py` | costruisce `studio.html` (`--check` verifica che sia in sincrono) |
| `export.py` | proposta → piano di modifica (`piano.md`) |
| `verify.py` | il codice → riproduce la proposta? |
| `check_dump.sh` | il dump committato corrisponde ancora al codice? (e la pagina al dump) |

`dump.json` e `studio.html` sono committati per comodità (si aprono senza compilare), ma sono
**generati**: `bash tools/layout/check_dump.sh` è quello che impedisce loro di invecchiare in
silenzio. Se diverge, rigenera con i comandi del giro.

## Cosa il banco non fa

- **Non tocca il codice.** Propone e verifica; l'applicazione è un atto esplicito.
- **Non conosce le formule.** Alcuni tasti hanno le coordinate scritte a numero dentro `spec.rs`
  o calcolate (`capsule`, `memory`, `bit_row`, `base`): il piano indica la funzione e le costanti
  candidate, ma quale delle due vada toccata lo dice `verify.py`.
- **Non è la UI.** Colori e caratteri sono approssimati: qui si discute la **geometria**, non il
  colore. Il disegno vero resta la finestra dell'app (`cargo run -p rpn-ui-macos` o la GTK).
