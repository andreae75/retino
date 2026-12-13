//! La finestra per Mac: la pagina al centro, i comandi in una barra in fondo.
//! Clic a sinistra o a destra della pagina, frecce, PagSu/PagGiù, spazio e rotella per
//! sfogliare; ⌃⌘F (o F) per lo schermo intero, Esc per uscirne; pizzico o ⌘+ / ⌘− per
//! ingrandire, e da ingrandita la pagina si sposta con la rotella o trascinandola.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{AnyThread, DefinedClass, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAlert, NSAlertStyle, NSAppearance, NSAppearanceCustomization, NSAppearanceNameDarkAqua, NSApplication, NSApplicationDelegate,
    NSBackingStoreType, NSBezierPath, NSButton, NSColor, NSEvent, NSEventModifierFlags, NSFont, NSImage,
    NSLayoutAttribute, NSLayoutConstraintOrientation, NSLineBreakMode, NSStackView, NSStackViewDistribution,
    NSTextField, NSView, NSWindow, NSWindowDelegate, NSWindowStyleMask,
};
use objc2_foundation::{
    MainThreadMarker, NSArray, NSData, NSEdgeInsets, NSFileManager, NSNotification, NSPoint, NSRect, NSSize, NSURL,
};
use rustbox::mac::{self as rb, Barra, Bersaglio, Voce, ns};

use crate::album::Album;
use crate::segnalibri;

/// Quello che la vista della pagina disegna: lo legge lei, senza toccare lo stato.
#[derive(Default)]
struct Disegno {
    immagine: Option<Retained<NSImage>>,
    /// 1 = la pagina intera nella finestra.
    zoom: f64,
    /// Lo spostamento della pagina ingrandita, in punti.
    spostamento: (f64, f64),
    /// La rotella del trackpad, sommata finché non basta per voltare pagina.
    rotella: f64,
}

