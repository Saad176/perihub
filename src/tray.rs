//! Shell icons and a click-through battery readout in verified taskbar slots.
use crate::settings;
use perihub::{
    model::Model,
    mouse::Link,
    paint::{self, Art, Icon, WidgetArea, R},
};
use std::{
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use tiny_skia::Pixmap;
use windows_sys::{
    core::{w, GUID},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{HiDpi::GetDpiForWindow, Shell::*, WindowsAndMessaging::*},
    },
};
pub const CALLBACK: u32 = WM_APP + 1;
const APP_GUID: GUID = GUID::from_u128(0xb8507688_c27b_45ee_a77b_263826d33627);
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn put(dst: &mut [u16], s: &str) {
    let len = dst.len() - 1;
    for (a, b) in dst.iter_mut().take(len).zip(s.encode_utf16()) {
        *a = b
    }
}
pub fn info(w: i32, h: i32) -> BITMAPINFO {
    let mut b: BITMAPINFO = unsafe { zeroed() };
    b.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    b.bmiHeader.biWidth = w;
    b.bmiHeader.biHeight = -h;
    b.bmiHeader.biPlanes = 1;
    b.bmiHeader.biBitCount = 32;
    b
}
unsafe fn dib(image: &Pixmap) -> HBITMAP {
    let mut raw = null_mut();
    let b = CreateDIBSection(
        null_mut(),
        &info(image.width() as i32, image.height() as i32),
        DIB_RGB_COLORS,
        &mut raw,
        null_mut(),
        0,
    );
    if !b.is_null() {
        std::ptr::copy_nonoverlapping(image.data().as_ptr(), raw.cast(), image.data().len())
    }
    b
}
unsafe fn make_icon(image: &Pixmap) -> HICON {
    // All notification artwork is white, so RGBA and BGRA are identical.
    let color = dib(image);
    if color.is_null() {
        return null_mut();
    }
    // Windows can treat an all-zero alpha channel as a legacy icon. An AND
    // mask bit of 1 preserves the taskbar underneath a transparent pixel.
    let width = image.width() as usize;
    let height = image.height() as usize;
    let stride = width.div_ceil(16) * 2;
    let mut bits = vec![0u8; stride * height];
    for (i, pixel) in image.data().chunks_exact(4).enumerate() {
        if pixel[3] == 0 {
            let (x, y) = (i % width, i / width);
            bits[y * stride + x / 8] |= 0x80 >> (x % 8);
        }
    }
    let mask = CreateBitmap(width as i32, height as i32, 1, 1, bits.as_ptr().cast());
    if mask.is_null() {
        DeleteObject(color);
        return null_mut();
    }
    let icon = CreateIconIndirect(&ICONINFO {
        fIcon: 1,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask,
        hbmColor: color,
    });
    DeleteObject(mask);
    DeleteObject(color);
    icon
}
#[derive(Default)]
struct Slot {
    last: Option<(Icon, String, u32)>,
    guid: bool,
}
impl Slot {
    unsafe fn data(&self, hwnd: HWND, id: u32) -> NOTIFYICONDATAW {
        let mut d: NOTIFYICONDATAW = zeroed();
        d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        d.hWnd = hwnd;
        d.uID = id;
        if self.guid {
            d.uFlags = NIF_GUID;
            d.guidItem = APP_GUID
        }
        d
    }
    unsafe fn update(
        &mut self,
        hwnd: HWND,
        id: u32,
        art: &Art,
        value: Option<(Icon, String)>,
        size: u32,
    ) {
        let Some((kind, tip)) = value else {
            self.remove(hwnd, id);
            return;
        };
        let next = (kind, tip, size);
        if self.last.as_ref() == Some(&next) {
            return;
        }
        let adding = self.last.is_none();
        if adding {
            self.guid = id == 1;
        }
        let mut data = self.data(hwnd, id);
        data.uFlags |= NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
        put(&mut data.szTip, &next.1);
        data.uCallbackMessage = CALLBACK;
        let handle = make_icon(&paint::icon(art, kind, size));
        if handle.is_null() {
            return;
        }
        data.hIcon = handle;
        let mut ok = Shell_NotifyIconW(if adding { NIM_ADD } else { NIM_MODIFY }, &data);
        if ok == 0 && adding && self.guid {
            self.guid = false;
            data.uFlags &= !NIF_GUID;
            ok = Shell_NotifyIconW(NIM_ADD, &data);
        }
        DestroyIcon(handle);
        if ok != 0 {
            self.last = Some(next);
            if adding {
                let mut d = self.data(hwnd, id);
                d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                Shell_NotifyIconW(NIM_SETVERSION, &d);
            }
        } else {
            self.remove(hwnd, id);
        }
    }
    unsafe fn remove(&mut self, hwnd: HWND, id: u32) {
        if self.last.take().is_some() {
            Shell_NotifyIconW(NIM_DELETE, &self.data(hwnd, id));
        }
    }
}
fn rect(r: RECT) -> R {
    [r.left, r.top, r.right, r.bottom]
}
unsafe fn area(hwnd: HWND, app_guid: bool) -> Option<(HWND, WidgetArea, u32)> {
    let slot = |id| {
        let mut data: NOTIFYICONIDENTIFIER = zeroed();
        data.cbSize = size_of::<NOTIFYICONIDENTIFIER>() as u32;
        data.hWnd = hwnd;
        data.uID = id;
        if id == 1 && app_guid {
            data.guidItem = APP_GUID;
        }
        let mut r = zeroed();
        (Shell_NotifyIconGetRect(&data, &mut r) == 0).then(|| rect(r))
    };
    let slots = [slot(2), slot(3)];
    let app = slot(1);
    for name in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
        let mut bar = null_mut();
        loop {
            bar = FindWindowExW(null_mut(), bar, name, null());
            if bar.is_null() {
                break;
            }
            let tray = FindWindowExW(bar, null_mut(), w!("TrayNotifyWnd"), null());
            let mut bounds = zeroed();
            if tray.is_null() || GetWindowRect(tray, &mut bounds) == 0 {
                continue;
            }
            let dpi = GetDpiForWindow(bar).max(96);
            let rtl = GetWindowLongW(tray, GWL_EXSTYLE) as u32 & WS_EX_LAYOUTRTL != 0;
            if let Some(mut area) =
                paint::widget_area(slots, app, rect(bounds), rtl, (dpi / 24) as i32)
            {
                let [x, y, w, h] = area.bounds;
                let mut pt = POINT { x, y };
                if ScreenToClient(bar, &mut pt) != 0 && w <= 512 && h <= 256 {
                    area.bounds = [pt.x, pt.y, w, h];
                    return Some((bar, area, dpi));
                }
            }
        }
    }
    None
}
#[derive(Default)]
struct Surface {
    child: HWND,
    key: Option<(R, u32, Option<u8>, bool)>,
}
impl Surface {
    unsafe fn close(&mut self) {
        if !self.child.is_null() {
            DestroyWindow(self.child);
            self.child = null_mut();
        }
        self.key = None
    }
    unsafe fn display(
        &mut self,
        bar: HWND,
        area: &WidgetArea,
        dpi: u32,
        art: &Art,
        v: Option<u8>,
    ) -> bool {
        let r = area.bounds;
        let compact = area.single.is_some();
        let [x, y, width, height] = r;
        if self.child.is_null() || GetAncestor(self.child, GA_PARENT) != bar {
            self.close();
            self.child = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT,
                w!("Static"),
                w!("PeriHub battery widget"),
                WS_CHILD,
                x,
                y,
                width,
                height,
                bar,
                null_mut(),
                null_mut(),
                null(),
            );
            if self.child.is_null() {
                return false;
            }
        }
        if self.key == Some((r, dpi, v, compact)) {
            return true;
        }
        let scale = dpi as f32 / 96.;
        let image = if compact {
            paint::compact_widget(art, width as u32, height as u32, v, scale)
        } else {
            paint::widget(art, width as u32, height as u32, v, scale)
        };
        let bmp = dib(&image);
        if bmp.is_null() {
            return false;
        }
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            DeleteObject(bmp);
            return false;
        }
        let prev = SelectObject(dc, bmp);
        let blend = BLENDFUNCTION {
            BlendOp: 0,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: 1,
        };
        let ok = UpdateLayeredWindow(
            self.child,
            null_mut(),
            null(),
            &SIZE {
                cx: width,
                cy: height,
            },
            dc,
            &POINT { x: 0, y: 0 },
            0,
            &blend,
            ULW_ALPHA,
        );
        SelectObject(dc, prev);
        DeleteObject(bmp);
        DeleteDC(dc);
        if ok != 0
            && SetWindowPos(
                self.child,
                HWND_TOP,
                x,
                y,
                width,
                height,
                SWP_SHOWWINDOW | SWP_NOACTIVATE,
            ) != 0
        {
            self.key = Some((r, dpi, v, compact));
            return true;
        }
        false
    }
}
pub struct Tray {
    hwnd: HWND,
    icons: [Slot; 3],
    surface: Surface,
    last_connected: Option<Instant>,
}
impl Tray {
    pub fn new(hwnd: HWND) -> Self {
        Self {
            hwnd,
            icons: Default::default(),
            surface: Surface::default(),
            last_connected: None,
        }
    }
    pub fn ready(&self) -> bool {
        self.icons[0].last.is_some()
    }
    pub fn widget_active(&self) -> bool {
        self.last_connected.is_some()
    }
    fn track_widget(&mut self, m: &Model, now: Instant) {
        // Allow several device scans for USB/receiver handoffs without
        // deleting the slots. Explicit preference changes take effect at once.
        if !m.prefs.tray || m.prefs.style != 1 {
            self.last_connected = None;
        } else if m.link.is_some() {
            self.last_connected = Some(now);
        } else if self
            .last_connected
            .is_some_and(|last| now.duration_since(last) >= Duration::from_secs(10))
        {
            self.last_connected = None;
        }
    }
    pub unsafe fn reset(&mut self) {
        self.surface.close();
        self.icons = Default::default()
    }
    pub unsafe fn sync(&mut self, m: &Model, art: &Art) {
        let size = GetSystemMetrics(SM_CXSMICON).clamp(16, 128) as u32;
        let tip = if let Some(link) = m.link {
            format!(
                "SC900 Pro · {} · {}",
                m.battery
                    .map_or("Battery unavailable".to_string(), |v| format!("{v}%")),
                if link == Link::Wired {
                    "USB wired"
                } else {
                    "8K receiver"
                }
            )
        } else if m.has_keyboard {
            "PeriHub · K95 Platinum connected".into()
        } else {
            "PeriHub · No supported devices detected".into()
        };
        self.icons[0].update(self.hwnd, 1, art, Some((Icon::App, tip)), size);
        self.track_widget(m, Instant::now());
        if self.widget_active() {
            self.combined(art, m.link.and(m.battery), size);
            return;
        }
        self.surface.close();
        let value = m.battery.filter(|_| m.link.is_some() && m.prefs.tray);
        let number = m.prefs.style == 2;
        for i in 1..=2 {
            let desired = value.filter(|_| i == 1 || !number).map(|v| {
                (
                    if i == 1 {
                        Icon::Charge(v, number)
                    } else {
                        Icon::Mouse
                    },
                    format!("SC900 Pro battery: {v}%"),
                )
            });
            self.icons[i].update(self.hwnd, i as u32 + 1, art, desired, size);
        }
    }
    unsafe fn combined(&mut self, art: &Art, value: Option<u8>, size: u32) {
        let tip = value.map_or_else(
            || "SC900 Pro battery unavailable".into(),
            |v| format!("SC900 Pro battery: {v}%"),
        );
        let expand = "Drag next to the SC900 Pro battery to widen the widget";
        // Keep the existing IDs (and the user's pin choices) through missed
        // readings. Register both before asking Explorer for their locations.
        for (i, (kind, label)) in [(Icon::Compact(value), tip.as_str()), (Icon::Expand, expand)]
            .into_iter()
            .enumerate()
        {
            if self.icons[i + 1].last.is_none() {
                self.icons[i + 1].update(
                    self.hwnd,
                    i as u32 + 2,
                    art,
                    Some((kind, label.into())),
                    size,
                );
            }
        }
        let placement = area(self.hwnd, self.icons[0].guid).and_then(|(bar, area, dpi)| {
            self.surface
                .display(bar, &area, dpi, art, value)
                .then_some(area)
        });
        if placement.is_none() {
            self.surface.close();
        }
        for i in 0..2 {
            let desired = match &placement {
                Some(area) if area.single.is_none() || area.single == Some(i) => {
                    (Icon::Spacer, tip.clone())
                }
                None if i == 0 => (Icon::Compact(value), tip.clone()),
                _ => (Icon::Expand, expand.into()),
            };
            self.icons[i + 1].update(self.hwnd, i as u32 + 2, art, Some(desired), size);
        }
    }
    pub unsafe fn hint(&self) {
        let mut d = self.icons[0].data(self.hwnd, 1);
        d.uFlags |= NIF_INFO;
        d.dwInfoFlags = NIIF_INFO;
        put(&mut d.szInfoTitle, "Devices is in the tray");
        put(
            &mut d.szInfo,
            "Click the tray icon to reopen. Use its menu to quit.",
        );
        Shell_NotifyIconW(NIM_MODIFY, &d);
    }
    pub unsafe fn menu(&self, m: &Model) -> i32 {
        let h = CreatePopupMenu();
        if h.is_null() {
            return 0;
        }
        AppendMenuW(h, MF_STRING, 1, w!("Open Devices"));
        if m.link.is_some() {
            let tip = m.battery.map_or("unavailable".into(), |v| format!("{v}%"));
            AppendMenuW(
                h,
                MF_DISABLED | MF_GRAYED,
                0,
                wide(&format!("Mouse battery: {tip}")).as_ptr(),
            );
        }
        AppendMenuW(h, MF_SEPARATOR, 0, null());
        AppendMenuW(
            h,
            if m.demo {
                MF_GRAYED
            } else if settings::startup() {
                MF_CHECKED
            } else {
                MF_STRING
            },
            2,
            w!("Start with Windows"),
        );
        AppendMenuW(h, MF_SEPARATOR, 0, null());
        AppendMenuW(h, MF_STRING, 3, w!("Quit"));
        let mut point = zeroed();
        GetCursorPos(&mut point);
        SetForegroundWindow(self.hwnd);
        let result = TrackPopupMenu(
            h,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            point.x,
            point.y,
            0,
            self.hwnd,
            null(),
        );
        PostMessageW(self.hwnd, WM_NULL, 0, 0);
        DestroyMenu(h);
        result
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            self.surface.close();
            for (i, s) in self.icons.iter_mut().enumerate() {
                s.remove(self.hwnd, i as u32 + 1)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combined_slots_survive_reading_gaps_and_short_reconnects() {
        let mut tray = Tray::new(null_mut());
        let mut m = Model::default();
        m.prefs.tray = true;
        m.prefs.style = 1;
        let start = Instant::now();
        tray.track_widget(&m, start);
        assert!(!tray.widget_active());
        m.link = Some(Link::Receiver);
        tray.track_widget(&m, start);
        assert!(tray.widget_active());
        m.link = None;
        tray.track_widget(&m, start + Duration::from_secs(6));
        assert!(tray.widget_active());
        m.link = Some(Link::Wired);
        tray.track_widget(&m, start + Duration::from_secs(7));
        m.link = None;
        tray.track_widget(&m, start + Duration::from_secs(11));
        assert!(tray.widget_active());
        tray.track_widget(&m, start + Duration::from_secs(17));
        assert!(!tray.widget_active());
        m.link = Some(Link::Wired);
        tray.track_widget(&m, start + Duration::from_secs(18));
        m.prefs.tray = false;
        tray.track_widget(&m, start + Duration::from_secs(18));
        assert!(!tray.widget_active());
    }

    #[test]
    fn transparent_spacer_preserves_the_background_in_win32() {
        // Include a width with padding in the word-aligned monochrome mask.
        for size in [16, 20, 32] {
            let spacer = Pixmap::new(size, size).unwrap();
            unsafe {
                let dc = CreateCompatibleDC(null_mut());
                assert!(!dc.is_null());
                let background = dib(&spacer);
                assert!(!background.is_null());
                let old = SelectObject(dc, background);
                assert!(!old.is_null());
                let color = 0x0071_3925;
                for y in 0..size as i32 {
                    for x in 0..size as i32 {
                        assert_ne!(SetPixel(dc, x, y, color), CLR_INVALID);
                    }
                }
                let icon = make_icon(&spacer);
                assert!(!icon.is_null());
                let drawn = DrawIconEx(
                    dc,
                    0,
                    0,
                    icon,
                    size as i32,
                    size as i32,
                    0,
                    null_mut(),
                    DI_NORMAL,
                );
                let actual = (0..size as i32)
                    .flat_map(|y| (0..size as i32).map(move |x| GetPixel(dc, x, y)))
                    .collect::<Vec<_>>();
                DestroyIcon(icon);
                SelectObject(dc, old);
                DeleteObject(background);
                DeleteDC(dc);
                assert_ne!(drawn, 0);
                assert!(actual.iter().all(|&pixel| pixel == color));
            }
        }
    }
}
