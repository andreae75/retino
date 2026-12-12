//! `%APPDATA%\retino\impostazioni.ini`: per ora una voce sola.
//!
//! ```ini
//! una_copia=true   ; true: un fumetto aperto da Esplora file va nella finestra già aperta
//! ```

pub struct Impostazioni {
    pub una_copia: bool,
}

impl Impostazioni {
    pub fn carica() -> Self {
        let mut imp = Impostazioni { una_copia: true };
        let Some(file) = dirs::config_dir().map(|d| d.join("retino").join("impostazioni.ini"))
        else {
            return imp;
        };
        let testo = std::fs::read_to_string(file).unwrap_or_default();
        for riga in testo.lines() {
            let riga = riga.split(';').next().unwrap_or("").trim();
            if let Some((chiave, valore)) = riga.split_once('=')
                && chiave.trim() == "una_copia"
            {
                imp.una_copia = !matches!(valore.trim(), "false" | "no" | "0");
            }
        }
        imp
    }
}