define_class!(
    /// La pagina: si disegna da sé, adattata allo spazio o ingrandita.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "RetinoPagina"]
    #[ivars = RefCell<Disegno>]
    struct Pagina;

    impl Pagina {
        #[unsafe(method(acceptsFirstResponder))]
        fn accetta(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn primo_clic(&self, _: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn disegna(&self, _: NSRect) {
            let b = self.bounds();
            NSColor::colorWithWhite_alpha(0.07, 1.0).setFill();
            NSBezierPath::fillRect(b);
            let mut d = self.ivars().borrow_mut();
            let Some(immagine) = d.immagine.clone() else { return };
            let s = immagine.size();
            if s.width <= 0.0 || s.height <= 0.0 {
                return;
            }
            let (w, h) = (b.size.width, b.size.height);
            let scala = (w / s.width).min(h / s.height) * d.zoom;
            let (larga, alta) = (s.width * scala, s.height * scala);
            // La pagina ingrandita non si allontana dai bordi; più piccola dello spazio resta al centro.
            let tieni = |v: f64, fuori: f64| if fuori > 0.0 { v.clamp(-fuori / 2.0, fuori / 2.0) } else { 0.0 };
            d.spostamento = (tieni(d.spostamento.0, larga - w), tieni(d.spostamento.1, alta - h));
            let x = (w - larga) / 2.0 + d.spostamento.0;
            let y = (h - alta) / 2.0 + d.spostamento.1;
            immagine.drawInRect(NSRect::new(NSPoint::new(x, y), NSSize::new(larga, alta)));
        }

        #[unsafe(method(mouseDown:))]
        fn clic(&self, evento: &NSEvent) {
            if self.ivars().borrow().zoom > 1.0 {
                return;
            }
            let punto = self.convertPoint_fromView(evento.locationInWindow(), None);
            if self.ivars().borrow().immagine.is_none() {
                apri_scelto(self.mtm());
            } else if punto.x < self.bounds().size.width / 2.0 {
                comando(Comando::Indietro);
            } else {
                comando(Comando::Avanti);
            }
        }

        #[unsafe(method(mouseDragged:))]
        fn trascina(&self, evento: &NSEvent) {
            if self.ivars().borrow().zoom > 1.0 {
                self.sposta(evento.deltaX(), -evento.deltaY());
            }
        }

        #[unsafe(method(scrollWheel:))]
        fn rotella(&self, evento: &NSEvent) {
            let piu = evento.modifierFlags();
            let (dx, dy) = (evento.scrollingDeltaX(), evento.scrollingDeltaY());
            if piu.contains(NSEventModifierFlags::Command) || piu.contains(NSEventModifierFlags::Control) {
                if dy > 0.0 {
                    comando(Comando::ZoomPiu);
                } else if dy < 0.0 {
                    comando(Comando::ZoomMeno);
                }
                return;
            }
            if self.ivars().borrow().zoom > 1.0 {
                self.sposta(dx, -dy);
                return;
            }
            let dy = if evento.hasPreciseScrollingDeltas() { dy } else { dy * 40.0 };
            let giro = {
                let mut d = self.ivars().borrow_mut();
                d.rotella += dy;
                let giro = if d.rotella <= -40.0 {
                    Some(Comando::Avanti)
                } else if d.rotella >= 40.0 {
                    Some(Comando::Indietro)
                } else {
                    None
                };
                if giro.is_some() {
                    d.rotella = 0.0;
                }
                giro
            };
            if let Some(c) = giro {
                comando(c);
            }
        }

        #[unsafe(method(magnifyWithEvent:))]
        fn pizzico(&self, evento: &NSEvent) {
            let z = con(|s| s.zoom).unwrap_or(1.0);
            zooma(z * (1.0 + evento.magnification()));
        }

        #[unsafe(method(keyDown:))]
        fn tasto(&self, evento: &NSEvent) {
            let testo = evento.charactersIgnoringModifiers().map(|s| s.to_string()).unwrap_or_default();
            let c = match evento.keyCode() {
                124 | 125 | 121 => Some(Comando::Avanti),
                123 | 126 | 116 => Some(Comando::Indietro),
                115 => Some(Comando::Prima),
                119 => Some(Comando::Ultima),
                53 => Some(Comando::Esci),
                51 | 117 => Some(Comando::Cancella),
                _ if testo == " " => Some(Comando::Avanti),
                _ if testo.eq_ignore_ascii_case("f") => Some(Comando::SchermoIntero),
                _ => None,
            };
            match c {
                Some(c) => comando(c),
                None => unsafe {
                    let _: () = msg_send![super(self), keyDown: evento];
                },
            }
        }
    }
);

impl Pagina {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(RefCell::new(Disegno { zoom: 1.0, ..Default::default() }));
        unsafe { msg_send![super(this), init] }
    }

    fn sposta(&self, dx: f64, dy: f64) {
        {
            let mut d = self.ivars().borrow_mut();
            d.spostamento.0 += dx;
            d.spostamento.1 += dy;
        }
        self.setNeedsDisplay(true);
    }

    fn mostra(&self, immagine: Option<Retained<NSImage>>, zoom: f64, da_capo: bool) {
        {
            let mut d = self.ivars().borrow_mut();
            d.immagine = immagine;
            d.zoom = zoom;
            if da_capo {
                d.spostamento = (0.0, 0.0);
            }
        }
        self.setNeedsDisplay(true);
    }
}

#[derive(Clone, Copy)]
enum Comando {
    Avanti,
    Indietro,
    Prima,
    Ultima,
    SchermoIntero,
    Esci,
    Cancella,
    ZoomPiu,
    ZoomMeno,
    ZoomVia,
}

struct Stato {
    album: Option<Album>,
    /// Da 0.
    pagina: usize,
    zoom: f64,
    finestra: Retained<NSWindow>,
    vista: Retained<Pagina>,
    accoglienza: Retained<NSStackView>,
    barra: Retained<NSStackView>,
    titolo: Retained<NSTextField>,
    posizione: Retained<NSTextField>,
    pulsanti: Vec<Retained<NSButton>>,
}

thread_local! {
    static STATO: RefCell<Option<Stato>> = const { RefCell::new(None) };
    /// I fumetti aperti prima che la finestra ci sia (dal Finder, da Pescatore).
    static DA_APRIRE: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
}

fn con<R>(f: impl FnOnce(&mut Stato) -> R) -> Option<R> {
    STATO.with_borrow_mut(|s| s.as_mut().map(f))
}

/// Un avviso, fuori da ogni prestito dello stato: gira un ciclo tutto suo.
fn avviso(titolo: &str, testo: &str) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let a = NSAlert::new(mtm);
    a.setAlertStyle(NSAlertStyle::Warning);
    a.setMessageText(&ns(titolo));
    a.setInformativeText(&ns(testo));
    a.runModal();
}

