// SPDX-License-Identifier: GPL-2.0-or-later
// shell.rs: Win32. One window, made at start and hidden, because worker threads need
// somewhere to ring. The GPU side only exists while the window is on screen.
//
// Windows still does the snapping, the resizing and the shadow. We only take the
// title bar's paint away, and answer "what's under the mouse" ourselves.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use accesskit::{Action, ActionHandler, ActionRequest, ActivationHandler, Live, Node, NodeId, Rect as ARect, Role as ARole, Toggled, Tree, TreeUpdate};
use accesskit_windows::Adapter;
use anyhow::Result;
use parking_lot::Mutex;
use tracing::{info, warn};
use tray_icon::menu::MenuEvent;
use tray_icon::{MouseButton, MouseButtonState, TrayIconEvent};
use windows::core::{implement, w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::{EnumDisplaySettingsW, GetMonitorInfoW, MonitorFromWindow, ScreenToClient, ValidateRect, DEVMODEW, ENUM_CURRENT_SETTINGS, MONITORINFO, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::*;

use super::app::{uid, Act, App, Cursor, Deed, News, Role, TOP};
use super::draw::{Pen, Rect};
use super::hud::Hud;
use super::spring::CALM;
use crate::config::{self, APP};
use crate::state::{Mode, State};
use crate::tray::{self, Tray};
use crate::{ipc, sandbox};

// ── the box and the bell ─────────────────────────────────────────────────────

static INBOX: Mutex<Vec<News>> = Mutex::new(Vec::new());
static BELL: AtomicIsize = AtomicIsize::new(0);
const WM_POKE: u32 = WM_APP + 1;
const WM_SHOW: u32 = WM_APP + 2;

pub fn post(n: News) {
    let h = BELL.load(Ordering::Acquire);
    if h == 0 { return; } // headless, or not up yet
    let first = { let mut b = INBOX.lock(); b.push(n); b.len() == 1 };
    // SAFETY: posting from any thread is what PostMessage is for. A dead window is an error we ignore.
    if first { unsafe { let _ = PostMessageW(HWND(h as _), WM_POKE, WPARAM(0), LPARAM(0)); } }
}

thread_local! {
    static BRAIN: RefCell<Option<App>> = const { RefCell::new(None) };
    static STATE: RefCell<Option<Arc<State>>> = const { RefCell::new(None) };
    static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
    static ACCESS: RefCell<Option<Adapter>> = const { RefCell::new(None) };
    static HALF: Cell<u16> = const { Cell::new(0) }; // first half of a surrogate pair
    static CAPTION: Cell<bool> = const { Cell::new(false) }; // the mouse is over a title button Windows thinks is its own
    static HUD: RefCell<Option<Hud>> = const { RefCell::new(None) };
    static DUE: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Ask the brain. None: no window up, or Windows called us from inside our own call.
fn with<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> { BRAIN.with(|b| b.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f))) }
pub fn tray_again() { TRAY.with(|t| if let (Ok(t), Some(s)) = (t.try_borrow(), STATE.with(|s| s.borrow().clone())) { if let Some(t) = t.as_ref() { t.refresh(&s); } }) }

// ── the loop ─────────────────────────────────────────────────────────────────

pub fn run(state: Arc<State>, open_at_start: bool) -> Result<()> {
    // SAFETY: called once, on the main thread, before any window exists.
    unsafe { let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); let _ = OleInitialize(None); }
    let hwnd = birth()?;
    STATE.with(|s| *s.borrow_mut() = Some(state.clone()));
    BELL.store(hwnd.0 as isize, Ordering::Release);
    TrayIconEvent::set_event_handler(Some(|e| if !matches!(e, TrayIconEvent::Move { .. } | TrayIconEvent::Enter { .. } | TrayIconEvent::Leave { .. }) { post(News::Tray(e)) }));
    MenuEvent::set_event_handler(Some(|e| post(News::Menu(e))));
    if !sandbox::on() { let t = Tray::new(&state)?; TRAY.with(|x| *x.borrow_mut() = Some(t)); }
    // SAFETY: registers our own window and our own object; revoked below.
    unsafe { let t: IDropTarget = Drops { ok: Cell::new(false) }.into(); if let Err(e) = RegisterDragDrop(hwnd, &t) { warn!("ui: files can't be dropped: {e}"); } }
    info!("ui up, click the icon by the clock for the window");
    if open_at_start { show(hwnd); }
    let files = sandbox::files();
    if !files.is_empty() { with(|a| a.dropped(files)); }

    let mut shown = (Mode::Idle, false);
    let mut msg = MSG::default();
    while state.alive() {
        // SAFETY: a message loop on the thread that owns the window.
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT { state.shutdown(); }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        mail(hwnd, &state);
        let now = (state.mode(), state.bus_connected.load(Ordering::Acquire));
        if now != shown { let bus = now.1 != shown.1; shown = now; tray_again(); if bus { with(|a| { a.stale = true; a.dirty = true; }); } }
        frame(hwnd);
        let soon = overlay(hwnd, &state, now.0);
        deeds(hwnd);
        // Asleep unless something moves. Up four times a second anyway: somebody has to notice shutdown.
        let wait = DUE.get().map_or(250, |d| d.saturating_duration_since(Instant::now()).as_millis().min(250) as u32).min(soon);
        // SAFETY: waits on our own queue.
        if wait > 0 { unsafe { MsgWaitForMultipleObjectsEx(None, wait, QS_ALLINPUT, MWMO_INPUTAVAILABLE); } }
    }
    BELL.store(0, Ordering::Release);
    HUD.with(|h| h.borrow_mut().take());
    BRAIN.with(|b| b.borrow_mut().take());
    TRAY.with(|t| t.borrow_mut().take());
    // SAFETY: own window, own thread.
    unsafe { let _ = RevokeDragDrop(hwnd); let _ = DestroyWindow(hwnd); }
    Ok(())
}

