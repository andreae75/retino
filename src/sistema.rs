//! Quello che windows-reactor non offre e chiediamo direttamente a Windows:
//! l'icona della finestra, frecce e rotella del mouse, i file trascinati, lo schermo intero.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Mutex, OnceLock, mpsc};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VIRTUAL_KEY, VK_ADD, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_F11,
    VK_HOME, VK_LEFT, VK_NEXT, VK_NUMPAD0, VK_OEM_MINUS, VK_OEM_PLUS, VK_PRIOR, VK_RETURN,
    VK_RIGHT, VK_SUBTRACT, VK_UP,
};
use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, EnumChildWindows, EnumThreadWindows, GWL_STYLE, GetClientRect,
    GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, HWND_TOP, ICON_BIG, ICON_SMALL, IMAGE_ICON,
    IsWindowVisible, LR_SHARED, LoadImageW, MSG, PM_REMOVE, SM_CXICON, SM_CXSMICON,
    SWP_FRAMECHANGED, SWP_NOOWNERZORDER, SendMessageW, SetWindowLongPtrW, SetWindowPos,
    SetWindowsHookExW, WH_GETMESSAGE, WM_DROPFILES, WM_KEYDOWN, WM_MOUSEWHEEL, WM_NULL, WM_SETICON,
    WM_SYSKEYDOWN, WS_OVERLAPPEDWINDOW, WS_POPUP,
};
use windows::core::{BOOL, PCWSTR};

#[derive(Clone, Debug, PartialEq)]
pub enum Comando {
    Avanti,
    Indietro,
    Prima,
    Ultima,
    SchermoIntero,
    /// Esc: esce dallo schermo intero.
    Esci,
    /// Ctrl+O.
    Apri,
    /// Un file o una cartella trascinati sulla finestra.
    Rilasciato(PathBuf),
    /// Canc: nel Cestino, dopo la conferma.
    Cancella,
    /// Ctrl+rotella, Ctrl+ e Ctrl−; Ctrl+0 torna alla pagina intera.
    ZoomPiu,
    ZoomMeno,
    ZoomVia,
}

/// Con la pagina ingrandita la rotella da sola la fa scorrere invece di sfogliare.
static INGRANDITO: AtomicBool = AtomicBool::new(false);

pub fn ingrandito(si: bool) {
    INGRANDITO.store(si, Ordering::Relaxed);
}

/// Lo spazio dentro la finestra, in pixel indipendenti dalla scala dello schermo.
pub fn area() -> Option<(f64, f64)> {
    let h = finestra()?;
    let mut r = RECT::default();
    unsafe {
        GetClientRect(h, &mut r).ok()?;
        let scala = GetDpiForWindow(h) as f64 / 96.0;
        let scala = if scala > 0.0 { scala } else { 1.0 };
        Some((
            (r.right - r.left) as f64 / scala,
            (r.bottom - r.top) as f64 / scala,
        ))
    }
}

/// WinUI non riceve il trascinamento quando gira come amministratore (e con il Controllo
/// account utente spento ci gira sempre): usiamo il vecchio rilascio di file di Windows,
/// che arriva come messaggio `WM_DROPFILES` e lo prende `gancio`. Sul thread della finestra.
pub fn accetta_file() {
    unsafe extern "system" fn figlia(h: HWND, _: LPARAM) -> BOOL {
        unsafe { DragAcceptFiles(h, true) };
        true.into()
    }
    unsafe extern "system" fn una(h: HWND, _: LPARAM) -> BOOL {
        unsafe {
            DragAcceptFiles(h, true);
            let _ = EnumChildWindows(Some(h), Some(figlia), LPARAM(0));
        }
        true.into()
    }
    unsafe {
        let _ = EnumThreadWindows(GetCurrentThreadId(), Some(una), LPARAM(0));
    }
}

/// Il primo file rilasciato; libera la memoria del rilascio.
unsafe fn rilasciato(rilascio: HDROP) -> Option<PathBuf> {
    unsafe {
        let mut nome = vec![0u16; DragQueryFileW(rilascio, 0, None) as usize + 1];
        let n = DragQueryFileW(rilascio, 0, Some(&mut nome)) as usize;
        DragFinish(rilascio);
        (n > 0).then(|| PathBuf::from(String::from_utf16_lossy(&nome[..n])))
    }
}