impl Stato {
    fn apri(&mut self, percorso: &Path) -> Result<(), String> {
        let (album, scelta) = Album::apri(percorso).map_err(|e| format!("{e:#}"))?;
        // Si riprende da dove si era rimasti, se non si è scelta una pagina precisa.
        let pagina = scelta.or_else(|| segnalibri::leggi(&album.percorso)).unwrap_or(0);
        self.album = Some(album);
        self.zoom = 1.0;
        self.vai(pagina)
    }

    fn vai(&mut self, pagina: usize) -> Result<(), String> {
        let Some(album) = &mut self.album else { return Ok(()) };
        let pagina = pagina.min(album.quante() - 1);
        let byte = album.pagina(pagina).map_err(|e| format!("Pagina {}: {e:#}", pagina + 1))?;
        let immagine = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(&byte))
            .ok_or_else(|| format!("Pagina {}: immagine che non riesco a leggere", pagina + 1))?;
        self.pagina = pagina;
        segnalibri::salva(&album.percorso, pagina);
        self.vista.mostra(Some(immagine), self.zoom, true);
        self.aggiorna();
        Ok(())
    }

    fn zooma(&mut self, zoom: f64) {
        let zoom = zoom.clamp(1.0, 8.0);
        // Vicino a 1 si torna esattamente alla pagina intera.
        self.zoom = if zoom < 1.05 { 1.0 } else { zoom };
        let immagine = self.vista.ivars().borrow().immagine.clone();
        self.vista.mostra(immagine, self.zoom, self.zoom == 1.0);
        self.aggiorna();
    }

    /// Titolo, posizione e pulsanti come lo stato.
    fn aggiorna(&self) {
        let (titolo, posizione) = match &self.album {
            Some(a) if self.zoom > 1.0 => (
                format!("{} · {}/{}", a.titolo, self.pagina + 1, a.quante()),
                format!("{} / {} · {:.0}%", self.pagina + 1, a.quante(), self.zoom * 100.0),
            ),
            Some(a) => (
                format!("{} · {}/{}", a.titolo, self.pagina + 1, a.quante()),
                format!("{} / {}", self.pagina + 1, a.quante()),
            ),
            None => ("Retino".into(), String::new()),
        };
        self.finestra.setTitle(&ns(&titolo));
        self.titolo
            .setStringValue(&ns(self.album.as_ref().map_or("", |a| a.titolo.as_str())));
        self.posizione.setStringValue(&ns(&posizione));
        self.accoglienza.setHidden(self.album.is_some());
        for p in &self.pulsanti {
            p.setEnabled(self.album.is_some());
        }
        if self.album.is_none() {
            self.vista.mostra(None, 1.0, true);
        }
    }

    /// Quello che va nel Cestino col tasto Canc: il fumetto intero, o la pagina di una cartella.
    fn da_cancellare(&self) -> Option<(PathBuf, String)> {
        let album = self.album.as_ref()?;
        let file = album.da_cancellare(self.pagina)?;
        let nome = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let testo = if album.e_archivio() {
            format!("Il fumetto «{nome}» va nel Cestino.")
        } else {
            format!("La pagina «{nome}» va nel Cestino.")
        };
        Some((file, testo))
    }

    /// Dopo il Cestino: un fumetto intero chiude la vista, una pagina lascia il posto alla successiva.
    fn cancellato(&mut self) -> Result<(), String> {
        let Some(album) = &mut self.album else { return Ok(()) };
        if album.e_archivio() || album.quante() == 1 {
            self.album = None;
            self.pagina = 0;
            self.zoom = 1.0;
            self.aggiorna();
            Ok(())
        } else {
            album.togli(self.pagina);
            self.vai(self.pagina)
        }
    }
}

fn zooma(zoom: f64) {
    con(|s| {
        if s.album.is_some() {
            s.zooma(zoom);
        }
    });
}