/// Refresh rate of the screen the window is on.
pub fn hz(hwnd: HWND) -> u32 {
    let mut m = MONITORINFOEXW::default();
    m.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    let mut d = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
    // SAFETY: both structs say how big they are.
    let ok = unsafe { GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), (&raw mut m).cast()).as_bool() && EnumDisplaySettingsW(PCWSTR(m.szDevice.as_ptr()), ENUM_CURRENT_SETTINGS, &mut d).as_bool() };
    if ok && d.dmDisplayFrequency > 1 { d.dmDisplayFrequency } else { 60 }
}

/// Somebody started us twice. They want the window: ask the one that's running to show it.
pub fn nudge() {
    // SAFETY: finds a window by class name and posts to it.
    unsafe {
        let Ok(h) = FindWindowW(w!("DivineVoice.Window"), None) else { return };
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid);
        let _ = PostMessageW(h, WM_SHOW, WPARAM(0), LPARAM(0));
    }
}

fn mail(hwnd: HWND, state: &Arc<State>) {
    let news = std::mem::take(&mut *INBOX.lock());
    for n in news {
        HUD.with(|h| if let Some(h) = h.borrow_mut().as_mut() { h.hear(&n); });
        match n {
            News::Tray(TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } | TrayIconEvent::DoubleClick { button: MouseButton::Left, .. }) => show(hwnd),
            News::Tray(_) => {}
            News::Menu(m) => match TRAY.with(|t| t.borrow().as_ref().and_then(|t| t.action(&m.id))) {
                Some(tray::Action::Settings) => show(hwnd),
                Some(tray::Action::Logs) => ipc::open_path(&config::home()),
                Some(tray::Action::Quit) => { info!("quit from tray"); state.shutdown(); }
                None => {}
            },
            n => { with(|a| a.hear(n)); }
        }
    }
}

/// Paint, if it's time and there's anybody to see it.
fn frame(hwnd: HWND) {
    // SAFETY: plain queries on our own window.
    let seen = unsafe { IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() };
    if !seen { DUE.set(None); return; }
    let due = DUE.get().is_none_or(|d| d <= Instant::now());
    let Some(r) = with(|a| (a.dirty || a.stale || due).then(|| a.turn())).flatten() else { return };
    match r {
        Ok(next) => { DUE.set(next.map(|ms| Instant::now() + Duration::from_millis(ms.into()))); tell(next != Some(0)); }
        Err(e) => {
            // The GPU was reset, or swapped for another one. The page you were on survives.
            warn!("ui: lost the GPU, starting over: {e}");
            let page = with(|a| a.page);
            BRAIN.with(|b| b.borrow_mut().take());
            if !wake(hwnd) { std::thread::sleep(Duration::from_millis(300)); }
            if let Some(p) = page { with(|a| a.go(p, None)); }
        }
    }
}

