//! One Win32 message owner. Queue input instead of holding mutable references
//! across reentrant calls to Windows (menus, dialogs, window management).
use crate::{
    devices::{Workers, WAKE},
    settings,
    tray::{info, wide, Tray, CALLBACK},
};
use perihub::{
    input::Input,
    model::{Action::*, Model, Request},
    paint::Art,
    ui::{self, Frame},
};
use std::{
    cell::RefCell,
    collections::VecDeque,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
        UI::{Controls::Dialogs::*, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

const WM_MOUSELEAVE: u32 = 0x02a3;
const SHOW: u32 = WM_APP + 2;
const QUIT: u32 = WM_APP + 3;
const CLASS: *const u16 = w!("PeriHub_Rust_SC900_K95");
type Message = (u32, usize, isize);
thread_local! {
 static QUEUE:RefCell<VecDeque<Message>>=const{RefCell::new(VecDeque::new())};
 static FRAME:RefCell<Option<Frame>>=const{RefCell::new(None)};
}
fn coords(v: isize) -> (i32, i32) {
    (v as i16 as i32, (v >> 16) as i16 as i32)
}
fn warn(hwnd: HWND, s: &str) {
    unsafe {
        MessageBoxW(
            hwnd,
            wide(s).as_ptr(),
            w!("PeriHub Devices"),
            MB_OK | MB_ICONWARNING,
        );
    }
}
unsafe fn scale(hwnd: HWND) -> f32 {
    let dpi = GetDpiForWindow(hwnd).max(96) as f32 / 96.;
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
        return dpi;
    }
    fit(dpi, mi.rcWork)
}
fn fit(dpi: f32, r: RECT) -> f32 {
    dpi.min((r.bottom - r.top) as f32 / 640.)
        .min((r.right - r.left) as f32 / 620.)
        .max(0.75)
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_PAINT => {
            let mut ps = zeroed();
            let dc = BeginPaint(hwnd, &mut ps);
            FRAME.with_borrow(|cell| {
                if let Some(frame) = cell {
                    let b = &frame.bitmap;
                    let (w, h) = (b.width() as i32, b.height() as i32);
                    SetDIBitsToDevice(
                        dc,
                        0,
                        0,
                        w as u32,
                        h as u32,
                        0,
                        0,
                        0,
                        h as u32,
                        b.data().as_ptr().cast(),
                        &info(w, h),
                        DIB_RGB_COLORS,
                    );
                }
            });
            EndPaint(hwnd, &ps);
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_GETMINMAXINFO => {
            let m = &mut *(lp as *mut MINMAXINFO);
            let s = scale(hwnd);
            m.ptMinTrackSize = POINT {
                x: (620. * s).round() as i32,
                y: (640. * s).round() as i32,
            };
            let mut mi: MONITORINFO = zeroed();
            mi.cbSize = size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi) != 0 {
                m.ptMaxPosition = POINT {
                    x: mi.rcWork.left - mi.rcMonitor.left,
                    y: mi.rcWork.top - mi.rcMonitor.top,
                };
                m.ptMaxSize = POINT {
                    x: mi.rcWork.right - mi.rcWork.left,
                    y: mi.rcWork.bottom - mi.rcWork.top,
                };
            }
            return 0;
        }
        WM_NCHITTEST => {
            let (x, y) = coords(lp);
            let mut p = POINT { x, y };
            ScreenToClient(hwnd, &mut p);
            let mut r = zeroed();
            GetClientRect(hwnd, &mut r);
            let s = scale(hwnd);
            if p.y < (35. * s) as i32 && p.x < r.right - (140. * s) as i32 {
                return HTCAPTION as isize;
            }
            if IsZoomed(hwnd) == 0
                && p.x >= r.right - (15. * s) as i32
                && p.y >= r.bottom - (15. * s) as i32
            {
                return HTBOTTOMRIGHT as isize;
            }
            return HTCLIENT as isize;
        }
        WM_NCLBUTTONDBLCLK if wp == HTCAPTION as usize => {
            toggle(hwnd);
            return 0;
        }
        WM_DPICHANGED => {
            let r = *(lp as *const RECT);
            SetWindowPos(
                hwnd,
                null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            return 0;
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            return 0;
        }
        WM_QUERYENDSESSION => return 1,
        WM_MOUSEMOVE
        | WM_LBUTTONDOWN
        | WM_LBUTTONUP
        | WM_LBUTTONDBLCLK
        | WM_MOUSEWHEEL
        | WM_CLOSE
        | WM_TIMER
        | WM_SIZE
        | WM_KEYDOWN
        | WM_CHAR
        | WM_CAPTURECHANGED
        | WM_KILLFOCUS
        | WM_ENDSESSION
        | WM_DISPLAYCHANGE
        | WM_MOUSELEAVE
        | CALLBACK
        | SHOW
        | QUIT
        | WAKE
        | 0xc000..=0xffff => {
            QUEUE.with_borrow_mut(|q| q.push_back((msg, wp, lp)));
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}
unsafe fn toggle(h: HWND) {
    ShowWindow(
        h,
        if IsZoomed(h) != 0 {
            SW_RESTORE
        } else {
            SW_MAXIMIZE
        },
    );
}
unsafe fn show(h: HWND) {
    ShowWindow(
        h,
        if IsIconic(h) != 0 {
            SW_RESTORE
        } else {
            SW_SHOW
        },
    );
    SetForegroundWindow(h);
}
fn swap(v: u32) -> u32 {
    v.swap_bytes() >> 8
}
struct App {
    h: HWND,
    m: Model,
    input: Input,
    art: Art,
    tray: Tray,
    workers: Option<Workers>,
    started: Instant,
    created: u32,
    colors: [u32; 16],
    closing: bool,
    focus_ring: bool,
}
impl App {
    unsafe fn redraw(&mut self) {
        if IsIconic(self.h) != 0 || IsWindowVisible(self.h) == 0 {
            return;
        }
        let mut r = zeroed();
        GetClientRect(self.h, &mut r);
        if r.right < 1 || r.bottom < 1 {
            return;
        }
        let s = scale(self.h);
        let mut f = ui::render(
            &self.art,
            &self.m,
            r.right as u32,
            r.bottom as u32,
            s,
            self.input.over,
            self.started.elapsed().as_secs_f64(),
        );
        self.m.scroll = self.m.scroll.clamp(0, f.max_scroll);
        if self.focus_ring {
            if let Some((rect, _)) = f.hits.iter().find(|(_, a)| Some(*a) == self.input.focus) {
                let [x, y, w, h] = rect.map(|v| (v as f32 * s).round() as i32);
                let width = f.bitmap.width() as i32;
                let height = f.bitmap.height() as i32;
                for j in y..y + h {
                    for i in x..x + w {
                        if i >= 0
                            && j >= 0
                            && i < width
                            && j < height
                            && (i == x || i == x + w - 1 || j == y || j == y + h - 1)
                            && (i + j) % 3 == 0
                        {
                            let idx = ((j * width + i) * 4) as usize;
                            f.bitmap.data_mut()[idx..idx + 3].fill(255);
                        }
                    }
                }
            }
        }
        for px in f.bitmap.data_mut().chunks_exact_mut(4) {
            px.swap(0, 2)
        }
        FRAME.with_borrow_mut(|cell| *cell = Some(f));
        InvalidateRect(self.h, null(), 0);
    }
    unsafe fn hide(&mut self) {
        if !self.tray.ready() {
            self.closing = true;
            return;
        }
        ShowWindow(self.h, SW_HIDE);
        if !self.m.prefs.hint {
            self.tray.hint();
            self.m.prefs.hint = true
        }
    }
    fn submit(&mut self, r: Request) {
        if let Some(w) = &self.workers {
            w.submit(r)
        } else {
            self.m.simulate(r)
        }
    }
    unsafe fn dispatch(&mut self, r: Request) {
        let h = self.h;
        match r {
            Request::Window(a) => match a {
                Pin => {
                    self.m.pinned = !self.m.pinned;
                    SetWindowPos(
                        h,
                        if self.m.pinned {
                            HWND_TOPMOST
                        } else {
                            HWND_NOTOPMOST
                        },
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
                Hide => self.hide(),
                Max => toggle(h),
                Min => {
                    ShowWindow(h, SW_MINIMIZE);
                }
                Choose => {
                    let mut cc: CHOOSECOLORW = zeroed();
                    cc.lStructSize = size_of::<CHOOSECOLORW>() as u32;
                    cc.hwndOwner = h;
                    cc.lpCustColors = self.colors.as_mut_ptr();
                    cc.rgbResult = swap(self.m.prefs.lighting.color);
                    cc.Flags = CC_FULLOPEN | CC_RGBINIT;
                    if ChooseColorW(&mut cc) != 0 {
                        if let Some(r) = self.m.act(Custom(swap(cc.rgbResult))) {
                            self.submit(r)
                        }
                    }
                }
                _ => {}
            },
            _ => self.submit(r),
        }
    }
    unsafe fn key(&mut self, key: u16) -> Option<Request> {
        match key {
            VK_ESCAPE => {
                self.m.popup = None;
                self.m.edit = None;
                self.input.cancel(&mut self.m);
                self.focus_ring = false;
                None
            }
            VK_TAB => {
                self.focus_ring = true;
                FRAME.with_borrow(|f| {
                    self.input
                        .navigate(&mut self.m, f.as_ref()?, GetKeyState(VK_SHIFT as i32) < 0)
                })
            }
            VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT => self.input.step(
                &mut self.m,
                if key == VK_UP || key == VK_RIGHT {
                    1
                } else {
                    -1
                },
            ),
            VK_RETURN if self.m.edit.is_some() => self.m.finish_edit(true),
            VK_RETURN | VK_SPACE if self.focus_ring => self.m.act(self.input.focus?),
            VK_F5 => self.m.act(if self.m.keyboard() || self.m.link.is_none() {
                Scan
            } else {
                Refresh
            }),
            65 if GetKeyState(VK_CONTROL as i32) < 0 => {
                if let Some(e) = &mut self.m.edit {
                    e.2 = true
                }
                None
            }
            _ => None,
        }
    }
    unsafe fn handle(&mut self, (msg, wp, lp): Message) -> bool {
        let h = self.h;
        let mut redraw = true;
        let mut req = None;
        match msg {
            WAKE => {
                redraw = false;
                let Some(workers) = &self.workers else {
                    return false;
                };
                while let Ok(e) = workers.events.try_recv() {
                    if let perihub::model::Event::Devices(id, _, k) = &e {
                        if *id == self.m.epoch
                            && *k == self.m.has_keyboard
                            && self.m.scan_error.is_empty()
                        {
                            continue;
                        }
                        self.input.cancel(&mut self.m);
                        self.focus_ring = false;
                    }
                    self.m.receive(e);
                    redraw = true;
                }
                if redraw {
                    self.tray.sync(&self.m, &self.art)
                }
            }
            SHOW => show(h),
            QUIT => self.closing = true,
            WM_ENDSESSION if wp != 0 => self.closing = true,
            WM_CLOSE => self.hide(),
            WM_TIMER if wp == 1 => {
                self.tray.sync(&self.m, &self.art);
                redraw = false;
            }
            WM_TIMER => {
                redraw = false;
                let s = scale(h);
                let dirty = FRAME.with_borrow_mut(|cell| {
                    cell.as_mut()?
                        .animate_bgra(&self.m, s, self.started.elapsed().as_secs_f64())
                });
                if let Some([x, y, w, hgt]) = dirty {
                    let area = RECT {
                        left: (x as f32 * s) as i32,
                        top: (y as f32 * s) as i32,
                        right: ((x + w) as f32 * s).ceil() as i32,
                        bottom: ((y + hgt) as f32 * s).ceil() as i32,
                    };
                    InvalidateRect(h, &area, 0);
                }
            }
            WM_SIZE | WM_DISPLAYCHANGE => {}
            CALLBACK => {
                let action = lp as u32 & 0xffff;
                match action {
                    0x400 | 0x401 | 0x405 | WM_LBUTTONUP => show(h),
                    WM_CONTEXTMENU | WM_RBUTTONUP => match self.tray.menu(&self.m) {
                        1 => show(h),
                        2 => {
                            if let Err(e) = settings::toggle_startup() {
                                warn(h, &e.to_string())
                            }
                        }
                        3 => self.closing = true,
                        _ => {}
                    },
                    _ => redraw = false,
                }
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                let s = scale(h);
                let (x, y) = coords(lp);
                let pt = ((x as f32 / s) as i32, (y as f32 / s) as i32);
                if msg == WM_MOUSEMOVE {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: h,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut track);
                } else if msg != WM_LBUTTONUP {
                    SetCapture(h);
                    self.focus_ring = false;
                }
                FRAME.with_borrow(|f| {
                    if let Some(f) = f {
                        let changed = self.input.motion(&mut self.m, f, pt);
                        match msg {
                            WM_MOUSEMOVE => redraw = changed,
                            WM_LBUTTONUP => req = self.input.up(&mut self.m, f),
                            _ => req = self.input.down(&mut self.m, f),
                        }
                    }
                });
                if msg == WM_LBUTTONUP {
                    ReleaseCapture();
                }
            }
            WM_MOUSELEAVE => self.input.over = (-1, -1),
            WM_CAPTURECHANGED => {
                if self.m.slide.is_some() {
                    self.input.cancel(&mut self.m)
                } else {
                    redraw = false
                }
            }
            WM_KILLFOCUS => {
                self.m.popup = None;
                self.input.cancel(&mut self.m);
                self.focus_ring = false;
            }
            WM_MOUSEWHEEL => {
                self.m.popup = None;
                self.m.scroll = (self.m.scroll - (wp >> 16) as i16 as i32 / 3).max(0);
            }
            WM_KEYDOWN => req = self.key(wp as u16),
            WM_CHAR => {
                if let Some(c) =
                    char::from_u32(wp as u32).filter(|c| c.is_ascii_digit() || *c == '\u{8}')
                {
                    self.m.type_digit(c)
                } else {
                    redraw = false
                }
            }
            _ if msg == self.created => {
                self.tray.reset();
                self.tray.sync(&self.m, &self.art);
            }
            _ => redraw = false,
        }
        if let Some(r) = req {
            self.dispatch(r)
        }
        redraw
    }
}
pub fn run() {
    unsafe {
        let quit = std::env::args().any(|arg| arg == "--quit");
        let demo = std::env::args().any(|arg| arg == "--demo");
        let hidden = std::env::args().any(|arg| arg == "--tray");
        let lock = CreateMutexW(null(), 0, w!("Local\\PeriHub_Devices_SC900_K95"));
        if lock.is_null() {
            return warn(null_mut(), "Could not create the Devices session lock.");
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if demo && !quit {
                CloseHandle(lock);
                return warn(null_mut(),"Quit the running Devices instance from its tray menu first, then open Demo again.");
            }
            for _ in 0..40 {
                let prev = FindWindowW(CLASS, null());
                if !prev.is_null() {
                    PostMessageW(prev, if quit { QUIT } else { SHOW }, 0, 0);
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            CloseHandle(lock);
            return;
        }
        if quit {
            CloseHandle(lock);
            return;
        }
        if !demo
            && windows_sys::Win32::System::Pipes::WaitNamedPipeW(
                w!(r"\\.\pipe\Devices_SC900_K95_single_instance"),
                1,
            ) != 0
        {
            CloseHandle(lock);
            return warn(
                null_mut(),
                "Quit the earlier Devices app from its tray menu before starting the Rust version.",
            );
        }
        let instance = GetModuleHandleW(null());
        let mut class: WNDCLASSW = zeroed();
        class.lpszClassName = CLASS;
        class.hInstance = instance;
        class.style = CS_DBLCLKS;
        class.hIcon = LoadIconW(instance, 1usize as _);
        class.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        class.lpfnWndProc = Some(proc);
        if RegisterClassW(&class) == 0 {
            return warn(null_mut(), "Cannot register Devices window.");
        }
        let s = GetDpiForSystem().max(96) as f32 / 96.;
        let mut area: RECT = zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0);
        let s = fit(s, area);
        let width = (620. * s).round() as i32;
        let height = ((800. * s).round() as i32)
            .min(area.bottom - area.top)
            .max((640. * s).round() as i32);
        let h = CreateWindowExW(
            WS_EX_APPWINDOW,
            CLASS,
            w!("Devices 0.7.0-beta.1"),
            WS_POPUP | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU,
            area.left + ((area.right - area.left - width) / 2).max(0),
            area.top + ((area.bottom - area.top - height) / 2).max(0),
            width,
            height,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if h.is_null() {
            return warn(null_mut(), "Cannot open Devices window.");
        }
        let art = match Art::load() {
            Ok(a) => a,
            Err(e) => return warn(h, &e),
        };
        let m = if demo {
            Model::demo()
        } else {
            Model {
                prefs: settings::load(),
                ..Default::default()
            }
        };
        let workers = (!demo).then(|| Workers::new(h as usize, m.prefs.lighting));
        let mut app = App {
            h,
            m,
            input: Input::default(),
            art,
            tray: Tray::new(h),
            workers,
            started: Instant::now(),
            created: RegisterWindowMessageW(w!("TaskbarCreated")),
            colors: [0xffffff; 16],
            closing: false,
            focus_ring: false,
        };
        app.tray.sync(&app.m, &app.art);
        if !hidden || !app.tray.ready() {
            show(h)
        }
        let mut widget = false;
        let mut preview = false;
        SetTimer(h, 1, 2000, None);
        app.redraw();
        let mut msg = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            let old = app.m.prefs.clone();
            let mut dirty = false;
            while let Some(e) = QUEUE.with_borrow_mut(|q| q.pop_front()) {
                dirty |= app.handle(e);
                if app.closing {
                    break;
                }
            }
            if app.closing {
                break;
            }
            if old != app.m.prefs {
                if !demo {
                    if let Err(e) = settings::save(&app.m.prefs) {
                        warn(h, &format!("Could not save preferences. {e}"))
                    }
                }
                app.tray.sync(&app.m, &app.art);
                if old.lighting.mode != app.m.prefs.lighting.mode {
                    app.started = Instant::now()
                }
            }
            if dirty {
                let animate = app.m.keyboard()
                    && app.m.prefs.lighting.mode.animated()
                    && !app.m.failed_light
                    && IsWindowVisible(h) != 0
                    && IsIconic(h) == 0;
                if animate != preview {
                    preview = animate;
                    if animate {
                        SetTimer(h, 2, 100, None);
                    } else {
                        KillTimer(h, 2);
                    }
                }
                let combined =
                    app.m.prefs.tray && app.m.prefs.style == 1 && app.m.battery.is_some();
                if widget != combined {
                    widget = combined;
                    SetTimer(h, 1, if widget { 400 } else { 2000 }, None);
                }
                app.redraw()
            }
        }
        KillTimer(h, 1);
        KillTimer(h, 2);
        ShowWindow(h, SW_HIDE);
        drop(app);
        DestroyWindow(h);
        CloseHandle(lock);
    }
}
