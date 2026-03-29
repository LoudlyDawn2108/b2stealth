#![windows_subsystem = "windows"]
#![allow(dead_code)]

mod window;
mod graphics;
mod drop_target;
mod tray;
mod app;
mod ui;
mod buffer;
mod api;

use windows::Win32::System::Ole::OleInitialize;

fn main() {
    // OleInitialize must be called FIRST — it initializes COM in STA mode
    // and is required for OLE drag-drop (RegisterDragDrop returns E_OUTOFMEMORY without it)
    // Safety: OleInitialize(None) initializes OLE on the current thread.
    // Must be called before any OLE/COM operations.
    unsafe {
        OleInitialize(None).expect("Failed to initialize OLE");
    }

    eprintln!("B2Stealth starting");
}