/// The bar over the taskbar. Milliseconds until it wants to be painted again.
fn overlay(hwnd: HWND, state: &Arc<State>, mode: Mode) -> u32 {
    thread_local! { static SULK: Cell<Option<Instant>> = const { Cell::new(None) }; }
    HUD.with(|h| {
        let mut h = h.borrow_mut();
        if !state.cfg.read().overlay { *h = None; return 250; }
        if h.is_none() {
            if SULK.get().is_some_and(|t| t > Instant::now()) { return 250; }
            match Hud::new(state.clone(), hwnd) { Ok(x) => *h = Some(x), Err(e) => { warn!("overlay: {e}"); SULK.set(Some(Instant::now() + Duration::from_secs(20))); return 250; } }
        }
        let Some(x) = h.as_mut() else { return 250 };
        x.mode(mode);
        match x.turn() {
            Ok(next) => next.unwrap_or(250),
            Err(e) => { warn!("overlay: lost the GPU, starting over: {e}"); *h = None; 50 }
        }
    })
}

fn deeds(hwnd: HWND) {
    for d in with(|a| std::mem::take(&mut a.deeds)).into_iter().flatten() {
        // SAFETY: own window. Posted, not sent: Windows answers when nobody holds the brain.
        unsafe {
            match d {
                Deed::Hide => { let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0)); }
                Deed::Min => { with(App::forget_page); let _ = ShowWindow(hwnd, if sandbox::on() { SW_MINIMIZE } else { SW_HIDE }); }
                Deed::Max => { let _ = PostMessageW(hwnd, WM_SYSCOMMAND, WPARAM(if IsZoomed(hwnd).as_bool() { SC_RESTORE } else { SC_MAXIMIZE } as usize), LPARAM(0)); }
            }
        }
    }
}

// ── the window ───────────────────────────────────────────────────────────────

fn birth() -> windows::core::Result<HWND> {
    // SAFETY: standard window creation; every struct is a local living across its call.
    unsafe {
        let inst: HINSTANCE = GetModuleHandleW(None)?.into();
        let icon = |px: i32| LoadImageW(inst, PCWSTR(1 as _), IMAGE_ICON, px, px, LR_DEFAULTCOLOR).map(|h| HICON(h.0)).unwrap_or_default();
        let c = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32, style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: inst, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: icon(GetSystemMetrics(SM_CXICON)), hIconSm: icon(GetSystemMetrics(SM_CXSMICON)), lpszClassName: w!("DivineVoice.Window"), ..Default::default()
        };
        RegisterClassExW(&c);
        let hwnd = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP, c.lpszClassName, w!("DivineVoice"), WS_OVERLAPPEDWINDOW, CW_USEDEFAULT, CW_USEDEFAULT, 1200, 780, None, None, inst, None)?;
        let set = |a: DWMWINDOWATTRIBUTE, v: i32| { let _ = DwmSetWindowAttribute(hwnd, a, std::ptr::from_ref(&v).cast(), 4); };
        set(DWMWA_USE_IMMERSIVE_DARK_MODE, 1);
        set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0);
        // In the middle of whichever screen Windows picked, no bigger than it.
        let k = GetDpiForWindow(hwnd).max(96) as i32;
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut m);
        let a = m.rcWork;
        let (aw, ah) = (a.right - a.left, a.bottom - a.top);
        let f = edge(hwnd);
        let (cw, ch) = ((1200 * k / 96 + 2 * f).min(aw), (780 * k / 96 + f).min(ah));
        let _ = SetWindowPos(hwnd, None, a.left + (aw - cw) / 2, a.top + (ah - ch) / 2, cw, ch, SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        ACCESS.with(|x| *x.borrow_mut() = Some(Adapter::new(hwnd, false, Hands)));
        Ok(hwnd)
    }
}

