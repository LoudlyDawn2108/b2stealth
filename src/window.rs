// Win32 window creation and message loop

use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, LoadCursorW, PostQuitMessage, RegisterClassExW, SendMessageW,
    ShowWindow, CS_HREDRAW, CS_VREDRAW, IDC_ARROW, SW_SHOWNOACTIVATE, WM_DESTROY,
    WM_ERASEBKGND, WM_LBUTTONDOWN, WM_NCLBUTTONDOWN, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, HTCAPTION, SM_CXSCREEN, SM_CYSCREEN,
};

const WINDOW_WIDTH: i32 = 300;
const WINDOW_HEIGHT: i32 = 50;

pub fn create_window() -> windows::core::Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None)?;

        let class_name = w!("B2StealthWindowClass");

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW, // NO CS_OWNDC or CS_CLASSDC
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: Default::default(), // null — we handle all painting
            lpszClassName: class_name,
            ..Default::default()
        };

        RegisterClassExW(&wc);

        // Position: center-right of primary monitor
        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);
        let x = screen_w - WINDOW_WIDTH - 20; // 20px margin from right edge
        let y = (screen_h - WINDOW_HEIGHT) / 2;

        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TOPMOST,
            class_name,
            w!("B2Stealth"),
            WS_POPUP,
            x,
            y,
            WINDOW_WIDTH,
            WINDOW_HEIGHT,
            None,
            None,
            Some(instance.into()),
            None,
        )?;

        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

        Ok(hwnd)
    }
}

extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_DESTROY => {
                // Revoke OLE drop target before window destruction
                let _ = crate::drop_target::unregister_drop_target(hwnd);
                PostQuitMessage(0);
                LRESULT(0)
            }
            WM_ERASEBKGND => {
                // Prevent GDI background erase — we draw everything via D2D + ULW
                LRESULT(1)
            }
            WM_LBUTTONDOWN => {
                // Allow dragging the window by clicking anywhere
                let _ = ReleaseCapture();
                let _ = SendMessageW(
                    hwnd,
                    WM_NCLBUTTONDOWN,
                    Some(WPARAM(HTCAPTION as usize)),
                    Some(LPARAM(0)),
                );
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