fn comando(c: Comando) {
    let esito = con(|s| {
        let ultima = s.album.as_ref().map_or(0, |a| a.quante() - 1);
        match c {
            Comando::Avanti if s.pagina < ultima => s.vai(s.pagina + 1),
            Comando::Indietro if s.pagina > 0 => s.vai(s.pagina - 1),
            Comando::Prima => s.vai(0),
            Comando::Ultima => s.vai(usize::MAX),
            Comando::SchermoIntero => {
                s.finestra.toggleFullScreen(None);
                Ok(())
            }
            Comando::Esci => {
                if s.finestra.styleMask().contains(NSWindowStyleMask::FullScreen) {
                    s.finestra.toggleFullScreen(None);
                }
                Ok(())
            }
            Comando::ZoomPiu => {
                s.zooma(s.zoom * 1.25);
                Ok(())
            }
            Comando::ZoomMeno => {
                s.zooma(s.zoom / 1.25);
                Ok(())
            }
            Comando::ZoomVia => {
                s.zooma(1.0);
                Ok(())
            }
            _ => Ok(()),
        }
    });
    if let Some(Err(e)) = esito {
        avviso("Non riesco a mostrarla", &e);
    }
    if matches!(c, Comando::Cancella) {
        cancella();
    }
}

/// Chiede, poi sposta nel Cestino (così si può recuperare).
fn cancella() {
    let Some(Some((file, testo))) = con(|s| s.da_cancellare()) else { return };
    let Some(mtm) = MainThreadMarker::new() else { return };
    let a = NSAlert::new(mtm);
    a.setMessageText(&ns("Spostare nel Cestino?"));
    a.setInformativeText(&ns(&format!("{testo}\nSi può recuperare dal Cestino.")));
    a.addButtonWithTitle(&ns("Sposta nel Cestino"));
    a.addButtonWithTitle(&ns("Annulla"));
    if a.runModal() != 1000 {
        return;
    }
    let url = NSURL::fileURLWithPath(&ns(&file.to_string_lossy()));
    if let Err(e) = NSFileManager::defaultManager().trashItemAtURL_resultingItemURL_error(&url, None) {
        avviso("Non riesco a spostarlo nel Cestino", &e.localizedDescription().to_string());
        return;
    }
    if let Some(Err(e)) = con(Stato::cancellato) {
        avviso("Non riesco a mostrarla", &e);
    }
}

fn apri(percorso: &Path) {
    let esito = con(|s| s.apri(percorso));
    if let Some(Err(e)) = esito {
        avviso("Non riesco ad aprirlo", &e);
    }
}

fn apri_scelto(mtm: MainThreadMarker) {
    let estensioni = ["cbz", "cbr", "zip", "jpg", "jpeg", "png", "webp", "gif", "bmp"];
    if let Some(p) = rb::scegli_file(mtm, "Apri un fumetto", &estensioni) {
        apri(&p);
    }
}

define_class!(
    /// Il delegato dell'applicazione e della finestra, e il destinatario dei comandi.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RetinoMac"]
    struct Delegato;

    unsafe impl NSObjectProtocol for Delegato {}

    unsafe impl NSApplicationDelegate for Delegato {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn avviata(&self, _: &NSNotification) {
            crea_finestra(self);
            NSApplication::sharedApplication(self.mtm()).activate();
            let primi = DA_APRIRE.with_borrow_mut(std::mem::take);
            let argomenti = std::env::args_os().skip(1).map(PathBuf::from).filter(|p| p.exists());
            if let Some(p) = primi.into_iter().chain(argomenti).last() {
                apri(&p);
            }
        }

        #[unsafe(method(application:openURLs:))]
        fn apri_url(&self, _: &NSApplication, url: &NSArray<NSURL>) {
            let Some(p) = url.iter().filter_map(|u| u.path()).last() else { return };
            let p = PathBuf::from(p.to_string());
            if STATO.with_borrow(Option::is_some) {
                apri(&p);
            } else {
                DA_APRIRE.with_borrow_mut(|d| d.push(p));
            }
        }

        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn chiudi_con_finestra(&self, _: &NSApplication) -> bool {
            true
        }
    }

    unsafe impl NSWindowDelegate for Delegato {
        #[unsafe(method(windowWillEnterFullScreen:))]
        fn entra(&self, _: &NSNotification) {
            con(|s| s.barra.setHidden(true));
        }

        #[unsafe(method(windowDidExitFullScreen:))]
        fn esce(&self, _: &NSNotification) {
            con(|s| s.barra.setHidden(false));
        }
    }

    impl Delegato {
        #[unsafe(method(apri:))]
        fn apri(&self, _: Option<&AnyObject>) {
            apri_scelto(self.mtm());
        }

        #[unsafe(method(prima:))]
        fn prima(&self, _: Option<&AnyObject>) {
            comando(Comando::Prima);
        }

        #[unsafe(method(indietro:))]
        fn indietro(&self, _: Option<&AnyObject>) {
            comando(Comando::Indietro);
        }

        #[unsafe(method(avanti:))]
        fn avanti(&self, _: Option<&AnyObject>) {
            comando(Comando::Avanti);
        }

        #[unsafe(method(ultima:))]
        fn ultima(&self, _: Option<&AnyObject>) {
            comando(Comando::Ultima);
        }

        #[unsafe(method(zoomIn:))]
        fn zoom_piu(&self, _: Option<&AnyObject>) {
            comando(Comando::ZoomPiu);
        }

        #[unsafe(method(zoomOut:))]
        fn zoom_meno(&self, _: Option<&AnyObject>) {
            comando(Comando::ZoomMeno);
        }

        #[unsafe(method(adatta:))]
        fn adatta(&self, _: Option<&AnyObject>) {
            comando(Comando::ZoomVia);
        }

        #[unsafe(method(schermoIntero:))]
        fn schermo_intero(&self, _: Option<&AnyObject>) {
            comando(Comando::SchermoIntero);
        }

        #[unsafe(method(cestino:))]
        fn cestino(&self, _: Option<&AnyObject>) {
            comando(Comando::Cancella);
        }

        #[unsafe(method(mostraNelFinder:))]
        fn nel_finder(&self, _: Option<&AnyObject>) {
            if let Some(Some(p)) = con(|s| s.album.as_ref().map(|a| a.percorso.clone())) {
                rb::mostra_nel_finder(&p);
            }
        }
    }
);