/// Bring up the GPU side. false: no luck.
fn wake(hwnd: HWND) -> bool {
    if with(|_| ()).is_some() { return true; }
    let Some(state) = STATE.with(|s| s.borrow().clone()) else { return false };
    let mut r = RECT::default();
    // SAFETY: plain queries.
    let dpi = unsafe {
        let _ = GetClientRect(hwnd, &mut r);
        let mut on = BOOL(1);
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(std::ptr::from_mut(&mut on).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        CALM.store(!on.as_bool(), Ordering::Relaxed);
        GetDpiForWindow(hwnd).max(96)
    };
    let (pw, ph, k) = ((r.right.max(8)) as u32, (r.bottom.max(8)) as u32, dpi as f32 / 96.0);
    match Pen::new(hwnd, pw, ph, dpi) {
        Ok(pen) => { let a = App::new(state, pen, pw as f32 / k, ph as f32 / k); BRAIN.with(|b| *b.borrow_mut() = Some(a)); DUE.set(None); true }
        Err(e) => { warn!("ui: no Direct2D: {e}"); false }
    }
}

fn show(hwnd: HWND) {
    if !wake(hwnd) { return; }
    with(|a| { a.stale = true; a.dirty = true; });
    // SAFETY: own window.
    unsafe {
        // Painted before it's seen: it never opens empty.
        if !IsWindowVisible(hwnd).as_bool() { with(|a| a.turn()); }
        // A test run doesn't get to take the keyboard from whoever is working.
        let _ = ShowWindow(hwnd, if IsIconic(hwnd).as_bool() { SW_RESTORE } else if sandbox::on() { SW_SHOWNOACTIVATE } else { SW_SHOW });
        if !sandbox::on() { let _ = SetForegroundWindow(hwnd); }
        let front = GetForegroundWindow() == hwnd;
        with(|a| (a.awake, a.hz) = (front, hz(hwnd)));
    }
}

/// The invisible frame Windows resizes by, in pixels.
fn edge(hwnd: HWND) -> i32 {
    // SAFETY: metric queries.
    unsafe { let d = GetDpiForWindow(hwnd); GetSystemMetricsForDpi(SM_CXSIZEFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d) }
}
fn held(k: VIRTUAL_KEY) -> bool { // SAFETY: a key state read.
    unsafe { GetKeyState(k.0 as i32) < 0 } }
fn xy(l: LPARAM) -> (i32, i32) { (i32::from(l.0 as u16 as i16), i32::from((l.0 >> 16) as u16 as i16)) }
/// A mouse message's place, in our units.
fn spot(hwnd: HWND, l: LPARAM, screen: bool) -> (f32, f32) {
    let (x, y) = xy(l);
    let mut p = POINT { x, y };
    // SAFETY: plain conversions.
    unsafe { if screen { let _ = ScreenToClient(hwnd, &mut p); } let k = GetDpiForWindow(hwnd).max(96) as f32 / 96.0; (p.x as f32 / k, p.y as f32 / k) }
}
fn leave_me_a_note(hwnd: HWND, nc: bool) {
    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: if nc { TME_LEAVE | TME_NONCLIENT } else { TME_LEAVE }, hwndTrack: hwnd, dwHoverTime: 0 };
    // SAFETY: a local struct.
    unsafe { let _ = TrackMouseEvent(&mut t); }
}

