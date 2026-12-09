# Il tasto EE — specifica dell'inserimento dell'esponente

Stato: **deciso, non ancora implementato**. Deciso con Stefano l'8/12/2026.

## Il difetto di partenza

Nel motore `EE` è dichiarato come operatore a **due operandi** (`Op::Ee`, arità 2): prende due
valori dallo stack e calcola `a × 10^b`. Su una calcolatrice, invece, `EE` non opera su niente:
è un **modo di scrivere il numero**. Premuto dopo un solo numero non ha operandi sufficienti,
ed è per questo che non si comporta come su una HP-41 o su RealCalc.

## Il comportamento deciso

Modello di riferimento: **RealCalc** per il display, HP-41 per la meccanica.

1. Si scrive la **mantissa**: `1.23`.
2. `EE` fa passare alla scrittura dell'**esponente**. Il display mostra `1.23e` e poi
   `1.23e5` man mano che si digitano le cifre.
3. **`EE` su campo vuoto non fa nulla**: nessun cambio di stato, nessun numero inventato.
4. **`EE` premuto una seconda volta** mentre si è già nell'esponente: non fa nulla.
5. **`+/−` dentro l'esponente** ne cambia il segno: `1.23e5` → `1.23e-5`. Fuori dall'esponente
   cambia il segno della mantissa, come già avviene.
6. **La virgola** durante l'esponente viene **ignorata**: l'esponente è un intero.
7. **`⌫` dentro l'esponente** cancella una cifra dell'esponente; quando non ne restano si torna
   alla mantissa, e il `⌫` successivo cancella la mantissa.
8. **Chiusura**: un operatore, `ENTER`, o l'inizio di un nuovo numero finalizzano il valore
   `mantissa × 10^esponente` e lo mettono in X.
9. **Segno della mantissa e segno dell'esponente sono indipendenti**: `+/−` agisce su quello
   del campo in cui stai scrivendo.

## Limiti ed errore

- L'esponente si batte con **tre cifre al massimo** (fino a ±999 di battitura).
- Il limite vero lo impone il calcolo: se `mantissa × 10^esponente` esce dalla portata di un
  `f64` (circa 1,8 × 10^308), si produce un **errore esplicito**, non `inf`.
- Con l'esponente negativo che va sotto la portata (verso 0), vale la stessa regola.

## Dove vive lo stato

**Nel motore**, non nelle tre interfacce. Oggi la mantissa la tengono macOS, GTK e Windows
ognuna per conto suo; il parsing degli interi è già stato spostato nel motore (fase 9q) proprio
per non averne tre copie. L'esponente è la stessa cosa: una sola implementazione, tre
interfacce che si limitano a inoltrare i tasti.

Serve uno stato di digitazione con: buffer della mantissa, buffer dell'esponente (opzionale) e
un indicatore di "sono nell'esponente". Le operazioni da esporre: cifra, virgola, `+/−`, `⌫`,
`EE`, e la finalizzazione (che restituisce il valore da mettere in X).

## Il `EE` come operatore resta

Per la riga di comando `EE` continua a essere l'operatore binario: serve per scrivere in uno
script `1.23 5 ee` → 123000. Sono due percorsi distinti e non si pestano i piedi: la UI non
usa l'operatore, la CLI non usa lo stato di digitazione.

## Test che devono esistere (proprietà, non coordinate)

- `1.23` `EE` `5` finalizza a `123000`;
- `1.23` `EE` `+/−` `5` finalizza a `0.0000123`;
- `EE` su campo vuoto non cambia né il display né la pila;
- `EE` due volte: la seconda non ha effetto;
- `⌫` nell'esponente torna alla mantissa quando l'esponente è vuoto;
- la virgola nell'esponente non ha effetto;
- un esponente che porta il valore fuori portata produce un errore, non `inf`;
- `+/−` fuori dall'esponente cambia la mantissa, dentro cambia l'esponente;
- il display durante la battitura è `1.23e5` (RealCalc), e `1.23e-5` col segno.

## Interfacce da collegare

Le tre UI devono inoltrare al motore: cifre, virgola, `+/−`, `⌫`, `EE` e la finalizzazione, e
leggere dal motore il testo da mostrare durante la battitura. Attualmente ognuna tiene il
proprio buffer: va rimosso o ridotto a un passacarte, altrimenti il difetto delle tre copie
si ripresenta.