impl Delegato {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        unsafe { msg_send![super(this), init] }
    }
}

fn crea_finestra(d: &Delegato) {
    let mtm = d.mtm();
    let dest: Option<&AnyObject> = Some(d);
    let finestra = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(820.0, 1000.0)),
            NSWindowStyleMask::Titled
                | NSWindowStyleMask::Closable
                | NSWindowStyleMask::Miniaturizable
                | NSWindowStyleMask::Resizable,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    unsafe { finestra.setReleasedWhenClosed(false) };
    finestra.setTitle(&ns("Retino"));
    finestra.setContentMinSize(NSSize::new(420.0, 360.0));
    finestra.setAppearance(NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua }).as_deref());
    finestra.setDelegate(Some(ProtocolObject::from_ref(d)));
    finestra.center();
    finestra.setFrameAutosaveName(&ns("Retino"));

    let vista = Pagina::new(mtm);
    vista.setContentHuggingPriority_forOrientation(1.0, NSLayoutConstraintOrientation::Vertical);
    vista.setContentHuggingPriority_forOrientation(1.0, NSLayoutConstraintOrientation::Horizontal);

    // Senza fumetto: un invito, sopra la pagina vuota.
    let accoglienza = rb::pila(mtm, true, 12.0);
    accoglienza.setAlignment(NSLayoutAttribute::CenterX);
    accoglienza.addArrangedSubview(&rb::grassetto(mtm, "Trascina qui un fumetto", 22.0));
    accoglienza.addArrangedSubview(&rb::nota(mtm, "CBR o CBZ, una cartella di immagini o un'immagine."));
    let pulsante_apri = rb::pulsante(mtm, "Apri un fumetto…", None, dest, sel!(apri:));
    pulsante_apri.setKeyEquivalent(&ns("\r"));
    accoglienza.addArrangedSubview(&pulsante_apri);
    accoglienza.setTranslatesAutoresizingMaskIntoConstraints(false);
    vista.addSubview(&accoglienza);
    accoglienza.centerXAnchor().constraintEqualToAnchor(&vista.centerXAnchor()).setActive(true);
    accoglienza.centerYAnchor().constraintEqualToAnchor(&vista.centerYAnchor()).setActive(true);

    // La barra in fondo: apri e titolo, poi le pagine, poi zoom, schermo intero e Cestino.
    let pulsante = |icona: &str, descrizione: &str, azione| rb::pulsante_icona(mtm, icona, descrizione, dest, azione, 0);
    let titolo = rb::etichetta(mtm, "");
    titolo.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    titolo.setContentCompressionResistancePriority_forOrientation(1.0, NSLayoutConstraintOrientation::Horizontal);
    let posizione = rb::etichetta(mtm, "");
    posizione.setFont(Some(&NSFont::monospacedDigitSystemFontOfSize_weight(13.0, 0.0)));
    let pagine = [
        pulsante("backward.end.fill", "Prima pagina (Home)", sel!(prima:)),
        pulsante("chevron.left", "Pagina precedente (←)", sel!(indietro:)),
        pulsante("chevron.right", "Pagina successiva (→)", sel!(avanti:)),
        pulsante("forward.end.fill", "Ultima pagina (Fine)", sel!(ultima:)),
    ];
    let altri = [
        pulsante("minus.magnifyingglass", "Rimpicciolisci (⌘−)", sel!(zoomOut:)),
        pulsante("plus.magnifyingglass", "Ingrandisci (⌘+)", sel!(zoomIn:)),
        pulsante("trash", "Sposta nel Cestino (⌫)", sel!(cestino:)),
    ];
    let barra = rb::pila(mtm, false, 6.0);
    barra.setEdgeInsets(NSEdgeInsets { top: 6.0, left: 10.0, bottom: 6.0, right: 10.0 });
    barra.addArrangedSubview(&pulsante("folder", "Apri un fumetto (⌘O)", sel!(apri:)));
    barra.addArrangedSubview(&titolo);
    barra.addArrangedSubview(&rb::molla(mtm));
    barra.addArrangedSubview(&pagine[0]);
    barra.addArrangedSubview(&pagine[1]);
    barra.addArrangedSubview(&posizione);
    barra.addArrangedSubview(&pagine[2]);
    barra.addArrangedSubview(&pagine[3]);
    barra.addArrangedSubview(&rb::molla(mtm));
    for p in &altri {
        barra.addArrangedSubview(p);
    }
    barra.addArrangedSubview(&pulsante(
        "arrow.up.left.and.arrow.down.right",
        "Schermo intero (F)",
        sel!(schermoIntero:),
    ));

    let tutto = rb::pila(mtm, true, 0.0);
    tutto.setDistribution(NSStackViewDistribution::Fill);
    tutto.addArrangedSubview(&vista);
    tutto.addArrangedSubview(&barra);
    rb::stessa_larghezza(&vista, &tutto);
    rb::stessa_larghezza(&barra, &tutto);

    // Tutta la finestra accetta un fumetto trascinato.
    let bersaglio = Bersaglio::new(mtm, |file| {
        if let Some(p) = file.into_iter().next() {
            apri(&p);
        }
    });
    rb::aggancia(&tutto, &bersaglio, rb::margini(0.0));
    finestra.setContentView(Some(&bersaglio));
    finestra.makeKeyAndOrderFront(None);
    finestra.makeFirstResponder(Some(&vista));

    let pulsanti: Vec<_> = pagine.into_iter().chain(altri).collect();
    let stato = Stato {
        album: None,
        pagina: 0,
        zoom: 1.0,
        finestra,
        vista,
        accoglienza,
        barra,
        titolo,
        posizione,
        pulsanti,
    };
    stato.aggiorna();
    STATO.set(Some(stato));
}