extern "system" fn proc(hwnd: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: the usual contract of a window procedure; pointers in lp are Windows' own and valid during the call.
    unsafe {
        let def = || DefWindowProcW(hwnd, m, wp, lp);
        let done = LRESULT(0);
        match m {
            WM_POKE => done,
            WM_SHOW => { show(hwnd); done }
            WM_NCCALCSIZE if wp.0 != 0 => {
                // Keep the frame at the sides and the bottom, take the top. Full screen, the top hangs off the edge: put it back.
                let r = &mut *(lp.0 as *mut NCCALCSIZE_PARAMS);
                let top = r.rgrc[0].top;
                let a = def();
                if a.0 != 0 { return a; }
                r.rgrc[0].top = top + if IsZoomed(hwnd).as_bool() { edge(hwnd) } else { 0 };
                done
            }
            WM_NCHITTEST => {
                let a = def();
                if a.0 as u32 != HTCLIENT { return a; }
                let (x, y) = spot(hwnd, lp, true);
                let (w, k) = (with(|a| a.w).unwrap_or(1200.0), GetDpiForWindow(hwnd).max(96) as f32 / 96.0);
                let zoomed = IsZoomed(hwnd).as_bool();
                if y < TOP && x >= w - 92.0 && x < w - 46.0 && (zoomed || y > 5.0) { return LRESULT(HTMAXBUTTON as isize); } // Windows 11 shows the snap menu over it
                if !zoomed && y * k < edge(hwnd) as f32 * 0.6 { return LRESULT(if x < 8.0 { HTTOPLEFT } else if x > w - 8.0 { HTTOPRIGHT } else { HTTOP } as isize); }
                if y < TOP && with(|a| a.under(x, y).is_none()).unwrap_or(true) { return LRESULT(HTCAPTION as isize); }
                a
            }
            // Over the maximize button the mouse is Windows', not ours. Translate.
            WM_NCMOUSEMOVE if wp.0 as u32 == HTMAXBUTTON => { CAPTION.set(true); leave_me_a_note(hwnd, true); let (x, y) = spot(hwnd, lp, true); with(|a| a.move_to(x, y)); done }
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if wp.0 as u32 == HTMAXBUTTON => { let (x, y) = spot(hwnd, lp, true); with(|a| { a.move_to(x, y); a.press(false); }); done }
            WM_NCLBUTTONUP if wp.0 as u32 == HTMAXBUTTON => { with(|a| a.lift(false)); done }
            WM_NCMOUSELEAVE => { if CAPTION.replace(false) { with(|a| { a.lost(); a.move_to(-1.0, -1.0); }); } def() }
            WM_NCMOUSEMOVE => { with(|a| a.move_to(-1.0, -1.0)); def() }

            WM_MOUSEMOVE => { leave_me_a_note(hwnd, false); let (x, y) = spot(hwnd, lp, false); with(|a| a.move_to(x, y)); done }
            WM_MOUSELEAVE => { with(|a| if a.down.is_none() { a.move_to(-1.0, -1.0); }); done }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => { SetCapture(hwnd); let (x, y) = spot(hwnd, lp, false); with(|a| { a.move_to(x, y); a.press(held(VK_SHIFT)); }); done }
            WM_LBUTTONUP => { let (x, y) = spot(hwnd, lp, false); with(|a| { a.move_to(x, y); a.lift(held(VK_SHIFT)); }); let _ = ReleaseCapture(); done }
            WM_CAPTURECHANGED => { with(|a| if a.down.is_some() { a.lost(); }); done }
            WM_MOUSEWHEEL => { let (x, y) = spot(hwnd, lp, true); let d = f32::from((wp.0 >> 16) as u16 as i16) / 120.0; with(|a| { a.move_to(x, y); a.wheel(d); }); done }
            WM_XBUTTONUP => { with(|a| if a.detail.is_some() { a.act(Act::Back, false); }); LRESULT(1) }
            WM_SETCURSOR if (lp.0 & 0xFFFF) as u32 == HTCLIENT => {
                let c = match with(|a| a.cursor()) { Some(Cursor::Hand) => IDC_HAND, Some(Cursor::Text) => IDC_IBEAM, _ => IDC_ARROW };
                SetCursor(LoadCursorW(None, c).unwrap_or_default());
                LRESULT(1)
            }

            WM_KEYDOWN => { if with(|a| a.key(wp.0 as u16, held(VK_SHIFT), held(VK_CONTROL))).unwrap_or(false) { done } else { def() } }
            WM_CHAR => {
                let u = wp.0 as u16;
                let s = if (0xD800..0xDC00).contains(&u) { HALF.set(u); return done; } else if (0xDC00..0xE000).contains(&u) { String::from_utf16_lossy(&[HALF.take(), u]) } else { String::from_utf16_lossy(&[u]) };
                with(|a| a.typed(&s));
                done
            }
            // Alt on its own opens a menu we don't have, and Windows waits for a key that never comes.
            WM_SYSCOMMAND if wp.0 & 0xFFF0 == SC_KEYMENU as usize && lp.0 == 0 => done,

            WM_SIZE => {
                if wp.0 as u32 != SIZE_MINIMIZED {
                    let (w, h) = xy(lp);
                    let d = GetDpiForWindow(hwnd).max(96);
                    if w > 0 && h > 0 { with(|a| if a.resize(w as u32, h as u32, d).is_ok() && IsWindowVisible(hwnd).as_bool() { let _ = a.turn(); }); }
                }
                done
            }
            WM_GETMINMAXINFO => {
                let i = &mut *(lp.0 as *mut MINMAXINFO);
                let k = GetDpiForWindow(hwnd).max(96) as i32;
                i.ptMinTrackSize = POINT { x: 960 * k / 96, y: 640 * k / 96 };
                done
            }
            WM_DPICHANGED => { let r = &*(lp.0 as *const RECT); let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE); done }
            // While you drag it, Windows runs its own loop and ours stands still. This keeps us moving.
            WM_ENTERSIZEMOVE => { SetTimer(hwnd, 1, 10, None); done }
            WM_EXITSIZEMOVE => { let _ = KillTimer(hwnd, 1); with(|a| a.hz = hz(hwnd)); done }
            WM_DISPLAYCHANGE => { with(|a| a.hz = hz(hwnd)); DefWindowProcW(hwnd, m, wp, lp) }
            WM_TIMER => { frame(hwnd); done }
            WM_PAINT => { let _ = ValidateRect(hwnd, None); with(|a| a.dirty = true); done }
            WM_ERASEBKGND => LRESULT(1),
            WM_ACTIVATE => {
                let on = wp.0 & 0xFFFF != 0;
                with(|a| { a.awake = on; a.dirty = true; if !on { a.pop = None; a.commit(); } });
                if let Some(e) = ACCESS.with(|x| x.try_borrow_mut().ok().and_then(|mut x| x.as_mut().and_then(|x| x.update_window_focus_state(on)))) { e.raise(); }
                def()
            }
            WM_SETTINGCHANGE => {
                let mut on = BOOL(1);
                let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(std::ptr::from_mut(&mut on).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
                CALM.store(!on.as_bool(), Ordering::Relaxed);
                with(|a| a.dirty = true);
                def()
            }
            WM_GETOBJECT => {
                let r = ACCESS.with(|x| x.try_borrow_mut().ok().and_then(|mut x| x.as_mut().and_then(|x| x.handle_wm_getobject(wp, lp, &mut Eyes))));
                r.map_or_else(def, Into::into)
            }
            WM_CLOSE => {
                // Out of sight, still listening. The GPU side goes; the next open makes a new one.
                with(App::forget_page);
                let _ = ShowWindow(hwnd, SW_HIDE);
                BRAIN.with(|b| if let Ok(mut b) = b.try_borrow_mut() { b.take(); });
                if sandbox::on() && wp.0 == 0 { PostQuitMessage(0); }
                done
            }
            WM_ENDSESSION if wp.0 != 0 => { STATE.with(|s| if let Some(s) = s.borrow().as_ref() { s.shutdown(); }); done }
            _ => def(),
        }
    }
}

