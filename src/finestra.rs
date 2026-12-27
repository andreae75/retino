//! La finestra: la pagina al centro, i comandi in una barra in fondo.
//! Clic a sinistra o a destra della pagina, frecce, PagSu/PagGiù e rotella per sfogliare;
//! F11 (o F) per lo schermo intero, Esc per uscirne.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use rustbox::impostazioni::{Ini, una_copia};
use windows_reactor::*;

use crate::album::Album;
use crate::segnalibri;
use crate::sistema::{self, Comando};

const SFONDO: Color = Color::argb(255, 18, 18, 18);

#[derive(Clone)]
enum Messaggio {
    /// Dalla tastiera o dalla rotella; `None` se l'ascolto è finito.
    Comando(Option<Comando>),
    /// Lo stesso comando, da un clic nella finestra.
    Clic(Comando),
    Pronta,
    Apri,
    Scelto(Option<PathBuf>),
    Rilasciato(DroppedData),
    ChiudiErrore,
    /// L'icona delle impostazioni: apre Plancia alla pagina di Retino.
    Impostazioni,
    /// La risposta alla domanda «spostare nel Cestino?».
    Conferma(ContentDialogResult),
}

struct Retino {
    album: Option<Album>,
    /// Da 0.
    pagina: usize,
    immagine: Option<EncodedImage>,
    errore: Option<String>,
    intero: bool,
    /// 1 = la pagina intera nella finestra.
    zoom: f64,
    /// Lo spazio della finestra quando si è ingrandito (per misurare la pagina).
    area: (f64, f64),
    /// Larghezza e altezza della pagina, lette dall'intestazione dell'immagine.
    misure: Option<(f64, f64)>,
    /// Il file in attesa di conferma per il Cestino.
    da_cancellare: Option<PathBuf>,
    comandi: Arc<Mutex<mpsc::Receiver<Comando>>>,
}

impl Retino {
    fn apri(&mut self, percorso: PathBuf) {
        match Album::apri(&percorso) {
            Ok((album, scelta)) => {
                // Si riprende da dove si era rimasti, se non si è scelta una pagina precisa.
                let riprendi = Ini::di("retino", "Retino").sì_o_no("riprendi", true);
                let pagina = scelta
                    .or_else(|| {
                        riprendi
                            .then(|| segnalibri::leggi(&album.percorso))
                            .flatten()
                    })
                    .unwrap_or(0);
                self.album = Some(album);
                self.errore = None;
                self.zooma(1.0);
                self.vai(pagina);
            }
            Err(e) => self.errore = Some(format!("{e:#}")),
        }
    }

    fn vai(&mut self, pagina: usize) {
        let Some(album) = &mut self.album else {
            return;
        };
        let pagina = pagina.min(album.quante() - 1);
        match album.pagina(pagina) {
            Ok(byte) => {
                self.pagina = pagina;
                self.misure = imagesize::blob_size(&byte)
                    .ok()
                    .map(|m| (m.width as f64, m.height as f64));
                self.immagine = Some(EncodedImage::new(byte));
                segnalibri::salva(&album.percorso, pagina);
            }
            Err(e) => self.errore = Some(format!("Pagina {}: {e:#}", pagina + 1)),
        }
    }

    /// Nel Cestino, così si può recuperare. Un fumetto intero chiude la vista;
    /// una pagina di una cartella lascia il posto alla successiva.
    fn cancella(&mut self, file: PathBuf) {
        if let Err(e) = trash::delete(&file) {
            self.errore = Some(format!("Non riesco a spostarlo nel Cestino: {e}"));
            return;
        }
        let Some(album) = &mut self.album else {
            return;
        };
        if album.e_archivio() || album.quante() == 1 {
            self.album = None;
            self.immagine = None;
            self.pagina = 0;
        } else {
            album.togli(self.pagina);
            self.vai(self.pagina);
        }
    }

    fn zooma(&mut self, zoom: f64) {
        let zoom = zoom.clamp(1.0, 8.0);
        // Vicino a 1 si torna esattamente alla pagina intera.
        self.zoom = if zoom < 1.05 { 1.0 } else { zoom };
        if let Some(area) = sistema::area() {
            self.area = area;
        }
        sistema::ingrandito(self.zoom > 1.0);
    }