/// La finestra principale di questo thread (quella visibile).
fn finestra() -> Option<HWND> {
    unsafe extern "system" fn una(h: HWND, trovata: LPARAM) -> BOOL {
        unsafe {
            if IsWindowVisible(h).as_bool() {
                *(trovata.0 as *mut Option<HWND>) = Some(h);
                return false.into();
            }
        }
        true.into()
    }
    let mut trovata: Option<HWND> = None;
    unsafe {
        let _ = EnumThreadWindows(
            GetCurrentThreadId(),
            Some(una),
            LPARAM(&mut trovata as *mut _ as isize),
        );
    }
    trovata
}

/// L'icona dentro l'eseguibile (la mette `build.rs` con il numero 1), a ogni finestra del thread.
pub fn icona() {
    unsafe extern "system" fn a_una(h: HWND, _: LPARAM) -> BOOL {
        unsafe {
            let Ok(modulo) = GetModuleHandleW(None) else {
                return false.into();
            };
            for (tipo, misura) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
                let lato = GetSystemMetrics(misura);
                if let Ok(icona) = LoadImageW(
                    Some(modulo.into()),
                    PCWSTR(1 as *const u16),
                    IMAGE_ICON,
                    lato,
                    lato,
                    LR_SHARED,
                ) {
                    SendMessageW(
                        h,
                        WM_SETICON,
                        Some(WPARAM(tipo as usize)),
                        Some(LPARAM(icona.0 as isize)),
                    );
                }
            }
        }
        true.into()
    }
    unsafe {
        let _ = EnumThreadWindows(GetCurrentThreadId(), Some(a_una), LPARAM(0));
    }
}

static INVIA: OnceLock<Mutex<mpsc::Sender<Comando>>> = OnceLock::new();
/// La rotella dei touchpad manda tanti scatti piccoli: una pagina ogni scatto intero (120).
static ROTELLA: AtomicI32 = AtomicI32::new(0);

/// Manda un comando alla finestra come se venisse dalla tastiera (per i fumetti degli altri avvii).
pub fn invia(c: Comando) {
    if let Some(tx) = INVIA.get() {
        let _ = tx.lock().map(|tx| tx.send(c));
    }
}

/// Guarda i messaggi di tastiera e rotella del thread della finestra, senza toglierli a nessuno.
/// Va chiamata sul thread della finestra; i comandi arrivano dal canale.
pub fn ascolta() -> mpsc::Receiver<Comando> {
    let (tx, rx) = mpsc::channel();
    let _ = INVIA.set(Mutex::new(tx));
    unsafe {
        let _ = SetWindowsHookExW(WH_GETMESSAGE, Some(gancio), None, GetCurrentThreadId());
    }
    rx
}

fn comando(m: &MSG) -> Option<Comando> {
    match m.message {
        WM_KEYDOWN => {
            let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
            match VIRTUAL_KEY(m.wParam.0 as u16) {
                VK_RIGHT | VK_DOWN | VK_NEXT => Some(Comando::Avanti),
                VK_LEFT | VK_UP | VK_PRIOR => Some(Comando::Indietro),
                VK_HOME => Some(Comando::Prima),
                VK_END => Some(Comando::Ultima),
                VK_F11 => Some(Comando::SchermoIntero),
                VK_ESCAPE => Some(Comando::Esci),
                VK_DELETE => Some(Comando::Cancella),
                VK_OEM_PLUS | VK_ADD if ctrl => Some(Comando::ZoomPiu),
                VK_OEM_MINUS | VK_SUBTRACT if ctrl => Some(Comando::ZoomMeno),
                VIRTUAL_KEY(0x30) | VK_NUMPAD0 if ctrl => Some(Comando::ZoomVia),
                VIRTUAL_KEY(0x4F) if ctrl => Some(Comando::Apri),
                VIRTUAL_KEY(0x46) if !ctrl => Some(Comando::SchermoIntero),
                _ => None,
            }
        }
        WM_MOUSEWHEEL => {
            // Con Ctrl si ingrandisce; da ingrandita la rotella la fa scorrere (ci pensa WinUI).
            let ctrl = m.wParam.0 & 0x0008 != 0;
            if !ctrl && INGRANDITO.load(Ordering::Relaxed) {
                return None;
            }
            let scatto = (m.wParam.0 >> 16) as u16 as i16 as i32;
            let somma = ROTELLA.fetch_add(scatto, Ordering::Relaxed) + scatto;
            if somma.abs() < 120 {
                return None;
            }
            ROTELLA.store(0, Ordering::Relaxed);
            Some(match (ctrl, somma < 0) {
                (true, true) => Comando::ZoomMeno,
                (true, false) => Comando::ZoomPiu,
                (false, true) => Comando::Avanti,
                (false, false) => Comando::Indietro,
            })
        }
        _ => None,
    }
}

