// Win32 window creation and message loop

use std::sync::{Arc, Mutex};

use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetWindowLongPtrW, GetWindowRect, LoadCursorW,
    PostMessageW, PostQuitMessage, RegisterClassExW, SendMessageW, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA, IDC_ARROW, SWP_NOACTIVATE, SWP_NOZORDER,
    SW_SHOWNOACTIVATE, WM_DESTROY, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE,
    WM_MOUSEWHEEL, WM_NCLBUTTONDOWN, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_THICKFRAME,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, GetSystemMetrics, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT,
    HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, MINMAXINFO, SM_CXSCREEN, SM_CYSCREEN,
    WM_GETMINMAXINFO, WM_NCCALCSIZE, WM_NCHITTEST, WM_SIZE,
};

use crate::api::{self, HttpApiClient};
use crate::app::{AppState, CaptureMode, DockState, Tab};
use crate::graphics::Graphics;
use crate::ui;

const WINDOW_WIDTH: i32 = ui::PILL_WIDTH;
const WINDOW_HEIGHT: i32 = ui::PILL_HEIGHT;

/// Custom message ID for re-render requests (e.g., after drop target adds text).
pub const WM_APP_RERENDER: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 1;
pub const WM_APP_CAPTURE_RUNNING: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 2;
pub const WM_APP_CAPTURE_COMPLETE: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 3;
pub const WM_APP_CAPTURE_CANCELLED: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 4;
/// Posted by the send worker; LPARAM owns a `Box<Result<String, String>>`.
pub const WM_APP_SEND_COMPLETE: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 5;

/// Shared application context stored in GWLP_USERDATA for WndProc access.
pub struct WndState {
    pub state: Arc<Mutex<AppState>>,
    pub graphics: Graphics,
    pub scroll_state: ui::ScrollState,
    pub expanded_w: i32,
    pub expanded_h: i32,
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
            WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            class_name,
            w!("B2Stealth"),
            WS_POPUP | WS_THICKFRAME,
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
    let dwrite = wnd.graphics.dwrite_factory.clone();
    let scroll_offset = wnd.scroll_state.offset;
    let exp_w = wnd.expanded_w as f32;
    let exp_h = wnd.expanded_h as f32;
    // Safety: D2D render calls. Single-threaded, called from WndProc on main thread.
    let _ = wnd.graphics.render(hwnd, |rt| unsafe {
        match state.dock_state {
            DockState::Collapsed => {
                ui::draw_collapsed(rt, &dwrite, &state);
            }
            DockState::Expanded { .. } => {
                ui::draw_expanded(rt, &dwrite, &state, scroll_offset, exp_w, exp_h);
            }
        }
    });
}

/// Resize the window and graphics pipeline for the given dock state.
/// Keeps the top-right corner of the window in the same position.
fn resize_for_state(hwnd: HWND, wnd: &mut WndState, new_w: i32, new_h: i32) {
    let _ = wnd.graphics.resize(new_w, new_h);
    // Safety: GetWindowRect and SetWindowPos are standard Win32 APIs on main thread.
    unsafe {
        let mut rc = RECT::default();
        let _ = GetWindowRect(hwnd, &mut rc);
        let _ = SetWindowPos(
            hwnd,
            None,
            rc.right - new_w,
            rc.top,
            new_w,
            new_h,
            SWP_NOACTIVATE | SWP_NOZORDER,
        );
    }
}

extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // Wrap the entire handler in catch_unwind to prevent panics from crossing
    // the extern "system" FFI boundary, which is undefined behavior and causes
    // STATUS_STACK_BUFFER_OVERRUN on Windows.
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // Safety: All Win32 API calls in this function are on the main thread (STA).
        unsafe { wnd_proc_inner(hwnd, msg, wparam, lparam) }
    }));
    match result {
        Ok(lresult) => lresult,
        Err(e) => {
            let msg_str = if let Some(s) = e.downcast_ref::<&str>() {
                s.to_string()
            } else if let Some(s) = e.downcast_ref::<String>() {
                s.clone()
            } else {
                "unknown panic".to_string()
            };
            eprintln!("[b2stealth] WndProc panic: {msg_str}");
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
    }
}

