// Win32 window creation and message loop

use std::sync::{Arc, Mutex};

use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetWindowLongPtrW, LoadCursorW, PostQuitMessage,
    RegisterClassExW, SendMessageW, SetWindowLongPtrW, ShowWindow, CS_HREDRAW, CS_VREDRAW,
    GWLP_USERDATA, IDC_ARROW, SW_SHOWNOACTIVATE, WM_DESTROY, WM_ERASEBKGND, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_NCLBUTTONDOWN, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, GetSystemMetrics, HTCAPTION, SM_CXSCREEN, SM_CYSCREEN,
};

use crate::app::{AppState, DockState};
use crate::graphics::Graphics;
use crate::ui;

const WINDOW_WIDTH: i32 = 300;
const WINDOW_HEIGHT: i32 = 50;

/// Custom message ID for re-render requests (e.g., after drop target adds text).
pub const WM_APP_RERENDER: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 1;

/// Shared application context stored in GWLP_USERDATA for WndProc access.
pub struct WndState {
    pub state: Arc<Mutex<AppState>>,
    pub graphics: Graphics,
}

pub fn create_window() -> windows::core::Result<HWND> {
    // Safety: Win32 window creation APIs. Called on main thread after OleInitialize.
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

/// Store application state pointer in window's user data.
///
/// # Safety
/// The caller must ensure `wnd_state` lives at least as long as the window.
pub unsafe fn set_wnd_state(hwnd: HWND, wnd_state: *mut WndState) {
    // Safety: Setting GWLP_USERDATA with a valid pointer. Caller guarantees lifetime.
    SetWindowLongPtrW(hwnd, GWLP_USERDATA, wnd_state as isize);
}

/// Render the current UI state to the window.
fn render_current_state(hwnd: HWND, wnd: &mut WndState) {
    let state = wnd.state.lock().expect("lock state for render");
    // Clone the dwrite_factory COM reference before borrowing graphics mutably.
    // IDWriteFactory::clone() is just an AddRef — very cheap.
    let dwrite = wnd.graphics.dwrite_factory.clone();
    // Safety: D2D render calls. Single-threaded, called from WndProc on main thread.
    let _ = wnd.graphics.render(hwnd, |rt| unsafe {
        match state.dock_state {
            DockState::Collapsed => {
                ui::draw_collapsed(rt, &dwrite, &state);
            }
            DockState::Expanded { .. } => {
                // Expanded rendering will be added in Task 9
                ui::draw_collapsed(rt, &dwrite, &state);
            }
        }
    });
}

extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // Safety: All Win32 API calls in this function are on the main thread (STA).
    unsafe {
        match msg {
            WM_DESTROY => {
                // Safety: Revoke OLE drop target before window destruction.
                let _ = crate::drop_target::unregister_drop_target(hwnd);
                PostQuitMessage(0);
                LRESULT(0)
            }
            WM_ERASEBKGND => {
                // Prevent GDI background erase — we draw everything via D2D + ULW
                LRESULT(1)
            }
            WM_LBUTTONDOWN => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
                if ptr != 0 {
                    let x = (lparam.0 & 0xFFFF) as i16 as f32;
                    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;

                    let wnd = &*(ptr as *const WndState);
                    let dock_state = {
                        let state = wnd.state.lock().expect("lock for hit test");
                        state.dock_state
                    };

                    match dock_state {
                        DockState::Collapsed => {
                            let action = ui::hit_test_collapsed(x, y);
                            if action == ui::CollapsedAction::DragHandle {
                                // Safety: ReleaseCapture + SendMessage for window dragging.
                                let _ = ReleaseCapture();
                                let _ = SendMessageW(
                                    hwnd,
                                    WM_NCLBUTTONDOWN,
                                    Some(WPARAM(HTCAPTION as usize)),
                                    Some(LPARAM(0)),
                                );
                            }
                            // For button actions, wait for WM_LBUTTONUP
                        }
                        DockState::Expanded { .. } => {
                            // Expanded hit test will be added in Task 9
                            // For now, allow dragging
                            let _ = ReleaseCapture();
                            let _ = SendMessageW(
                                hwnd,
                                WM_NCLBUTTONDOWN,
                                Some(WPARAM(HTCAPTION as usize)),
                                Some(LPARAM(0)),
                            );
                        }
                    }
                } else {
                    // No state yet — allow dragging as before
                    let _ = ReleaseCapture();
                    let _ = SendMessageW(
                        hwnd,
                        WM_NCLBUTTONDOWN,
                        Some(WPARAM(HTCAPTION as usize)),
                        Some(LPARAM(0)),
                    );
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
                if ptr != 0 {
                    let x = (lparam.0 & 0xFFFF) as i16 as f32;
                    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;

                    let wnd = &mut *(ptr as *mut WndState);
                    let dock_state = {
                        let state = wnd.state.lock().expect("lock for hit test");
                        state.dock_state
                    };

                    match dock_state {
                        DockState::Collapsed => {
                            let action = ui::hit_test_collapsed(x, y);
                            match action {
                                ui::CollapsedAction::Clear => {
                                    let mut state = wnd.state.lock().expect("lock for clear");
                                    state.clear_buffer();
                                    drop(state);
                                    render_current_state(hwnd, wnd);
                                }
                                ui::CollapsedAction::Quit => {
                                    // Safety: DestroyWindow triggers WM_DESTROY for cleanup.
                                    let _ = DestroyWindow(hwnd);
                                }
                                ui::CollapsedAction::Expand => {
                                    {
                                        let mut state = wnd.state.lock().expect("lock for expand");
                                        state.toggle_expand();
                                    }
                                    // Resize will be wired in Task 9
                                    render_current_state(hwnd, wnd);
                                }
                                ui::CollapsedAction::DragHandle => {
                                    // No action on mouse up for drag areas
                                }
                            }
                        }
                        DockState::Expanded { .. } => {
                            // Expanded hit test will be added in Task 9
                        }
                    }
                }
                LRESULT(0)
            }
            WM_APP_RERENDER => {
                // Custom message: re-render after state change (e.g., drop target added text)
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
                if ptr != 0 {
                    let wnd = &mut *(ptr as *mut WndState);
                    render_current_state(hwnd, wnd);
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
