//! Retino: sfoglia fumetti in CBR/CBZ o in cartelle di immagini.
//! Pescatore lo apre quando si sceglie un fumetto in «Completati».

// Nella versione finale niente finestra nera del terminale.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod album;
#[cfg(windows)]
mod finestra;
#[cfg(windows)]
mod impostazioni;
#[cfg(windows)]
mod segnalibri;
#[cfg(windows)]
mod sistema;
#[cfg(windows)]
mod unica;

#[cfg(windows)]
fn main() {
    finestra::avvia();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Retino esiste solo per Windows.");
}