    fn comando(&mut self, c: Comando, contesto: &ComponentContext<Self>) {
        // Con la domanda aperta i tasti non devono sfogliare dietro di lei.
        if self.da_cancellare.is_some() {
            return;
        }
        match c {
            Comando::Avanti => {
                let ultima = self.album.as_ref().map_or(0, |a| a.quante() - 1);
                if self.pagina < ultima {
                    self.vai(self.pagina + 1);
                }
            }
            Comando::Indietro => {
                if self.pagina > 0 {
                    self.vai(self.pagina - 1);
                }
            }
            Comando::Prima => self.vai(0),
            Comando::Ultima => self.vai(usize::MAX),
            Comando::SchermoIntero => self.intero = sistema::schermo_intero(!self.intero),
            Comando::Esci => {
                if self.intero {
                    self.intero = sistema::schermo_intero(false);
                }
            }
            Comando::Apri => Self::scegli(contesto),
            Comando::Rilasciato(percorso) => self.apri(percorso),
            Comando::ZoomPiu => self.zooma(self.zoom * 1.25),
            Comando::ZoomMeno => self.zooma(self.zoom / 1.25),
            Comando::ZoomVia => self.zooma(1.0),
            Comando::Cancella => {
                self.da_cancellare = self
                    .album
                    .as_ref()
                    .and_then(|a| a.da_cancellare(self.pagina));
            }
        }
    }

    /// Aspetta il prossimo comando su un altro thread; ne arriva uno per giro.
    fn aspetta(contesto: &ComponentContext<Self>, comandi: &Arc<Mutex<mpsc::Receiver<Comando>>>) {
        let comandi = comandi.clone();
        contesto.spawn_background(move |_| {
            Messaggio::Comando(comandi.lock().ok().and_then(|rx| rx.recv().ok()))
        });
    }

    // La finestra di scelta gira su un altro thread: dentro il ciclo della finestra la farebbe rientrare in sé stessa.
    fn scegli(contesto: &ComponentContext<Self>) {
        contesto.spawn_background(|_| {
            Messaggio::Scelto(
                rfd::FileDialog::new()
                    .set_title("Apri un fumetto")
                    .add_filter(
                        "Fumetti e immagini",
                        &["cbz", "cbr", "zip", "jpg", "jpeg", "png", "webp", "gif"],
                    )
                    .pick_file(),
            )
        });
    }

    fn domanda(&self, vista: &mut ViewContext<Self>) -> View {
        let cosa = self.da_cancellare.as_ref().map_or(String::new(), |f| {
            let nome = f.file_name().unwrap_or_default().to_string_lossy();
            if self.album.as_ref().is_some_and(Album::e_archivio) {
                format!("Il fumetto «{nome}» va nel Cestino.")
            } else {
                format!("La pagina «{nome}» va nel Cestino.")
            }
        });
        ContentDialog::new()
            .is_open(self.da_cancellare.is_some())
            .title("Spostare nel Cestino?")
            .primary_button_text("Sposta nel Cestino")
            .close_button_text("Annulla")
            .on_closed(vista.callback(Messaggio::Conferma))
            .content(
                TextBlock::new()
                    .text(format!("{cosa}\nSi può recuperare dal Cestino."))
                    .text_wrapping(TextWrapping::Wrap)
                    .max_width(380.0),
            )
            .into()
    }

    fn pulsante(icona: Symbol, descrizione: &str, al_clic: Callback<()>) -> View {
        Button::new()
            .style(ButtonStyle::Subtle)
            .on_click(al_clic)
            .automation_name(descrizione)
            .content(SymbolIcon::new().symbol(icona))
            .tooltip(descrizione)
    }