pub fn avvia() {
    let mtm = rb::principale();
    let d = Delegato::new(mtm);
    rb::avvia(mtm, ProtocolObject::from_ref(&*d), |app| {
        Barra::nuova(mtm, "Retino", rb::lingua_del_mac("RETINO_LINGUA"), None)
            .archivio(vec![
                Voce::new("Apri…", sel!(apri:), "o"),
                Voce::new("Mostra nel Finder", sel!(mostraNelFinder:), "r"),
                Voce::separatore(),
                Voce::new("Sposta nel Cestino", sel!(cestino:), "\u{8}"),
            ])
            .vista(vec![
                Voce::new("Ingrandisci", sel!(zoomIn:), "+"),
                Voce::new("Rimpicciolisci", sel!(zoomOut:), "-"),
                Voce::new("Pagina intera", sel!(adatta:), "0"),
                Voce::separatore(),
                Voce::new("Schermo intero", sel!(schermoIntero:), "f").con(NSEventModifierFlags::Control),
            ])
            .menu(
                "Vai",
                vec![
                    Voce::new("Prima pagina", sel!(prima:), ""),
                    Voce::new("Pagina precedente", sel!(indietro:), ""),
                    Voce::new("Pagina successiva", sel!(avanti:), ""),
                    Voce::new("Ultima pagina", sel!(ultima:), ""),
                ],
            )
            .finestra()
            .installa(app);
    });
}
