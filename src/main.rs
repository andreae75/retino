//! Retino: sfoglia fumetti in CBR/CBZ o in cartelle di immagini.
//! Pescatore lo apre quando si sceglie un fumetto in «Completati».
//! La finestra per Windows è in `finestra.rs`, quella per Mac in `mac/`, quella per Linux in `gtk/`;
//! album e segnalibri sono comuni.

// Nella versione finale niente finestra nera del terminale.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(any(windows, target_os = "macos"))]
mod album;
#[cfg(windows)]
mod finestra;
#[cfg(windows)]
mod impostazioni;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(any(windows, target_os = "macos"))]
mod segnalibri;
#[cfg(windows)]
mod sistema;
#[cfg(windows)]
mod unica;

#[cfg(windows)]
fn main() {
    finestra::avvia();
}

#[cfg(target_os = "macos")]
fn main() {
    mac::avvia();
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("Su Linux Retino è nella cartella gtk/: ./installa.sh");
}
