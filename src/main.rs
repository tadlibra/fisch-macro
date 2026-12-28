// Fisch Macro: tự câu cá trong game Fisch (Roblox). Cửa sổ và sự kiện; phần vẽ ở ui.rs, phần câu ở engine.rs.
#![windows_subsystem = "windows"]
mod config;
mod engine;
mod rodname;
mod sea;
mod ui;
mod vision;

use std::cell::RefCell;
use std::ptr::{null, null_mut};
use ui::{Act, Ui, H, W};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

thread_local!(static UI: RefCell<Option<Ui>> = const { RefCell::new(None) });

// None nếu Windows gọi lồng vào lúc đang xử lý sự kiện khác
fn with<R>(f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    UI.with(|u| u.try_borrow_mut().ok().and_then(|mut u| u.as_mut().map(f)))
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

unsafe fn show(h: HWND, ui: &Ui) {
    let mut r = RECT::default();
    GetClientRect(h, &mut r);
    let mut info: BITMAPINFO = std::mem::zeroed();
    info.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: W, biHeight: -H, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
    let dc = GetDC(h);
    SetStretchBltMode(dc, COLORONCOLOR);
    StretchDIBits(dc, 0, 0, r.right, r.bottom, 0, 0, W, H, ui.pixels().as_ptr().cast(), &info, DIB_RGB_COLORS, SRCCOPY);
    ReleaseDC(h, dc);
}

unsafe fn act(h: HWND, a: Act) {
    match a {
        Act::None => {}
        Act::Minimize => {
            ShowWindow(h, SW_MINIMIZE);
        }
        Act::Close => {
            PostMessageW(h, WM_CLOSE, 0, 0);
        }
        Act::Topmost => {
            SetWindowPos(h, if config::TOPMOST.get() == 1 { HWND_TOPMOST } else { HWND_NOTOPMOST }, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
        }
    }
}

unsafe extern "system" fn window(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // toạ độ chuột quy về khung 880x760
    let point = |mut p: POINT, screen: bool| {
        let mut r = RECT::default();
        if screen {
            ScreenToClient(h, &mut p);
        }
        GetClientRect(h, &mut r);
        (p.x * W / r.right.max(1), p.y * H / r.bottom.max(1))
    };
    let mouse = POINT { x: l as i16 as i32, y: (l >> 16) as i16 as i32 };
    match m {
        WM_TIMER => {
            if IsIconic(h) == 0 {
                with(|u| if u.tick() { show(h, u) });
            }
        }
        WM_PAINT => {
            ValidateRect(h, null());
            with(|u| show(h, u));
        }
        WM_ERASEBKGND => return 1,
        WM_NCHITTEST => {
            let (x, y) = point(mouse, true);
            return if y < 44 && with(|u| u.at(x, y).is_none()).unwrap_or(false) { HTCAPTION as LRESULT } else { HTCLIENT as LRESULT };
        }
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut t);
            let (x, y) = point(mouse, false);
            let over = with(|u| {
                u.mouse_move(x, y);
                u.at(x, y).is_some()
            });
            SetCursor(LoadCursorW(null_mut(), if over == Some(true) { IDC_HAND } else { IDC_ARROW }));
        }
        WM_MOUSELEAVE => {
            with(|u| u.mouse_move(-1, -1));
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            SetCapture(h);
            let (x, y) = point(mouse, false);
            with(|u| u.mouse_down(x, y));
        }
        WM_LBUTTONUP => {
            ReleaseCapture();
            let (x, y) = point(mouse, false);
            let a = with(|u| u.mouse_up(x, y));
            act(h, a.unwrap_or(Act::None));
        }
        WM_MOUSEWHEEL => {
            with(|u| u.wheel((w >> 16) as i16 > 0));
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            if m == WM_SYSKEYDOWN && w as u16 == VK_F4 {
                return DefWindowProcW(h, m, w, l);
            }
            let a = with(|u| u.key(w as i32, GetKeyState(VK_SHIFT as i32) < 0));
            act(h, a.unwrap_or(Act::None));
        }
        WM_CHAR => {
            with(|u| char::from_u32(w as u32).map(|c| u.typed(c)));
        }
        WM_KILLFOCUS => {
            with(|u| u.leave(None));
        }
        WM_DPICHANGED => {
            let r = &*(l as *const RECT);
            SetWindowPos(h, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}

fn main() {
    let title = wide("Fisch Macro");
    let class = wide("FischMacro");
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CreateMutexW(null(), 0, wide("FischMacroApp").as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // đang mở rồi: đưa cửa sổ cũ ra trước
            let old = FindWindowW(class.as_ptr(), null());
            if !old.is_null() {
                ShowWindow(old, SW_RESTORE);
                SetForegroundWindow(old);
            }
            return;
        }
        let dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_default();
        config::load(dir.join("settings.ini"));
        if vision::load_skins(&dir.join("Skins")).is_err() {
            let t = config::tr("Không ghi được vào thư mục chứa app. Hãy chuyển Fisch.exe sang thư mục khác, ví dụ Documents.", "Can't write to the app's folder. Move Fisch.exe to another folder, such as Documents.");
            MessageBoxW(null_mut(), wide(t).as_ptr(), title.as_ptr(), MB_ICONWARNING);
            return;
        }
        let app = GetModuleHandleW(null());
        let icon = |s| LoadImageW(app, 1 as _, IMAGE_ICON, s, s, 0);
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32, style: CS_DROPSHADOW | CS_DBLCLKS, lpfnWndProc: Some(window), cbClsExtra: 0, cbWndExtra: 0, hInstance: app,
            hIcon: icon(32), hCursor: LoadCursorW(null_mut(), IDC_ARROW), hbrBackground: null_mut(), lpszMenuName: null(), lpszClassName: class.as_ptr(), hIconSm: icon(16),
        };
        RegisterClassExW(&wc);
        let mut ui = Ui::new();
        ui.draw();
        UI.with(|u| *u.borrow_mut() = Some(ui));

        let dpi = GetDpiForSystem() as i32;
        let (w, h) = (W * dpi / 96, H * dpi / 96);
        let mut area = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0);
        let (x, y) = ((area.left + area.right - w) / 2, ((area.top + area.bottom - h) / 2).max(area.top));
        let ex = WS_EX_APPWINDOW | if config::TOPMOST.get() == 1 { WS_EX_TOPMOST } else { 0 };
        let hwnd = CreateWindowExW(ex, class.as_ptr(), title.as_ptr(), WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX, x, y, w, h, null_mut(), null_mut(), app, null());
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetTimer(hwnd, 1, 30, None);

        let at = hwnd as usize;
        let close = move || {
            PostMessageW(at as HWND, WM_CLOSE, 0, 0);
        };
        engine::start(close);
        let args: Vec<String> = std::env::args().skip(1).collect();
        if let [secs, dir] = &args[..] {
            // Fisch.exe <số giây> <thư mục log>: tự chạy để kiểm tra
            let (secs, dir) = (secs.parse().unwrap_or(0.0), dir.clone());
            std::thread::spawn(move || {
                engine::record(secs, &dir);
                close();
            });
        }
        let mut m = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        engine::stop();
    }
}
