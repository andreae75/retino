//! La finestra: la pagina al centro, i comandi in una barra in fondo.
//! Clic a sinistra o a destra della pagina, frecce, PagSu/PagGiù, spazio e rotella per sfogliare;
//! F11, F o Alt+Invio per lo schermo intero, Esc per uscirne; Ctrl+rotella, Ctrl+ e Ctrl− per
//! ingrandire, e da ingrandita la pagina si sposta con la rotella o trascinandola.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, gio, glib, pango};

use crate::album::Album;
use crate::segnalibri;

const CSS: &str = ".retino-pagina { background: #121212; }";

pub struct Finestra {
    finestra: gtk::ApplicationWindow,
    scorre: gtk::ScrolledWindow,
    figura: gtk::Picture,
    titolo: gtk::Label,
    numero: gtk::Label,
    barra: gtk::ActionBar,
    album: RefCell<Option<Album>>,
    pagina: Cell<usize>,
    zoom: Cell<f64>,
    /// La rotella del trackpad, sommata finché non basta per voltare pagina.
    rotella: Cell<f64>,
}

/// Le impostazioni di Retino, quelle che scrive Plancia.
pub fn impostazioni() -> rustbox::impostazioni::Ini {
    rustbox::impostazioni::Ini::di("retino", "Retino")
}

/// La finestra di Retino: quella che c'è, o una nuova.
pub fn di(app: &gtk::Application) -> Rc<Finestra> {
    thread_local! {
        static UNICA: RefCell<Option<Rc<Finestra>>> = const { RefCell::new(None) };
    }
    if let Some(f) = UNICA.with_borrow(|u| u.clone()) {
        f.finestra.present();
        return f;
    }
    let f = crea(app);
    UNICA.set(Some(f.clone()));
    f.finestra.present();
    f
}

fn bottone(icona: &str, aiuto: &str) -> gtk::Button {
    let b = gtk::Button::from_icon_name(icona);
    b.set_tooltip_text(Some(aiuto));
    b.add_css_class("flat");
    b
}

