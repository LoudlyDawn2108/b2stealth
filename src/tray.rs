// System tray icon management

use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

pub struct TrayManager {
    // The TrayIcon is cleaned up automatically when dropped
    _tray_icon: TrayIcon,
}

impl TrayManager {
    /// Create a new TrayManager with a simple colored icon and tooltip.
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        // Create a simple 16x16 teal/cyan colored square icon
        let width = 16u32;
        let height = 16u32;
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);

        for _ in 0..(width * height) {
            rgba.push(0); // R
            rgba.push(180); // G
            rgba.push(216); // B
            rgba.push(255); // A (fully opaque)
        }

        let icon = Icon::from_rgba(rgba, width, height)?;

        let tray_icon = TrayIconBuilder::new()
            .with_tooltip("B2Stealth")
            .with_icon(icon)
            .build()?;

        Ok(Self {
            _tray_icon: tray_icon,
        })
    }
}
