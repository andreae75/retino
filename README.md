# Retino

Visualizzatore di fumetti per Windows (WinUI 3, scritto in Rust con `windows-reactor`) e per Mac (AppKit).
Lavora insieme a [Pescatore](https://github.com/andreae75/pescatore): un clic su una copertina
in «Completati», o su «Leggi» in una scheda finita, apre il fumetto qui.

Fa parte di **Rustbox**, una raccolta di programmini in Rust: [Pescatore](https://github.com/andreae75/pescatore) (scarica gallerie), [Retino](https://github.com/andreae75/retino) (legge i fumetti), [Ferry](https://github.com/andreae75/ferry) (copia e sposta file) e [Rustabile](https://github.com/andreae75/rustabile) (musica).

## Cosa apre

- CBR e CBZ in formato ZIP (quelli di Pescatore lo sono); i CBR in formato RAR non ancora.
- Una cartella di immagini, o un'immagine (allora tutta la sua cartella, partendo da lei).
- Le pagine sono in ordine naturale: «pagina 2» viene prima di «pagina 10».

Si apre passando il percorso come argomento, trascinando il file nella finestra (funziona anche
con il Controllo account utente spento, quando WinUI da solo non riceve il trascinamento) o con Ctrl+O.

## Comandi

| Azione | Come |
| --- | --- |
| Pagina successiva | →, ↓, PagGiù, rotella in giù, clic sulla metà destra |
| Pagina precedente | ←, ↑, PagSu, rotella in su, clic sulla metà sinistra |
| Prima / ultima pagina | Home / Fine |
| Schermo intero | Alt+Invio, F11 o F; Esc per uscire |
| Ingrandire / rimpicciolire | Ctrl+rotella, Ctrl+ e Ctrl−; Ctrl+0 torna alla pagina intera. Da ingrandita la rotella fa scorrere la pagina |
| Nel Cestino, dopo la conferma | Canc: il fumetto intero se è un CBR/CBZ, la pagina che si guarda se è una cartella |

Riapre ogni fumetto dall'ultima pagina letta (`%APPDATA%\retino\segnalibri.txt`).

## Impostazioni

`%APPDATA%\retino\impostazioni.ini`:

```ini
una_copia=true   ; solo una copia aperta: un fumetto aperto da Esplora file va nella finestra già aperta
```

Senza il file vale `true`; con `false` ogni fumetto si apre in una finestra sua.

## Installazione

`cargo build --release` produce un solo `Retino.exe`, che usa il Windows App Runtime 2 già
installato. Va nella stessa cartella di Pescatore (per esempio `C:\Bin\Rustbox`), che lo cerca lì.

## Sul Mac

La stessa finestra in versione nativa (AppKit), con le parti comuni di [rustbox](https://github.com/andreae75/rustbox):

```
macos/crea-app.sh
```

compila e mette `Retino.app` in `~/Applications/Rustbox`, dove la trova Pescatore. Un fumetto si apre trascinandolo
sulla finestra o sull'icona nel Dock, con ⌘O o con «Apri con» nel Finder (CBZ, CBR, cartelle e immagini). Sul Mac
c'è sempre una copia sola: i fumetti aperti dopo vanno nella finestra già aperta.

Comandi in più rispetto a Windows: pizzico sul trackpad per ingrandire, ⌃⌘F per lo schermo intero, ⌫ per il
Cestino, trascinamento della pagina ingrandita. I segnalibri sono in `~/Library/Application Support/retino/segnalibri.txt`.
