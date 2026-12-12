//! Un fumetto aperto: le pagine di un CBR/CBZ (archivio ZIP) o le immagini di una cartella,
//! in ordine naturale («pagina 2» prima di «pagina 10»).

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

enum Fonte {
    Zip(zip::ZipArchive<File>),
    Cartella,
}

pub struct Album {
    pub titolo: String,
    /// Il file o la cartella aperta: è anche la chiave del segnalibro.
    pub percorso: PathBuf,
    fonte: Fonte,
    /// Nomi nell'archivio, o percorsi completi per una cartella.
    pagine: Vec<String>,
}

pub fn e_immagine(nome: &str) -> bool {
    let nome = nome.to_ascii_lowercase();
    [".jpg", ".jpeg", ".png", ".webp", ".gif", ".bmp"]
        .iter()
        .any(|e| nome.ends_with(e))
}

fn ordina(nomi: &mut [String]) {
    nomi.sort_by(|a, b| natord::compare_ignore_case(a, b));
}

fn nome(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into()
}

impl Album {
    /// Apre un archivio, una cartella o un'immagine (allora la sua cartella, partendo da lei).
    /// Restituisce anche la pagina da cui partire, se l'ha scelta chi apre.
    pub fn apri(percorso: &Path) -> Result<(Album, Option<usize>)> {
        if percorso.is_dir() {
            return Ok((Self::cartella(percorso)?, None));
        }
        if e_immagine(&percorso.to_string_lossy()) {
            let cartella = percorso.parent().context("immagine senza cartella")?;
            let album = Self::cartella(cartella)?;
            let qui = percorso.to_string_lossy();
            let i = album.pagine.iter().position(|p| *p == qui);
            return Ok((album, i));
        }
        let mut file =
            File::open(percorso).with_context(|| format!("apertura di {}", percorso.display()))?;
        let mut firma = [0u8; 4];
        let _ = file.read(&mut firma);
        if &firma == b"Rar!" {
            bail!(
                "Questo CBR è un archivio RAR: per ora Retino legge solo i CBR in formato ZIP, come quelli di Pescatore."
            );
        }
        let file = File::open(percorso)?;
        let zip = zip::ZipArchive::new(file)
            .with_context(|| format!("{} non è un archivio di fumetto", nome(percorso)))?;
        let mut pagine: Vec<String> = zip
            .file_names()
            .filter_map(Result::ok)
            .filter(|n| e_immagine(n))
            .map(String::from)
            .collect();
        if pagine.is_empty() {
            bail!("In {} non ci sono immagini.", nome(percorso));
        }
        ordina(&mut pagine);
        let titolo = percorso
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into();
        Ok((
            Album {
                titolo,
                percorso: percorso.to_path_buf(),
                fonte: Fonte::Zip(zip),
                pagine,
            },
            None,
        ))
    }

    fn cartella(cartella: &Path) -> Result<Album> {
        let mut pagine: Vec<String> = std::fs::read_dir(cartella)
            .with_context(|| format!("lettura di {}", cartella.display()))?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file() && e_immagine(&p.to_string_lossy()))
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        if pagine.is_empty() {
            bail!("In {} non ci sono immagini.", nome(cartella));
        }
        ordina(&mut pagine);
        Ok(Album {
            titolo: nome(cartella),
            percorso: cartella.to_path_buf(),
            fonte: Fonte::Cartella,
            pagine,
        })
    }

    /// Un archivio si cancella tutto; da una cartella si cancella solo la pagina che si guarda.
    pub fn da_cancellare(&self, pagina: usize) -> Option<PathBuf> {
        match self.fonte {
            Fonte::Zip(_) => Some(self.percorso.clone()),
            Fonte::Cartella => self.pagine.get(pagina).map(PathBuf::from),
        }
    }

    pub fn e_archivio(&self) -> bool {
        matches!(self.fonte, Fonte::Zip(_))
    }

    /// Toglie dall'elenco una pagina appena cancellata.
    pub fn togli(&mut self, pagina: usize) {
        if pagina < self.pagine.len() {
            self.pagine.remove(pagina);
        }
    }

    pub fn quante(&self) -> usize {
        self.pagine.len()
    }

    /// I byte della pagina `i` (da 0), così come sono nel file.
    pub fn pagina(&mut self, i: usize) -> Result<Vec<u8>> {
        let nome = self.pagine.get(i).context("pagina fuori dal fumetto")?;
        let mut byte = Vec::new();
        match &mut self.fonte {
            Fonte::Zip(zip) => {
                zip.by_name(nome)?.read_to_end(&mut byte)?;
            }
            Fonte::Cartella => byte = std::fs::read(nome)?,
        }
        Ok(byte)
    }
}

#[cfg(test)]
mod test {
    #[test]
    fn ordine_naturale() {
        let mut v: Vec<String> = ["p (10).jpg", "p (2).jpg", "P (1).jpg"]
            .map(String::from)
            .to_vec();
        super::ordina(&mut v);
        assert_eq!(v, ["P (1).jpg", "p (2).jpg", "p (10).jpg"]);
    }
}
