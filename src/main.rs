#![windows_subsystem = "windows"]
#![allow(dead_code)]

mod api;
mod app;
mod buffer;
mod drop_target;
mod graphics;
mod tray;
mod ui;
mod window;

use std::sync::{Arc, Mutex};

use tray_icon::{MouseButton, MouseButtonState, TrayIconEvent};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::D2D1_ROUNDED_RECT;
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, ShowWindow, TranslateMessage, MSG, SW_HIDE,
    SW_SHOWNOACTIVATE,
};

fn main() {
    // OleInitialize must be called FIRST — it initializes COM in STA mode
    // and is required for OLE drag-drop (RegisterDragDrop returns E_OUTOFMEMORY without it)
    // Safety: OleInitialize(None) initializes OLE on the current thread.
    // Must be called before any OLE/COM operations.
    unsafe {
        OleInitialize(None).expect("Failed to initialize OLE");
    }

    // Create the transparent layered window
    let hwnd = window::create_window().expect("Failed to create window");

    // Create shared buffer for drag-drop
    let buffer = Arc::new(Mutex::new(buffer::BufferStore::new()));

    // Register OLE drop target for text drag-and-drop
    drop_target::register_drop_target(hwnd, buffer.clone())
        .expect("Failed to register drop target");

    // Initialize D2D graphics pipeline
    let mut gfx = graphics::Graphics::new(300, 50).expect("Failed to initialize graphics");

    // Validation draw: semi-transparent dark rounded rectangle
    gfx.render(hwnd, |target| unsafe {
        let brush = target
            .CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    r: 0.12,
                    g: 0.12,
                    b: 0.12,
                    a: 0.7,
                },
                None,
            )
            .expect("Failed to create brush");

        let rounded_rect = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: 0.0,
                top: 0.0,
                right: 300.0,
                bottom: 50.0,
            },
            radiusX: 12.0,
            radiusY: 12.0,
        };

        target.FillRoundedRectangle(&rounded_rect, &brush);
    })
    .expect("Failed to render validation draw");
    // Create system tray icon
    let _tray = tray::TrayManager::new().expect("Failed to create tray icon");

    // Message loop
    let mut dock_visible = true;
    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);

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

        OleUninitialize();
    }
}
