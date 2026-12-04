#![windows_subsystem = "windows"]
#![allow(dead_code)]

mod api;
mod app;
mod buffer;
#[cfg(windows)]
mod capture_overlay;
#[cfg(windows)]
mod drop_target;
#[cfg(windows)]
mod graphics;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod system_colors;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod window;

#[cfg(windows)]
use std::sync::{Arc, Mutex};

#[cfg(windows)]
use tray_icon::{MouseButton, MouseButtonState, TrayIconEvent};
#[cfg(windows)]
use windows::Win32::Foundation::{LPARAM, WPARAM};
#[cfg(windows)]
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, PostMessageW, ShowWindow, TranslateMessage, MSG, SW_HIDE,
    SW_SHOWNOACTIVATE,
};

#[cfg(windows)]
fn main() {
    // Wrap everything in catch_unwind so panics don't leave orphan resources
    let result = std::panic::catch_unwind(run);
    if let Err(e) = result {
        let msg = if let Some(s) = e.downcast_ref::<&str>() {
            s.to_string()
        } else if let Some(s) = e.downcast_ref::<String>() {
            s.clone()
        } else {
            "unknown panic".to_string()
        };
        eprintln!("[b2stealth] Fatal panic: {msg}");
    }
}

#[cfg(target_os = "linux")]
fn main() {
    linux::run();
}

#[cfg(windows)]
fn run() {
    // Safety: OleInitialize(None) initializes OLE on the current thread (STA mode).
    // Must be called before any OLE/COM operations.
    unsafe {
        OleInitialize(None).expect("Failed to initialize OLE");
    }

    let highlight_color_guard = match system_colors::HighlightColorGuard::apply() {
        Ok(guard) => Some(guard),
        Err(error) => {
            eprintln!("[b2stealth] Warning: Failed to apply highlight colors: {error}");
            None
        }
    };

    // Create the transparent layered window
    let hwnd = window::create_window().expect("Failed to create window");

    // Create shared app state
    let app_state = Arc::new(Mutex::new(app::AppState::new()));

    // Create shared buffer reference (backed by AppState's buffer via Arc<Mutex<AppState>>)
    let buffer = Arc::new(Mutex::new(buffer::BufferStore::new()));

    // Register OLE drop target for text drag-and-drop
    drop_target::register_drop_target(hwnd, buffer.clone())
        .expect("Failed to register drop target");

    // Initialize D2D graphics pipeline
    let gfx = graphics::Graphics::new(ui::PILL_WIDTH, ui::PILL_HEIGHT)
        .expect("Failed to initialize graphics");

    // Set up WndState and store pointer in window's user data
    let mut wnd_state = window::WndState {
        state: app_state.clone(),
        graphics: gfx,
        scroll_state: ui::ScrollState::new(),
        expanded_w: ui::PANEL_WIDTH,
        expanded_h: ui::PANEL_HEIGHT,
    };

    // Safety: wnd_state lives on the stack until after the message loop exits,
    // which is the entire lifetime of the window. The pointer is valid for that duration.
    unsafe {
        window::set_wnd_state(hwnd, &mut wnd_state as *mut window::WndState);
    }

    // Initial render of the collapsed pill
    {
        let state = app_state.lock().expect("lock for initial render");
        let dwrite = wnd_state.graphics.dwrite_factory.clone();
        // Safety: D2D render calls on main thread, single-threaded rendering.
        let _ = wnd_state.graphics.render(hwnd, |rt| unsafe {
            ui::draw_collapsed(rt, &dwrite, &state);
        });
    }

    // Create system tray icon (non-fatal if it fails)
    let _tray = match tray::TrayManager::new() {
        Ok(t) => Some(t),
        Err(e) => {
            eprintln!("[b2stealth] Warning: Failed to create tray icon: {e}");
            None
        }
    };

    // Synchronize drop-target buffer with app state:
    // When the drop target adds text, it goes into the separate BufferStore.
    // We need to sync this into AppState and trigger a re-render.
    // The drop target will post WM_APP_RERENDER after adding text.
    // We handle the sync in the message loop.
    let drop_buffer = buffer;

    // Message loop
    let mut dock_visible = true;
    // Safety: Win32 message loop. All calls are on the main STA thread.
    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);

            // Sync drop buffer → app state (check if drop buffer has new entries)
            {
                let mut drop_buf = drop_buffer.lock().expect("lock drop buffer");
                if !drop_buf.is_empty() {
                    let mut state = app_state.lock().expect("lock app state for sync");
                    // Move all entries from drop buffer to app state
                    let entries: Vec<String> =
                        drop_buf.entries().iter().map(|e| e.text.clone()).collect();
                    drop_buf.clear();
                    drop(drop_buf);
                    for text in entries {
                        state.add_text(text);
                    }
                    drop(state);
                    // Trigger re-render
                    let _ = PostMessageW(Some(hwnd), window::WM_APP_RERENDER, WPARAM(0), LPARAM(0));
                }
            }

            // Check for tray icon events after dispatching messages
            if let Ok(TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }) = TrayIconEvent::receiver().try_recv()
            {
                dock_visible = !dock_visible;
                if dock_visible {
                    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                } else {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
            }
        }

        // Clear the user data pointer before wnd_state goes out of scope
        window::set_wnd_state(hwnd, std::ptr::null_mut());

        drop(highlight_color_guard);
        OleUninitialize();
    }
}
