use windows::Win32::Foundation::COLORREF;
use windows::Win32::Graphics::Gdi::{
    GetSysColor, SetSysColors, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT,
};

const COLOR_ELEMENTS: [i32; 2] = [COLOR_HIGHLIGHT.0, COLOR_HIGHLIGHTTEXT.0];
const APP_HIGHLIGHT_COLOR: COLORREF = rgb(255, 255, 255);
const APP_HIGHLIGHT_TEXT_COLOR: COLORREF = rgb(128, 128, 128);

pub struct HighlightColorGuard {
    original: [COLORREF; 2],
    applied: [COLORREF; 2],
}

impl HighlightColorGuard {
    pub fn apply() -> windows::core::Result<Self> {
        let original = current_highlight_colors();
        let applied = [APP_HIGHLIGHT_COLOR, APP_HIGHLIGHT_TEXT_COLOR];
        if let Err(error) = set_highlight_colors(applied) {
            let _ = set_highlight_colors(original);
            return Err(error);
        }
        Ok(Self { original, applied })
    }
}

impl Drop for HighlightColorGuard {
    fn drop(&mut self) {
        if should_restore(current_highlight_colors(), self.applied) {
            let _ = set_highlight_colors(self.original);
        }
    }
}

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}

fn current_highlight_colors() -> [COLORREF; 2] {
    unsafe {
        [
            COLORREF(GetSysColor(COLOR_HIGHLIGHT)),
            COLORREF(GetSysColor(COLOR_HIGHLIGHTTEXT)),
        ]
    }
}

fn set_highlight_colors(colors: [COLORREF; 2]) -> windows::core::Result<()> {
    unsafe {
        SetSysColors(
            COLOR_ELEMENTS.len() as i32,
            COLOR_ELEMENTS.as_ptr(),
            colors.as_ptr(),
        )
    }
}

fn should_restore(current: [COLORREF; 2], applied: [COLORREF; 2]) -> bool {
    current == applied
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rgb_packs_colorref_as_bgr() {
        assert_eq!(rgb(0x11, 0x22, 0x33), COLORREF(0x00332211));
    }

    #[test]
    fn test_should_restore_when_pair_matches_applied() {
        let colors = [rgb(1, 2, 3), rgb(4, 5, 6)];
        assert!(should_restore(colors, colors));
    }

    #[test]
    fn test_should_not_restore_when_any_color_changed() {
        let applied = [rgb(1, 2, 3), rgb(4, 5, 6)];
        let current = [rgb(1, 2, 3), rgb(7, 8, 9)];
        assert!(!should_restore(current, applied));
    }
}