unsafe extern "system" fn gancio(codice: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if codice >= 0 && wparam.0 == PM_REMOVE.0 as usize {
            let messaggio = &mut *(lparam.0 as *mut MSG);
            if messaggio.message == WM_DROPFILES {
                // Lo gestiamo noi e lo togliamo alla finestra, che liberebbe il rilascio una seconda volta.
                let file = rilasciato(HDROP(messaggio.wParam.0 as *mut _));
                messaggio.message = WM_NULL;
                if let (Some(f), Some(tx)) = (file, INVIA.get()) {
                    let _ = tx.lock().map(|tx| tx.send(Comando::Rilasciato(f)));
                }
            } else if messaggio.message == WM_SYSKEYDOWN
                && VIRTUAL_KEY(messaggio.wParam.0 as u16) == VK_RETURN
            {
                // Alt+Invio: schermo intero, senza il «ding» di Windows per un tasto di sistema ignorato.
                messaggio.message = WM_NULL;
                if let Some(tx) = INVIA.get() {
                    let _ = tx.lock().map(|tx| tx.send(Comando::SchermoIntero));
                }
            } else if let Some(c) = comando(messaggio) {
                if messaggio.message == WM_MOUSEWHEEL && messaggio.wParam.0 & 0x0008 != 0 {
                    messaggio.message = WM_NULL;
                }
                if let Some(tx) = INVIA.get() {
                    let _ = tx.lock().map(|tx| tx.send(c));
                }
            }
        }
        CallNextHookEx(None, codice, wparam, lparam)
    }
}

/// Stile e posizione di prima, per tornare indietro.
static PRIMA: Mutex<Option<(isize, RECT)>> = Mutex::new(None);

/// Schermo intero sì o no; restituisce come è rimasta. Sul thread della finestra.
pub fn schermo_intero(si: bool) -> bool {
    let Some(h) = finestra() else { return false };
    let mut prima = PRIMA.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        match (si, prima.take()) {
            (true, None) => {
                let stile = GetWindowLongPtrW(h, GWL_STYLE);
                let mut r = RECT::default();
                let _ = GetWindowRect(h, &mut r);
                let schermo = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
                let mut info = MONITORINFO {
                    cbSize: size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if !GetMonitorInfoW(schermo, &mut info).as_bool() {
                    return false;
                }
                *prima = Some((stile, r));
                SetWindowLongPtrW(
                    h,
                    GWL_STYLE,
                    (stile & !(WS_OVERLAPPEDWINDOW.0 as isize)) | WS_POPUP.0 as isize,
                );
                let m = info.rcMonitor;
                let _ = SetWindowPos(
                    h,
                    Some(HWND_TOP),
                    m.left,
                    m.top,
                    m.right - m.left,
                    m.bottom - m.top,
                    SWP_FRAMECHANGED | SWP_NOOWNERZORDER,
                );
                true
            }
            (false, Some((stile, r))) => {
                SetWindowLongPtrW(h, GWL_STYLE, stile);
                let _ = SetWindowPos(
                    h,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_FRAMECHANGED | SWP_NOOWNERZORDER,
                );
                false
            }
            (_, stato) => {
                let era = stato.is_some();
                *prima = stato;
                era
            }
        }
    }
}