    fn pagina_vista(&self, vista: &mut ViewContext<Self>) -> View {
        let Some(immagine) = &self.immagine else {
            return StackPanel::new()
                .spacing(12.0)
                .horizontal_alignment(HorizontalAlignment::Center)
                .vertical_alignment(VerticalAlignment::Center)
                .children((
                    TextBlock::new()
                        .text("Trascina qui un fumetto")
                        .font_size(22.0)
                        .font_weight(FontWeight::SEMI_BOLD)
                        .foreground(Color::argb(255, 240, 240, 240))
                        .horizontal_alignment(HorizontalAlignment::Center),
                    TextBlock::new()
                        .text("CBR o CBZ, una cartella di immagini o un'immagine.")
                        .foreground(Color::argb(255, 190, 190, 190))
                        .horizontal_alignment(HorizontalAlignment::Center),
                    Button::new()
                        .style(ButtonStyle::Accent)
                        .on_click(vista.message(Messaggio::Apri))
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .content("Apri un fumetto…"),
                ))
                .into();
        };
        if let (true, Some((larga, alta))) = (self.zoom > 1.0, self.misure) {
            // La pagina intera starebbe in questo spazio; ingrandita si scorre con la rotella o le barre.
            let barra = if self.intero { 0.0 } else { 48.0 };
            let (w, h) = (self.area.0, (self.area.1 - barra).max(100.0));
            let scala = (w / larga).min(h / alta) * self.zoom;
            let vista_pagina: View = ScrollViewer::new()
                .horizontal_scroll_bar_visibility(ScrollBarVisibility::Auto)
                .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                .content(
                    Image::new()
                        .source_data(immagine.clone())
                        .stretch(Stretch::Fill)
                        .width(larga * scala)
                        .height(alta * scala)
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .vertical_alignment(VerticalAlignment::Center),
                )
                .into();
            // Una chiave per pagina: la pagina nuova riparte dall'alto.
            return Grid::new()
                .keyed_children([(self.pagina as u64, vista_pagina)])
                .into();
        }
        // Due metà invisibili sopra la pagina: a sinistra si torna indietro, a destra si va avanti.
        let meta = |c: Comando, colonna: i32| {
            Border::new()
                .background(Color::transparent())
                .on_pointer_pressed(
                    vista.callback(move |_: PointerEventInfo| Messaggio::Clic(c.clone())),
                )
                .grid_column(colonna)
        };
        Grid::new()
            .columns([GridLength::STAR, GridLength::STAR])
            .children((
                Image::new()
                    .source_data(immagine.clone())
                    .stretch(Stretch::Uniform)
                    .grid_column_span(2),
                meta(Comando::Indietro, 0),
                meta(Comando::Avanti, 1),
            ))
            .into()
    }

    fn barra(&self, vista: &mut ViewContext<Self>) -> View {
        let posizione = match &self.album {
            Some(a) if self.zoom > 1.0 => format!(
                "{} / {} · {:.0}%",
                self.pagina + 1,
                a.quante(),
                self.zoom * 100.0
            ),
            Some(a) => format!("{} / {}", self.pagina + 1, a.quante()),
            None => String::new(),
        };
        let cmd = |c: Comando| vista.message(Messaggio::Clic(c));
        Border::new()
            .grid_row(2)
            .background(ThemeBrush::SolidBackground)
            .padding(Thickness::new(8.0, 4.0, 8.0, 4.0))
            .content(
                Grid::new()
                    .columns([GridLength::STAR, GridLength::Auto, GridLength::STAR])
                    .children((
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .vertical_alignment(VerticalAlignment::Center)
                            .children((
                                Self::pulsante(
                                    Symbol::OpenFile,
                                    "Apri un fumetto (Ctrl+O)",
                                    vista.message(Messaggio::Apri),
                                ),
                                TextBlock::new()
                                    .text(self.album.as_ref().map_or("", |a| a.titolo.as_str()))
                                    .vertical_alignment(VerticalAlignment::Center)
                                    .margin(Thickness::new(8.0, 0.0, 0.0, 0.0))
                                    .text_trimming(TextTrimming::CharacterEllipsis)
                                    .max_lines(1)
                                    .max_width(300.0),
                            )),
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .grid_column(1)
                            .spacing(4.0)
                            .children((
                                Self::pulsante(
                                    Symbol::Previous,
                                    "Prima pagina (Home)",
                                    cmd(Comando::Prima),
                                ),
                                Self::pulsante(
                                    Symbol::Back,
                                    "Pagina precedente (←)",
                                    cmd(Comando::Indietro),
                                ),
                                TextBlock::new()
                                    .text(posizione)
                                    .margin(Thickness::new(8.0, 0.0, 8.0, 0.0))
                                    .vertical_alignment(VerticalAlignment::Center),
                                Self::pulsante(
                                    Symbol::Forward,
                                    "Pagina successiva (→)",
                                    cmd(Comando::Avanti),
                                ),
                                Self::pulsante(
                                    Symbol::Next,
                                    "Ultima pagina (Fine)",
                                    cmd(Comando::Ultima),
                                ),
                            )),
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .horizontal_alignment(HorizontalAlignment::Right)
                            .grid_column(2)
                            .children((
                                Self::pulsante(
                                    Symbol::FullScreen,
                                    "Schermo intero (F11)",
                                    cmd(Comando::SchermoIntero),
                                ),
                                Self::pulsante(
                                    Symbol::Setting,
                                    "Impostazioni (Plancia)",
                                    vista.message(Messaggio::Impostazioni),
                                ),
                            )),
                    )),
            )
            .into()
    }
}

