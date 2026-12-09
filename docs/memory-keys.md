# I tasti di memoria — specifica

Stato: **deciso, non implementato**. Deciso con Stefano l'8/12/2026.

## Cosa si aggiunge

Quattro tasti, in **tutte e tre le modalità**: `MS`, `MR`, `M+`, `M−`, come su RealCalc.

- `MS` scrive X nel registro 0 (sovrascrive);
- `MR` richiama il registro 0 in X, con il lift di sempre;
- `M+` somma X al registro 0;
- `M−` sottrae X dal registro 0.

Il registro 0 **è** M: non esistono due memorie. `STO 0` e `MS` fanno la stessa cosa, e questa
coincidenza va tenuta, non aggirata.

I registri restano **dieci, da 0 a 9**: `STO`/`RCL` non cambiano comportamento in questa fase
(si preme `STO` e poi una cifra). L'estensione a 000-999 è un lavoro a sé, non deciso.

## Disposizione

Una riga dedicata, appoggiata al posto libero che ogni vista ha davvero. Tasti dello stesso
stile delle capsule: 40 × 28, arrotondati, a x = 184, 232, 280, 328 (la stessa griglia delle
capsule).

| modalità | riga memoria (y) | base display | altezza finestra |
|---|---|---|---|
| standard | 476 | 480 → 516 | 660 → 696 |
| scientifica | 596 | 600 → 636 | 780 → 816 |
| programmatore | 612 | invariata (660) | invariata (840) |

Nel programmatore la riga non costa altezza: fra la riga dei bit (564..608) e la base del
display (660) restano 52 punti, e una riga da 28 ci sta in mezzo.

Nelle altre due viste la riga va sopra quella delle capsule (440..468 in standard, 560..588 in
scientifica) e la finestra cresce di 36 punti. **Il display resta alto 180 punti**: è una
regola già verificata dai test, e va rispettata anche qui.

## Indicatore

Un `M` discreto sul display quando il registro 0 non è vuoto, come su RealCalc. Serve a
rispondere alla domanda «c'è qualcosa in memoria?» senza richiamare niente.

## Persistenza

**I registri sopravvivono alla chiusura.** Si salvano con le preferenze (stesse regole di
`view_mode`, `angle_mode`, `appearance`) e si rileggono all'avvio. I valori vanno scritti nel
formato che il motore già usa per `Value`, non come testo formattato: un registro deve tornare
uguale, non «uguale a meno dell'arrotondamento del display».

## Cosa NON cambia

- `STO` e `RCL`: restano «tasto, poi una cifra», dieci registri;
- il numero di registri: dieci;
- la semantica del lift su `MR` e su `RCL`, che deve restare la stessa.

## Test che devono esistere

- `MS` con X = 42 fa `MR` → 42;
- `M+` due volte con X = 5 lascia 10 nel registro 0;
- `M−` con X = 5 su 10 lascia 5;
- `MS` sovrascrive senza sommare;
- `STO 0` seguito da `MR` restituisce quello che `MR` stesso ha scritto: registro 0 e M sono
  la stessa cella;
- i registri sopravvivono a un salvataggio e a una rilettura delle preferenze;
- il `M` compare sul display solo quando il registro 0 non è vuoto;
- le quattro finestre hanno le altezze della tabella, e il display resta di 180 punti in tutte.