// ── files over the window ────────────────────────────────────────────────────

#[implement(IDropTarget)]
struct Drops { ok: Cell<bool> }

fn dragged(o: Option<&IDataObject>) -> Vec<std::path::PathBuf> {
    let f = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
    let Some(o) = o else { return vec![] };
    // SAFETY: the medium is ours until released; the HDROP lives inside it.
    unsafe {
        let Ok(mut m) = o.GetData(&f) else { return vec![] };
        let h = HDROP(m.u.hGlobal.0);
        let v = (0..DragQueryFileW(h, u32::MAX, None)).map(|i| { let mut b = vec![0_u16; DragQueryFileW(h, i, None) as usize + 1]; let n = DragQueryFileW(h, i, Some(&mut b)) as usize; String::from_utf16_lossy(&b[..n]).into() }).collect();
        ReleaseStgMedium(&mut m);
        v
    }
}
#[allow(non_snake_case)]
impl IDropTarget_Impl for Drops_Impl {
    fn DragEnter(&self, o: Option<&IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, fx: *mut DROPEFFECT) -> windows::core::Result<()> {
        let v = dragged(o);
        // A folder counts as one: what's in it is looked at after the drop.
        let n = v.iter().filter(|p| p.is_dir() || crate::transcribe::is_audio(p)).count();
        self.ok.set(n > 0);
        if !v.is_empty() { with(|a| { a.drag = Some(n); a.dirty = true; }); }
        // SAFETY: Windows' own out-pointer.
        unsafe { *fx = if n > 0 { DROPEFFECT_COPY } else { DROPEFFECT_NONE }; }
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, fx: *mut DROPEFFECT) -> windows::core::Result<()> { // SAFETY: as above.
        unsafe { *fx = if self.ok.get() { DROPEFFECT_COPY } else { DROPEFFECT_NONE }; } Ok(()) }
    fn DragLeave(&self) -> windows::core::Result<()> { with(|a| { a.drag = None; a.dirty = true; }); Ok(()) }
    fn Drop(&self, o: Option<&IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, _: *mut DROPEFFECT) -> windows::core::Result<()> { let v = dragged(o); with(|a| a.dropped(v)); Ok(()) }
}

