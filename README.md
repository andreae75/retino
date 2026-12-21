# Retino

Visualizzatore di fumetti per Windows (WinUI 3, scritto in Rust con `windows-reactor`) per Mac (AppKit) e per Linux (GTK4).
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

## Su Linux

La finestra è in `gtk/` (GTK4): la pagina al centro e una barra in fondo con apri, pagine,
zoom, schermo intero e Cestino. Album e segnalibri sono gli stessi delle altre versioni
(`~/.config/retino/segnalibri.txt`).

- Si sfoglia con clic sulla metà sinistra o destra, frecce, PagSu/PagGiù, spazio e rotella;
  Home e Fine per la prima e l'ultima pagina.
- F11, F o Alt+Invio per lo schermo intero (la barra sparisce), Esc per uscirne.
- Ctrl+rotella, Ctrl+ e Ctrl− ingrandiscono, Ctrl+0 torna alla pagina intera; da ingrandita
  la pagina si sposta con la rotella o trascinandola.
- Canc, dopo la conferma, manda nel Cestino il fumetto, o la pagina se è una cartella.
- Si apre passando il percorso, trascinando il file nella finestra o con Ctrl+O. Una copia
  sola: un fumetto aperto con Retino già aperto va nella stessa finestra.
- Pescatore per Linux lo usa se trova il comando `retino`.

Per installarlo per l'utente (in `~/.local`, senza sudo; servono Rust e GTK 4.12):

```sh
./installa.sh
```

Provato su Ubuntu 26.04 con GNOME 50, con un fumetto CBZ di prova: pagine, clic, frecce,
zoom e segnalibro. Il Cestino e lo schermo intero non sono ancora stati provati su Linux.