impl Component for Retino {
    type Input = ();
    type Message = Messaggio;

    fn create(_: &(), contesto: &ComponentContext<Self>) -> Self {
        let comandi = Arc::new(Mutex::new(sistema::ascolta()));
        Self::aspetta(contesto, &comandi);
        contesto.spawn_background(|_| {
            std::thread::sleep(Duration::from_millis(250));
            Messaggio::Pronta
        });
        let mut retino = Retino {
            album: None,
            pagina: 0,
            immagine: None,
            errore: None,
            intero: false,
            da_cancellare: None,
            zoom: 1.0,
            area: (820.0, 980.0),
            misure: None,
            comandi,
        };
        if let Some(percorso) = std::env::args_os().nth(1) {
            retino.apri(percorso.into());
        }
        retino
    }

    fn update(&mut self, messaggio: Messaggio, contesto: &ComponentContext<Self>) {
        match messaggio {
            Messaggio::Comando(Some(c)) => {
                self.comando(c, contesto);
                Self::aspetta(contesto, &self.comandi);
            }
            Messaggio::Clic(c) => self.comando(c, contesto),
            Messaggio::Comando(None) => {}
            Messaggio::Pronta => {
                rustbox::finestra::icona();
                sistema::accetta_file();
                rustbox::unica::aggancia(|file| {
                    if let Some(f) = file.into_iter().next() {
                        sistema::invia(Comando::Rilasciato(f.into()));
                    }
                });
            }
            Messaggio::Apri => Self::scegli(contesto),
            Messaggio::Scelto(Some(p)) => self.apri(p),
            Messaggio::Scelto(None) => {}
            Messaggio::Rilasciato(DroppedData::StorageItems(file)) => {
                if let Some(f) = file.into_iter().next() {
                    self.apri(f.path.into());
                }
            }
            Messaggio::Rilasciato(_) => {}
            Messaggio::ChiudiErrore => self.errore = None,
            Messaggio::Impostazioni => {
                if !rustbox::plancia::apri("retino") {
                    self.errore = Some("Plancia non c'è nella cartella di Retino.".into());
                }
            }
            Messaggio::Conferma(risposta) => {
                let Some(file) = self.da_cancellare.take() else {
                    return;
                };
                if risposta == ContentDialogResult::Primary {
                    self.cancella(file);
                }
            }
        }
    }

    fn view(&self, _: &(), vista: &mut ViewContext<Self>) -> View {
        vista.window_title(match &self.album {
            Some(a) => format!("{} · {}/{} — Retino", a.titolo, self.pagina + 1, a.quante()),
            None => "Retino".into(),
        });
        vista.window_visuals(WindowVisuals::new().client_size(820.0, 980.0));

        let errore: View = match &self.errore {
            Some(e) => InfoBar::new()
                .severity(InfoBarSeverity::Error)
                .title("Non riesco ad aprirlo")
                .message(e.clone())
                .is_open(true)
                .is_closable(true)
                .on_closed(vista.callback(|_| Messaggio::ChiudiErrore))
                .grid_row(1)
                .into(),
            None => View::empty(),
        };
        let barra: View = if self.intero {
            View::empty()
        } else {
            self.barra(vista)
        };

        Border::new()
            .background(SFONDO)
            .drop_policy(
                DragDropPolicy::new()
                    .storage_items(DragDropAction::new(DragDropOperation::Copy).caption("Apri")),
            )
            .on_drop(vista.callback(Messaggio::Rilasciato))
            .content(
                Grid::new()
                    .rows([GridLength::STAR, GridLength::Auto, GridLength::Auto])
                    .children((self.pagina_vista(vista), errore, barra, self.domanda(vista))),
            )
    }
}

pub fn avvia() {
    if una_copia(&Ini::di("retino", "Retino")) {
        let file: Vec<String> = std::env::args_os()
            .skip(1)
            .take(1)
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        if rustbox::unica::passata_a_quella_aperta("retino", &file) {
            return;
        }
    }
    if let Err(e) = App::run_component::<Retino>(()) {
        eprintln!("Impossibile aprire la finestra: {e}");
    }
}