// ── screen readers ───────────────────────────────────────────────────────────

const ROOT: NodeId = NodeId(0);
const NEWS: NodeId = NodeId(6);

struct Eyes;
impl ActivationHandler for Eyes { fn request_initial_tree(&mut self) -> Option<TreeUpdate> { with(|a| { a.pen.listen = true; a.dirty = true; tree(a) }) } }
struct Hands;
impl ActionHandler for Hands { fn do_action(&mut self, r: ActionRequest) {
    if let Action::Increment | Action::Decrement = r.action { post(News::Step(r.target.0, if r.action == Action::Increment { 1 } else { -1 })); }
    if matches!(r.action, Action::Click | Action::Focus) { post(News::Hand(r.target.0, r.action == Action::Click)); } } }

/// Everything you could press, everything you could read, in reading order.
fn tree(a: &App) -> TreeUpdate {
    let k = f64::from(a.pen.dpi());
    let bounds = |r: Rect| ARect { x0: f64::from(r.x) * k, y0: f64::from(r.y) * k, x1: f64::from(r.right()) * k, y1: f64::from(r.bottom()) * k };
    let mut v: Vec<(Rect, NodeId, Node)> = vec![];
    // The order you'd read it in: the title bar, the rail, the page, the bar. With a menu up, there's only the menu.
    let menu = a.zones.iter().rposition(|z| matches!(z.act, Act::Shut)).filter(|_| a.pop.is_some()).unwrap_or(0);
    let m = a.main();
    let part = |r: &Rect| if r.cy() < TOP { 0 } else if r.cy() > m.bottom() { 3 } else if r.cx() < m.x { 1 } else { 2 };
    let mut seen = std::collections::HashSet::new();
    for z in a.zones[menu..].iter().rev().filter(|z| z.role != Role::Quiet && !z.label.is_empty() && z.r.w > 1.0 && z.r.h > 1.0) {
        if z.id < 16 || !seen.insert(z.id) { continue; }
        let mut n = Node::new(match z.role { Role::Button => ARole::Button, Role::Tab => ARole::Tab, Role::Slider => ARole::Slider, Role::Radio => ARole::RadioButton, Role::Switch => ARole::Switch, Role::Field => ARole::TextInput, Role::Link => ARole::Link, Role::Quiet => ARole::GenericContainer });
        n.set_label(z.label.clone());
        if let Some(on) = z.on.filter(|_| z.role == Role::Tab) { n.set_selected(on); } else if let Some(on) = z.on { n.set_toggled(if on { Toggled::True } else { Toggled::False }); }
        if z.role == Role::Field { if let Some(e) = &a.edit { if uid("edit", e.slot) == z.id { n.set_value(e.text.iter().collect::<String>()); } } }
        if let Act::Slide(key) = z.act {
            let (min, max, step, unit, v) = super::bits::number(key, &a.snap.cfg);
            n.set_min_numeric_value(min as f64);
            n.set_max_numeric_value(max as f64);
            n.set_numeric_value_step(step as f64);
            n.set_numeric_value(v as f64);
            n.set_value(format!("{v}{unit}"));
            if !z.off { n.add_action(Action::Increment); n.add_action(Action::Decrement); }
        }
        if let Act::Dye(hue) = z.act {
            let v = if hue { a.hsv[0] * 360.0 } else { a.hsv[1] * 100.0 };
            n.set_min_numeric_value(0.0);
            n.set_max_numeric_value(if hue { 360.0 } else { 100.0 });
            n.set_numeric_value(f64::from(v.round()));
            n.set_value(super::tint::code(super::tint::unhsv(a.hsv)));
            if !z.off { n.add_action(Action::Increment); n.add_action(Action::Decrement); }
        }
        if !z.tip.is_empty() && z.tip != z.label { n.set_description(z.tip.clone()); }
        if z.off { n.set_disabled(); } else { n.add_action(Action::Click); n.add_action(Action::Focus); }
        n.set_bounds(bounds(z.r));
        v.push((z.r, NodeId(z.id), n));
    }
    for (i, (s, r)) in a.pen.said.iter().enumerate() {
        // A button's own words are its name already.
        if a.zones.iter().any(|z| z.role != Role::Quiet && z.r.has(r.cx(), r.cy()) && z.label.contains(s.as_str())) { continue; }
        let id = NodeId(uid(s, i) | 16);
        if !seen.insert(id.0) { continue; }
        let mut n = Node::new(ARole::Label);
        n.set_value(s.clone());
        n.set_bounds(bounds(*r));
        v.push((*r, id, n));
    }
    v.sort_by_key(|(r, ..)| (part(r), (r.cy() / 14.0) as i32, r.x as i32));
    // What just happened, said out loud.
    let mut news = Node::new(ARole::Label);
    news.set_live(Live::Polite);
    news.set_value(match (&a.toast, a.mode) { (Some(t), _) => t.text.clone(), (_, Mode::Idle) => String::new(), (_, Mode::Injecting) => a.talk.said.clone(), _ => a.talk.title.to_owned() });
    let mut root = Node::new(ARole::Window);
    root.set_label(format!("{APP}, {}", a.page.name()));
    root.set_children(v.iter().map(|x| x.1).chain([NEWS]).collect::<Vec<_>>());
    let focus = a.focus.filter(|f| a.tabbed && v.iter().any(|x| x.1 .0 == *f)).map_or(ROOT, NodeId);
    let mut nodes: Vec<_> = v.into_iter().map(|(_, id, n)| (id, n)).collect();
    nodes.push((NEWS, news));
    nodes.push((ROOT, root));
    TreeUpdate { nodes, tree: Some(Tree::new(ROOT)), focus }
}

/// Pass the frame on to whoever's reading along. Once it's still, not sixty times a second.
fn tell(still: bool) {
    if !still { return; }
    let e = ACCESS.with(|x| x.try_borrow_mut().ok().and_then(|mut x| x.as_mut().and_then(|x| { let t = with(|a| a.pen.listen.then(|| tree(a))).flatten()?; x.update_if_active(move || t) })));
    if let Some(e) = e { e.raise(); }
}

/// A PNG as width, height and premultiplied RGBA. Windows has had the decoder since Vista.
pub fn png(b: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    // SAFETY: the bytes outlive the stream; the buffer is exactly w * h * 4.
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let s = f.CreateStream().ok()?;
        s.InitializeFromMemory(b).ok()?;
        let d = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnLoad).ok()?;
        let c = f.CreateFormatConverter().ok()?;
        c.Initialize(&d.GetFrame(0).ok()?, &GUID_WICPixelFormat32bppPRGBA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let (mut w, mut h) = (0, 0);
        c.GetSize(&mut w, &mut h).ok()?;
        let mut px = vec![0; (w * h * 4) as usize];
        c.CopyPixels(std::ptr::null(), w * 4, &mut px).ok()?;
        Some((w, h, px))
    }
}
