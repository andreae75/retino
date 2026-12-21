//! Retino per Linux: la finestra in GTK4. Album e segnalibri sono quelli comuni in `../src`.
//! Una copia sola: un fumetto aperto mentre Retino è già aperto va nella stessa finestra.

#[path = "../../src/album.rs"]
mod album;
mod finestra;
#[path = "../../src/segnalibri.rs"]
mod segnalibri;

use gtk::prelude::*;
use gtk::{gio, glib};

fn main() -> glib::ExitCode {
    let app = gtk::Application::builder()
        .application_id("io.github.andreae75.Retino")
        .flags(gio::ApplicationFlags::HANDLES_OPEN)
        .build();
    app.connect_activate(|app| {
        finestra::di(app);
    });
    app.connect_open(|app, file, _| {
        let f = finestra::di(app);
        if let Some(p) = file.first().and_then(|f| f.path()) {
            f.apri(&p);
        }
    });
    app.run()
}
