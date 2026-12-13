# Retino

Visualizzatore di fumetti per Windows (WinUI 3, scritto in Rust con `windows-reactor`).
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

Stanno in Plancia, il pannello di Rustbox: l'icona con l'ingranaggio in basso a destra la apre
alla pagina di Retino. «Riprendi dalla pagina dove eri rimasto» e «solo una copia aperta»
(un fumetto aperto da Esplora file va nella finestra già aperta).

## Installazione

`cargo build --release` produce un solo `Retino.exe`, che usa il Windows App Runtime 2 già
installato. Va nella stessa cartella di Pescatore (per esempio `C:\Bin\Rustbox`), che lo cerca lì.
