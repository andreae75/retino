//! Mette l'icona dentro il programma. `retino.ico` è ricavata da `data/retino.svg` (16–256 pixel).

fn main() {
    println!("cargo:rerun-if-changed=retino.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut risorse = winresource::WindowsResource::new();
    risorse.set_icon("retino.ico");
    // Il nome che Windows mostra in "Apri con" e in Gestione attività.
    risorse.set("FileDescription", "Retino");
    risorse.set("ProductName", "Retino");
    risorse
        .compile()
        .expect("impossibile aggiungere l'icona al programma");
}