/// Inner wnd_proc implementation, separated so catch_unwind can wrap it.
///
/// # Safety
/// All Win32 API calls are on the main STA thread.
unsafe fn wnd_proc_inner(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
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
        WM_MOUSEACTIVATE => {
            // Prevent window activation on mouse click — keep focus on underlying window
            LRESULT(3) // MA_NOACTIVATE
        }
        WM_NCCALCSIZE => {
            // Zero out frame margins so client area = window area.
            // WS_THICKFRAME adds a frame, but with UpdateLayeredWindow the frame
            // is never painted. We still need client coords to match window coords.
            if wparam.0 != 0 {
                // wParam == TRUE: don't modify NCCALCSIZE_PARAMS, so client = window
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_NCHITTEST => {
            // Custom hit testing: allow resize edges only when expanded.
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
            if ptr != 0 {
                let wnd = &*(ptr as *const WndState);
                let dock_state = {
                    let state = wnd.state.lock().expect("lock for nchittest");
                    state.dock_state
                };
                if matches!(dock_state, DockState::Expanded { .. }) {
                    // Get cursor position relative to window
                    let mut rc = RECT::default();
                    let _ = GetWindowRect(hwnd, &mut rc);
                    let cx = (lparam.0 & 0xFFFF) as i16 as i32;
                    let cy = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                    let x = cx - rc.left;
                    let y = cy - rc.top;
                    let w = rc.right - rc.left;
                    let h = rc.bottom - rc.top;
                    let border = ui::RESIZE_BORDER as i32;

                    let on_left = x < border;
                    let on_right = x >= w - border;
                    let on_top = y < border;
                    let on_bottom = y >= h - border;

                    let ht = if on_top && on_left {
                        HTTOPLEFT
                    } else if on_top && on_right {
                        HTTOPRIGHT
                    } else if on_bottom && on_left {
                        HTBOTTOMLEFT
                    } else if on_bottom && on_right {
                        HTBOTTOMRIGHT
                    } else if on_left {
                        HTLEFT
                    } else if on_right {
                        HTRIGHT
                    } else if on_top {
                        HTTOP
                    } else if on_bottom {
                        HTBOTTOM
                    } else {
                        HTCLIENT
                    };
                    return LRESULT(ht as isize);
                }
            }
            // Collapsed or no state: normal client hit
            LRESULT(HTCLIENT as isize)
        }
        WM_GETMINMAXINFO => {
            // Enforce minimum panel size when resizing
            let info = &mut *(lparam.0 as *mut MINMAXINFO);
            info.ptMinTrackSize.x = ui::MIN_PANEL_WIDTH;
            info.ptMinTrackSize.y = ui::MIN_PANEL_HEIGHT;
            LRESULT(0)
        }
        WM_SIZE => {
            // Window was resized — update graphics pipeline and re-render
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
            if ptr != 0 {
                let wnd = &mut *(ptr as *mut WndState);
                let new_w = (lparam.0 & 0xFFFF) as i32;
                let new_h = ((lparam.0 >> 16) & 0xFFFF) as i32;
                if new_w > 0 && new_h > 0 {
                    let dock_state = {
                        let state = wnd.state.lock().expect("lock for wm_size");
                        state.dock_state
                    };
                    // Only store dimensions when expanded (collapsed has fixed size)
                    if matches!(dock_state, DockState::Expanded { .. }) {
                        wnd.expanded_w = new_w;
                        wnd.expanded_h = new_h;
                    }
                    let _ = wnd.graphics.resize(new_w, new_h);
                    render_current_state(hwnd, wnd);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
            if ptr != 0 {
                let x = (lparam.0 & 0xFFFF) as i16 as f32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;

                let wnd = &*(ptr as *const WndState);
                let (dock_state, hidden) = {
                    let state = wnd.state.lock().expect("lock for hit test");
                    (state.dock_state, state.hidden)
                };

                match dock_state {
                    DockState::Collapsed => {
                        let action = ui::hit_test_collapsed(x, y, hidden);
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
                        let state = wnd.state.lock().expect("lock for expanded hit");
                        let action = ui::hit_test_expanded(
                            x,
                            y,
                            &state,
                            wnd.scroll_state.offset,
                            wnd.expanded_w as f32,
                            wnd.expanded_h as f32,
                            &wnd.graphics.dwrite_factory,
                        );
                        drop(state);
                        if action == ui::ExpandedAction::DragHandle {
                            let _ = ReleaseCapture();
                            let _ = SendMessageW(
                                hwnd,
                                WM_NCLBUTTONDOWN,
                                Some(WPARAM(HTCAPTION as usize)),
                                Some(LPARAM(0)),
                            );
                        }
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
                let (dock_state, hidden) = {
                    let state = wnd.state.lock().expect("lock for hit test");
                    (state.dock_state, state.hidden)
                };

                match dock_state {
                    DockState::Collapsed => {
                        let action = ui::hit_test_collapsed(x, y, hidden);
                        match action {
                            ui::CollapsedAction::Clear => {
                                let mut state = wnd.state.lock().expect("lock for clear");
                                state.clear_buffer();
                                drop(state);
                                render_current_state(hwnd, wnd);
                            }
                            ui::CollapsedAction::Capture => {
                                let start_overlay = {
                                    let mut state = wnd.state.lock().expect("lock for capture");
                                    state.arm_capture()
                                };
                                render_current_state(hwnd, wnd);
                                if start_overlay {
                                    if let Err(error) = crate::capture_overlay::start(hwnd) {
                                        eprintln!(
                                            "[b2stealth] Failed to start capture overlay: {error}"
                                        );
                                        {
                                            let mut state =
                                                wnd.state.lock().expect("lock for capture cancel");
                                            state.cancel_capture();
                                        }
                                        render_current_state(hwnd, wnd);
                                    }
                                }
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
                                wnd.scroll_state = ui::ScrollState::new();
                                resize_for_state(hwnd, wnd, wnd.expanded_w, wnd.expanded_h);
                                render_current_state(hwnd, wnd);
                            }
                            ui::CollapsedAction::ToggleVisibility => {
                                {
                                    let mut state = wnd.state.lock().expect("lock for toggle");
                                    state.toggle_hidden();
                                }
                                render_current_state(hwnd, wnd);
                            }
                            ui::CollapsedAction::DragHandle => {
                                // No action on mouse up for drag areas
                            }
                        }
                    }
                    DockState::Expanded { .. } => {
                        let state = wnd.state.lock().expect("lock for expanded hit");
                        let action = ui::hit_test_expanded(
                            x,
                            y,
                            &state,
                            wnd.scroll_state.offset,
                            wnd.expanded_w as f32,
                            wnd.expanded_h as f32,
                            &wnd.graphics.dwrite_factory,
                        );
                        drop(state);
                        match action {
                            ui::ExpandedAction::Collapse => {
                                {
                                    let mut state = wnd.state.lock().expect("lock for collapse");
                                    state.toggle_expand();
                                }
                                wnd.scroll_state = ui::ScrollState::new();
                                resize_for_state(hwnd, wnd, ui::PILL_WIDTH, ui::PILL_HEIGHT);
                                render_current_state(hwnd, wnd);
                            }
                            ui::ExpandedAction::SelectTab(tab) => {
                                {
                                    let mut state = wnd.state.lock().expect("lock for tab");
                                    state.set_tab(tab);
                                }
                                wnd.scroll_state = ui::ScrollState::new();
                                render_current_state(hwnd, wnd);
                            }
                            ui::ExpandedAction::DeleteEntry(id) => {
                                {
                                    let mut state = wnd.state.lock().expect("lock for delete");
                                    state.remove_entry(id);
                                }
                                render_current_state(hwnd, wnd);
                            }
                            ui::ExpandedAction::DeleteImageEntry(id) => {
                                {
                                    let mut state =
                                        wnd.state.lock().expect("lock for image delete");
                                    state.remove_image_entry(id);
                                }
                                render_current_state(hwnd, wnd);
                            }
                            ui::ExpandedAction::Send => {
                                let (prompt, images_base64): (String, Vec<String>) = {
                                    let mut state = wnd.state.lock().expect("lock for send");
                                    if !state.start_send() {
                                        return LRESULT(0);
                                    }
                                    state.hidden = true;
                                    let prompt = state
                                        .buffer
                                        .entries()
                                        .iter()
                                        .map(|e| e.text.clone())
                                        .collect::<Vec<_>>()
                                        .join("\n----\n");
                                    let images_base64 = state
                                        .image_buffer
                                        .entries()
                                        .iter()
                                        .map(|e| e.data_url.clone())
                                        .collect();
                                    (prompt, images_base64)
                                };
                                render_current_state(hwnd, wnd);
                                // Send on a worker thread; the result comes back
                                // as WM_APP_SEND_COMPLETE so the UI never blocks.
                                let hwnd_value = hwnd.0 as isize;
                                api::send_async(
                                    HttpApiClient::from_env(),
                                    prompt,
                                    images_base64,
                                    move |result| {
                                        let result: Result<String, String> =
                                            result.map(|r| r.text).map_err(|e| e.to_string());
                                        let raw = Box::into_raw(Box::new(result));
                                        let hwnd =
                                            HWND(hwnd_value as *mut std::ffi::c_void);
                                        unsafe {
                                            if PostMessageW(
                                                Some(hwnd),
                                                WM_APP_SEND_COMPLETE,
                                                WPARAM(0),
                                                LPARAM(raw as isize),
                                            )
                                            .is_err()
                                            {
                                                drop(Box::from_raw(raw));
                                            }
                                        }
                                    },
                                );
                            }
                            ui::ExpandedAction::ToggleVisibility => {
                                {
                                    let mut state = wnd.state.lock().expect("lock for toggle");
                                    state.toggle_hidden();
                                }
                                render_current_state(hwnd, wnd);
                            }
                            ui::ExpandedAction::DragHandle => {
                                // No action on mouse up for drag areas
                            }
                        }
                    }
                }
            }
            LRESULT(0)
        }
        WM_APP_CAPTURE_RUNNING => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
            if ptr != 0 {
                let wnd = &mut *(ptr as *mut WndState);
                {
                    let mut state = wnd.state.lock().expect("lock for capture running");
                    state.start_capture();
                }
                render_current_state(hwnd, wnd);
            }
            LRESULT(0)
        }
        WM_APP_CAPTURE_COMPLETE => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
            if ptr != 0 {
                let wnd = &mut *(ptr as *mut WndState);
                let result = if lparam.0 == 0 {
                    Err("Capture completed without a result".to_string())
                } else {
                    let boxed =
                        Box::from_raw(lparam.0 as *mut crate::capture_overlay::CaptureResult);
                    boxed.result
                };

                {
                    let mut state = wnd.state.lock().expect("lock for capture complete");
                    state.finish_capture();
                    match result {
                        Ok(data_url) => {
                            if !data_url.trim().is_empty() {
                                state.add_image(data_url);
                            }
                        }
                        Err(error) => {
                            eprintln!("[b2stealth] Capture failed: {error}");
                        }
                    }
                }
                render_current_state(hwnd, wnd);
            }
            LRESULT(0)
        }
        WM_APP_SEND_COMPLETE => {
            let result = if lparam.0 == 0 {
                Err("Send completed without a result".to_string())
            } else {
                *Box::from_raw(lparam.0 as *mut Result<String, String>)
            };
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
            if ptr != 0 {
                let wnd = &mut *(ptr as *mut WndState);
                {
                    let mut state = wnd.state.lock().expect("lock for send complete");
                    state.complete_send(result);
                    state.hidden = false;
                    state.set_tab(Tab::Response);
                    state.collapse();
                }
                wnd.scroll_state = ui::ScrollState::new();
                resize_for_state(hwnd, wnd, ui::PILL_WIDTH, ui::PILL_HEIGHT);
                render_current_state(hwnd, wnd);
            }
            LRESULT(0)
        }
        WM_APP_CAPTURE_CANCELLED => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
            if ptr != 0 {
                let wnd = &mut *(ptr as *mut WndState);
                {
                    let mut state = wnd.state.lock().expect("lock for capture cancel");
                    if state.capture_mode != CaptureMode::Idle {
                        state.cancel_capture();
                    }
                }
                render_current_state(hwnd, wnd);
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
        WM_MOUSEWHEEL => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
            if ptr != 0 {
                let wnd = &mut *(ptr as *mut WndState);
                let dock_state = {
                    let state = wnd.state.lock().expect("lock for scroll");
                    state.dock_state
                };
                if matches!(dock_state, DockState::Expanded { .. }) {
                    // HIWORD of wParam is the wheel delta (120 = one notch)
                    let delta = ((wparam.0 >> 16) & 0xFFFF) as i16;
                    let scroll_amount = -(delta as f32) / 120.0 * 40.0; // 40px per notch
                    wnd.scroll_state.scroll_by(scroll_amount);

                    // Update max scroll based on content
                    {
                        let state = wnd.state.lock().expect("lock for scroll update");
                        let content_top = ui::TAB_BAR_HEIGHT;
                        let panel_h = wnd.expanded_h as f32;
                        let panel_w = wnd.expanded_w as f32;
                        let content_bottom =
                            panel_h - ui::SEND_BUTTON_HEIGHT - ui::SEND_BUTTON_MARGIN * 2.0;
                        let visible = content_bottom - content_top;
                        let total = ui::compute_buffer_content_height(
                            &wnd.graphics.dwrite_factory,
                            state.buffer.entries(),
                            state.image_buffer.entries(),
                            panel_w,
                        );
                        wnd.scroll_state.update_max(total, visible);
                    }
                    render_current_state(hwnd, wnd);
                }
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
