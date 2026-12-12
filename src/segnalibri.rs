//! L'ultima pagina letta di ogni fumetto, per riprendere da lì.
//! Un file di testo in `%APPDATA%\retino`: una riga per fumetto, «pagina<TAB>percorso».

use std::path::{Path, PathBuf};

/// Oltre questo numero si dimenticano i più vecchi.
const QUANTI: usize = 500;

fn file() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("retino").join("segnalibri.txt"))
}

fn righe() -> Vec<(usize, String)> {
    let Some(testo) = file().and_then(|f| std::fs::read_to_string(f).ok()) else {
        return Vec::new();
    };
    testo
        .lines()
        .filter_map(|r| {
            let (n, p) = r.split_once('\t')?;
            Some((n.parse().ok()?, p.to_string()))
        })
        .collect()
}

pub fn leggi(fumetto: &Path) -> Option<usize> {
    let chiave = fumetto.to_string_lossy();
    righe()
        .into_iter()
        .find(|(_, p)| *p == chiave)
        .map(|(n, _)| n)
}

/// Il più recente va in cima.
pub fn salva(fumetto: &Path, pagina: usize) {
    let Some(f) = file() else { return };
    let chiave = fumetto.to_string_lossy().into_owned();
    let mut v = righe();
    v.retain(|(_, p)| *p != chiave);
    v.insert(0, (pagina, chiave));
    v.truncate(QUANTI);
    let testo: String = v.iter().map(|(n, p)| format!("{n}\t{p}\n")).collect();
    if let Some(cartella) = f.parent() {
        let _ = std::fs::create_dir_all(cartella);
    }
    let _ = std::fs::write(f, testo);
}
