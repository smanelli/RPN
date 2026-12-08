# Politica di firma del codice

RPN è un progetto open source con licenza **MIT**. I pacchetti pubblicati nella pagina delle
release sono costruiti dalla CI di questo repository, mai a mano.

## Windows — firma con SignPath Foundation

Stato: **domanda in preparazione** (non ancora approvata). Finché non è approvata, l'eseguibile
Windows è **non firmato** e Windows SmartScreen mostra l'avviso consueto per i programmi scaricati
da Internet.

Quando l'ammissione sarà approvata:

- saranno firmati **solo** gli eseguibili Windows costruiti dalla CI di questo repository
  (`rpn-app-win32.exe` e `rpn.exe`), pubblicati nelle release;
- il certificato è emesso **a SignPath Foundation**, non a una persona: la chiave privata resta su
  un modulo hardware di SignPath e non è mai nelle mani del manutentore;
- ogni release richiede un'**approvazione manuale** prima della firma;
- dichiarazione richiesta dal programma, da riportare qui:

  > Free code signing provided by SignPath.io, certificate by SignPath Foundation

- per verificare una firma: `signtool verify /pa /v rpn-app-win32.exe` (Windows), oppure
  proprietà del file → *Firma digitale*.

## macOS

Il bundle `RPN.app` è **non firmato e non notarile**: per aprirlo la prima volta serve il clic
destro → *Apri*. Firmare e notarizzare per macOS richiede un account Apple Developer a pagamento;
non è previsto al momento.

## Linux

I pacchetti Linux (Arch, e in futuro altri) sono costruiti dalle sorgenti del tag corrispondente.
Il pacchetto Arch include il `PKGBUILD` usato, quindi il processo è ispezionabile e ripetibile.

## Cosa non sarà mai firmato

Nessun artefatto costruito fuori dalla CI, nessun binario di terzi, nessun eseguibile modificato a
mano. Se un file pubblicato non è tra quelli elencati qui sopra, non porta la firma del progetto.