fn crea(app: &gtk::Application) -> Rc<Finestra> {
    if let Some(schermo) = gdk::Display::default() {
        let css = gtk::CssProvider::new();
        css.load_from_string(CSS);
        gtk::style_context_add_provider_for_display(&schermo, &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
    // I fumetti si leggono su fondo scuro.
    if let Some(i) = gtk::Settings::default() {
        i.set_gtk_application_prefer_dark_theme(true);
    }

    let figura = gtk::Picture::builder()
        .content_fit(gtk::ContentFit::Contain)
        .can_shrink(true)
        .hexpand(true)
        .vexpand(true)
        .build();
    let scorre = gtk::ScrolledWindow::builder()
        .child(&figura)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .build();
    scorre.add_css_class("retino-pagina");

    let titolo = gtk::Label::builder()
        .label("Apri un fumetto con Ctrl+O, o trascinalo qui")
        .ellipsize(pango::EllipsizeMode::Middle)
        .xalign(0.0)
        .build();
    let numero = gtk::Label::new(None);
    numero.add_css_class("numeric");

    let apri = bottone("document-open-symbolic", "Apri un fumetto (Ctrl+O)");
    let indietro = bottone("go-previous-symbolic", "Pagina precedente (←)");
    let avanti = bottone("go-next-symbolic", "Pagina successiva (→)");
    let meno = bottone("zoom-out-symbolic", "Rimpicciolisci (Ctrl−)");
    let piu = bottone("zoom-in-symbolic", "Ingrandisci (Ctrl+)");
    let intero = bottone("view-fullscreen-symbolic", "Schermo intero (F11)");
    let cestino = bottone("user-trash-symbolic", "Nel Cestino (Canc)");
    let regola = bottone("emblem-system-symbolic", "Impostazioni (Plancia)");

    let centro = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    centro.append(&indietro);
    centro.append(&numero);
    centro.append(&avanti);

    let barra = gtk::ActionBar::new();
    barra.pack_start(&apri);
    barra.pack_start(&titolo);
    barra.set_center_widget(Some(&centro));
    barra.pack_end(&regola);
    barra.pack_end(&cestino);
    barra.pack_end(&intero);
    barra.pack_end(&piu);
    barra.pack_end(&meno);

    let radice = gtk::Box::new(gtk::Orientation::Vertical, 0);
    radice.append(&scorre);
    radice.append(&barra);

    let finestra = gtk::ApplicationWindow::builder()
        .application(app)
        .title("Retino")
        .icon_name("io.github.andreae75.Retino")
        .default_width(900)
        .default_height(1000)
        .child(&radice)
        .build();

    let f = Rc::new(Finestra {
        finestra,
        scorre,
        figura,
        titolo,
        numero,
        barra,
        album: RefCell::default(),
        pagina: Cell::new(0),
        zoom: Cell::new(1.0),
        rotella: Cell::new(0.0),
    });

    let collega = |b: &gtk::Button, azione: fn(&Rc<Finestra>)| {
        let f = Rc::downgrade(&f);
        b.connect_clicked(move |_| {
            if let Some(f) = f.upgrade() {
                azione(&f);
            }
        });
    };
    collega(&apri, |f| f.scegli());
    collega(&indietro, |f| f.sfoglia(-1));
    collega(&avanti, |f| f.sfoglia(1));
    collega(&meno, |f| f.zooma(f.zoom.get() / 1.25));
    collega(&piu, |f| f.zooma(f.zoom.get() * 1.25));
    collega(&intero, |f| f.schermo_intero());
    collega(&cestino, |f| f.cestino());
    collega(&regola, |f| {
        if !rustbox::plancia::apri("retino") {
            f.avviso("Plancia non c'è", "Installa Plancia, il pannello di Rustbox, per cambiare le impostazioni.");
        }
    });

    // Fuori dallo schermo intero la barra torna.
    f.finestra.connect_fullscreened_notify({
        let f = Rc::downgrade(&f);
        move |w| {
            if let Some(f) = f.upgrade() {
                f.barra.set_visible(!w.is_fullscreen());
            }
        }
    });

    // Clic sulla metà sinistra o destra della pagina.
    let clic = gtk::GestureClick::new();
    clic.connect_released({
        let f = Rc::downgrade(&f);
        move |_, _, x, _| {
            if let Some(f) = f.upgrade()
                && f.zoom.get() == 1.0
            {
                f.sfoglia(if x < f.scorre.width() as f64 / 2.0 { -1 } else { 1 });
            }
        }
    });
    f.scorre.add_controller(clic);

    // Da ingrandita, la pagina si sposta trascinandola.
    let tira = gtk::GestureDrag::new();
    let inizio = Rc::new(Cell::new((0.0, 0.0)));
    tira.connect_drag_begin({
        let f = Rc::downgrade(&f);
        let inizio = inizio.clone();
        move |_, _, _| {
            if let Some(f) = f.upgrade() {
                inizio.set((f.scorre.hadjustment().value(), f.scorre.vadjustment().value()));
            }
        }
    });
    tira.connect_drag_update({
        let f = Rc::downgrade(&f);
        move |_, dx, dy| {
            if let Some(f) = f.upgrade()
                && f.zoom.get() > 1.0
            {
                let (x, y) = inizio.get();
                f.scorre.hadjustment().set_value(x - dx);
                f.scorre.vadjustment().set_value(y - dy);
            }
        }
    });
    f.scorre.add_controller(tira);

    // La rotella volta pagina; con Ctrl ingrandisce; da ingrandita fa scorrere.
    let rotella = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
    rotella.set_propagation_phase(gtk::PropagationPhase::Capture);
    rotella.connect_scroll({
        let f = Rc::downgrade(&f);
        move |c, _, dy| {
            let Some(f) = f.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if c.current_event_state().contains(gdk::ModifierType::CONTROL_MASK) {
                f.zooma(f.zoom.get() * if dy < 0.0 { 1.25 } else { 0.8 });
                return glib::Propagation::Stop;
            }
            if f.zoom.get() > 1.0 {
                return glib::Propagation::Proceed;
            }
            let somma = f.rotella.get() + dy;
            if somma.abs() >= 1.0 {
                f.rotella.set(0.0);
                f.sfoglia(if somma > 0.0 { 1 } else { -1 });
            } else {
                f.rotella.set(somma);
            }
            glib::Propagation::Stop
        }
    });
    f.scorre.add_controller(rotella);

    let tasti = gtk::EventControllerKey::new();
    tasti.set_propagation_phase(gtk::PropagationPhase::Capture);
    tasti.connect_key_pressed({
        let f = Rc::downgrade(&f);
        move |_, tasto, _, mod_| {
            let Some(f) = f.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if f.tasto(tasto, mod_) { glib::Propagation::Stop } else { glib::Propagation::Proceed }
        }
    });
    f.finestra.add_controller(tasti);

    // Un file trascinato nella finestra si apre.
    let lascia = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
    lascia.connect_drop({
        let f = Rc::downgrade(&f);
        move |_, valore, _, _| {
            let (Some(f), Ok(file)) = (f.upgrade(), valore.get::<gdk::FileList>()) else {
                return false;
            };
            match file.files().first().and_then(|x| x.path()) {
                Some(p) => {
                    f.apri(&p);
                    true
                }
                None => false,
            }
        }
    });
    f.finestra.add_controller(lascia);

    f.aggiorna();
    f
}

impl Finestra {
    pub fn apri(self: &Rc<Self>, percorso: &Path) {
        match Album::apri(percorso) {
            Ok((album, scelta)) => {
                // Si riprende da dove si era rimasti, se non si è scelta una pagina precisa
                // e «riprendi» non è spento in Plancia.
                let riprendi = impostazioni().sì_o_no("riprendi", true);
                let pagina = scelta
                    .or_else(|| riprendi.then(|| segnalibri::leggi(&album.percorso)).flatten())
                    .unwrap_or(0);
                self.album.replace(Some(album));
                self.zoom.set(1.0);
                self.vai(pagina);
            }
            Err(e) => self.avviso("Non riesco ad aprirlo", &format!("{e:#}")),
        }
    }

    fn vai(self: &Rc<Self>, pagina: usize) {
        let esito = {
            let mut album = self.album.borrow_mut();
            let Some(album) = album.as_mut() else { return };
            let pagina = pagina.min(album.quante().saturating_sub(1));
            album
                .pagina(pagina)
                .map_err(|e| format!("Pagina {}: {e:#}", pagina + 1))
                .and_then(|byte| {
                    gdk::Texture::from_bytes(&glib::Bytes::from_owned(byte))
                        .map_err(|_| format!("Pagina {}: immagine che non riesco a leggere", pagina + 1))
                })
                .map(|t| (pagina, t, album.percorso.clone()))
        };
        match esito {
            Ok((pagina, immagine, percorso)) => {
                self.pagina.set(pagina);
                segnalibri::salva(&percorso, pagina);
                self.figura.set_paintable(Some(&immagine));
                self.applica_zoom();
                self.scorre.hadjustment().set_value(0.0);
                self.scorre.vadjustment().set_value(0.0);
                self.aggiorna();
            }
            Err(e) => self.avviso("Non riesco a mostrare la pagina", &e),
        }
    }

    fn sfoglia(self: &Rc<Self>, quanto: i64) {
        let quante = self.album.borrow().as_ref().map_or(0, Album::quante);
        if quante == 0 {
            return;
        }
        let nuova = (self.pagina.get() as i64 + quante_limitate(quanto)).clamp(0, quante as i64 - 1) as usize;
        if nuova != self.pagina.get() {
            self.vai(nuova);
        }
    }

    fn zooma(self: &Rc<Self>, zoom: f64) {
        if self.album.borrow().is_none() {
            return;
        }
        let zoom = zoom.clamp(1.0, 8.0);
        self.zoom.set(if zoom < 1.05 { 1.0 } else { zoom });
        self.applica_zoom();
        self.aggiorna();
    }

    /// A 1 la pagina sta tutta nella finestra; più grande, la finestra la fa scorrere.
    fn applica_zoom(&self) {
        let zoom = self.zoom.get();
        let politica = if zoom > 1.0 { gtk::PolicyType::Automatic } else { gtk::PolicyType::Never };
        self.scorre.set_policy(politica, politica);
        let Some(immagine) = self.figura.paintable().filter(|_| zoom > 1.0) else {
            self.figura.set_size_request(-1, -1);
            return;
        };
        let (w, h) = (self.scorre.width() as f64, self.scorre.height() as f64);
        let (iw, ih) = (immagine.intrinsic_width() as f64, immagine.intrinsic_height() as f64);
        if iw <= 0.0 || ih <= 0.0 || w <= 0.0 || h <= 0.0 {
            return;
        }
        let scala = (w / iw).min(h / ih) * zoom;
        self.figura.set_size_request((iw * scala) as i32, (ih * scala) as i32);
    }

    fn aggiorna(&self) {
        let album = self.album.borrow();
        match album.as_ref() {
            Some(a) => {
                self.finestra.set_title(Some(&format!("{} — Retino", a.titolo)));
                self.titolo.set_label(&a.titolo);
                let zoom = self.zoom.get();
                self.numero.set_label(&if zoom > 1.0 {
                    format!("{} / {} · {:.0}%", self.pagina.get() + 1, a.quante(), zoom * 100.0)
                } else {
                    format!("{} / {}", self.pagina.get() + 1, a.quante())
                });
            }
            None => {
                self.finestra.set_title(Some("Retino"));
                self.titolo.set_label("Apri un fumetto con Ctrl+O, o trascinalo qui");
                self.numero.set_label("");
                self.figura.set_paintable(gdk::Paintable::NONE);
            }
        }
    }

    fn schermo_intero(&self) {
        if self.finestra.is_fullscreen() {
            self.finestra.unfullscreen();
        } else {
            self.finestra.fullscreen();
        }
    }

    fn tasto(self: &Rc<Self>, tasto: gdk::Key, m: gdk::ModifierType) -> bool {
        use gdk::Key;
        let ctrl = m.contains(gdk::ModifierType::CONTROL_MASK);
        let alt = m.contains(gdk::ModifierType::ALT_MASK);
        match tasto {
            Key::o | Key::O if ctrl => self.scegli(),
            Key::q | Key::w if ctrl => self.finestra.close(),
            Key::plus | Key::equal | Key::KP_Add if ctrl => self.zooma(self.zoom.get() * 1.25),
            Key::minus | Key::KP_Subtract if ctrl => self.zooma(self.zoom.get() / 1.25),
            Key::_0 | Key::KP_0 if ctrl => self.zooma(1.0),
            Key::Return | Key::KP_Enter if alt => self.schermo_intero(),
            Key::F11 | Key::f | Key::F if !ctrl => self.schermo_intero(),
            Key::Escape if self.finestra.is_fullscreen() => self.finestra.unfullscreen(),
            Key::Right | Key::Down | Key::Page_Down | Key::space if !ctrl => self.sfoglia(1),
            Key::Left | Key::Up | Key::Page_Up | Key::BackSpace if !ctrl => self.sfoglia(-1),
            Key::Home => self.vai(0),
            Key::End => self.vai(usize::MAX),
            Key::Delete | Key::KP_Delete => self.cestino(),
            _ => return false,
        }
        true
    }

    fn scegli(self: &Rc<Self>) {
        let filtro = gtk::FileFilter::new();
        filtro.set_name(Some("Fumetti e immagini"));
        for e in ["cbz", "cbr", "zip", "jpg", "jpeg", "png", "webp", "gif", "bmp"] {
            filtro.add_suffix(e);
        }
        let filtri = gio::ListStore::new::<gtk::FileFilter>();
        filtri.append(&filtro);
        let dialogo = gtk::FileDialog::builder().title("Apri un fumetto").filters(&filtri).build();
        let f = self.clone();
        dialogo.open(Some(&self.finestra), gio::Cancellable::NONE, move |esito| {
            if let Some(p) = esito.ok().and_then(|file| file.path()) {
                f.apri(&p);
            }
        });
    }

    /// Chiede, poi sposta nel Cestino (così si può recuperare): il fumetto intero, o la pagina
    /// che si guarda se è una cartella di immagini.
    fn cestino(self: &Rc<Self>) {
        let Some((file, archivio)) = self.album.borrow().as_ref().and_then(|a| {
            a.da_cancellare(self.pagina.get()).map(|p| (p, a.e_archivio()))
        }) else {
            return;
        };
        let nome = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let testo = if archivio {
            format!("Il fumetto «{nome}» va nel Cestino.\nSi può recuperare dal Cestino.")
        } else {
            format!("La pagina «{nome}» va nel Cestino.\nSi può recuperare dal Cestino.")
        };
        let domanda = gtk::AlertDialog::builder()
            .message("Spostare nel Cestino?")
            .detail(testo)
            .buttons(["Annulla", "Sposta nel Cestino"])
            .cancel_button(0)
            .default_button(1)
            .build();
        let f = self.clone();
        domanda.choose(Some(&self.finestra), gio::Cancellable::NONE, move |scelta| {
            if scelta != Ok(1) {
                return;
            }
            match gio::File::for_path(&file).trash(gio::Cancellable::NONE) {
                Ok(()) => f.cancellato(&file),
                Err(e) => f.avviso("Non riesco a spostarlo nel Cestino", &e.to_string()),
            }
        });
    }

    /// Dopo il Cestino: un fumetto intero chiude la vista, una pagina lascia il posto alla successiva.
    fn cancellato(self: &Rc<Self>, _file: &PathBuf) {
        let chiudi = {
            let mut album = self.album.borrow_mut();
            let Some(a) = album.as_mut() else { return };
            if a.e_archivio() || a.quante() == 1 {
                true
            } else {
                a.togli(self.pagina.get());
                false
            }
        };
        if chiudi {
            self.album.replace(None);
            self.pagina.set(0);
            self.zoom.set(1.0);
            self.applica_zoom();
            self.aggiorna();
        } else {
            self.vai(self.pagina.get());
        }
    }

    fn avviso(&self, titolo: &str, testo: &str) {
        gtk::AlertDialog::builder()
            .message(titolo)
            .detail(testo)
            .build()
            .show(Some(&self.finestra));
    }
}

/// Un passo alla volta: la rotella veloce non salta pagine.
fn quante_limitate(quanto: i64) -> i64 {
    quanto.clamp(-1, 1)
}
