// UI layout and drawing

use crate::app::{AppState, DockState, SendState, Tab};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DCRenderTarget, ID2D1Factory, ID2D1StrokeStyle, D2D1_CAP_STYLE_FLAT, D2D1_DASH_STYLE_DASH,
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_LINE_JOIN_MITER, D2D1_ROUNDED_RECT,
    D2D1_STROKE_STYLE_PROPERTIES,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteTextFormat, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_METRICS,
    DWRITE_WORD_WRAPPING_WRAP,
};

// ── Layout constants (collapsed pill: controls + 4px gaps) ─────────────────

pub const PILL_WIDTH: i32 = 272;
pub const PILL_HEIGHT: i32 = 50;
pub const PILL_CORNER_RADIUS: f32 = 12.0;
pub const PILL_PADDING: f32 = 4.0;
pub const ICON_SIZE: f32 = 20.0;
pub const BUTTON_SIZE: f32 = 24.0;
pub const TOGGLE_BUTTON_SIZE: f32 = 32.0;
pub const BADGE_RADIUS: f32 = 10.0;
pub const ELEMENT_GAP: f32 = 4.0;

// ── Colors (light-background stealth: barely visible on white) ──────────────

pub const BG_COLOR: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0.92,
    g: 0.92,
    b: 0.92,
    a: 0.035,
};
pub const TEXT_COLOR: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0.55,
    g: 0.55,
    b: 0.55,
    a: 0.13,
};
pub const ACCENT_COLOR: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0.6,
    g: 0.6,
    b: 0.6,
    a: 0.09,
};
pub const DROP_ZONE_BORDER: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0.6,
    g: 0.6,
    b: 0.6,
    a: 0.08,
};
pub const _BUTTON_HOVER_COLOR: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0.5,
    g: 0.5,
    b: 0.5,
    a: 0.05,
};

/// Two dots sitting on the rounded top corners of the visibility toggle's and
/// the Send button's borders, a little darker than the border, so both can
/// still be found when the rest of the dock is barely visible.
const CORNER_DOT_COLOR: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0.5,
    g: 0.5,
    b: 0.5,
    a: 0.18,
};
const CORNER_DOT_RADIUS: f32 = 1.5;

// Drop zone border becomes slightly brighter when buffer has entries
const DROP_ZONE_ACTIVE_BORDER: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0.6,
    g: 0.6,
    b: 0.6,
    a: 0.10,
};

// ── Layout constants (expanded panel: default 500×300, resizable) ──────────────────

pub const PANEL_WIDTH: i32 = 500;
pub const PANEL_HEIGHT: i32 = 300;
pub const MIN_PANEL_WIDTH: i32 = 350;
pub const MIN_PANEL_HEIGHT: i32 = 300;
pub const RESIZE_BORDER: f32 = 6.0;
pub const TAB_BAR_HEIGHT: f32 = 40.0;
pub const TAB_WIDTH: f32 = 100.0;
pub const TAB_UNDERLINE_HEIGHT: f32 = 3.0;
pub const MIN_ENTRY_HEIGHT: f32 = 36.0;
pub const ENTRY_VPAD: f32 = 10.0;
pub const ENTRY_PADDING: f32 = 12.0;
pub const SEND_BUTTON_HEIGHT: f32 = 44.0;
pub const SEND_BUTTON_MARGIN: f32 = 12.0;
pub const SCROLL_BAR_WIDTH: f32 = 6.0;
pub const COLLAPSE_BUTTON_SIZE: f32 = 28.0;

// Dim text color for placeholders
const DIM_TEXT_COLOR: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0.65,
    g: 0.65,
    b: 0.65,
    a: 0.09,
};

// Disabled button color
const DISABLED_COLOR: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0.7,
    g: 0.7,
    b: 0.7,
    a: 0.06,
};

// Entry card background
const ENTRY_BG_COLOR: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0.88,
    g: 0.88,
    b: 0.88,
    a: 0.04,
};

// Tab separator line
const TAB_SEPARATOR_COLOR: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0.7,
    g: 0.7,
    b: 0.7,
    a: 0.07,
};

// ── Hit test result ────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CollapsedAction {
    Capture,
    Clear,
    Quit,
    Expand,
    ToggleVisibility,
    DragHandle,
}

// ── Pill element positions (computed once, reused for drawing and hit-test) ──

struct PillLayout {
    // Toggle visibility button
    toggle_rect: D2D_RECT_F,
    // Capture button
    capture_rect: D2D_RECT_F,
    // Drop zone (dashed border rectangle)
    drop_zone_rect: D2D_RECT_F,
    // Text and image badge circle centers + radius
    text_badge_center_x: f32,
    image_badge_center_x: f32,
    badge_center_y: f32,
    // Clear button
    clear_rect: D2D_RECT_F,
    // Quit button
    quit_rect: D2D_RECT_F,
    // Expand button
    expand_rect: D2D_RECT_F,
}

fn compute_pill_layout() -> PillLayout {
    let pill_w = PILL_WIDTH as f32;
    let pill_h = PILL_HEIGHT as f32;
    let cy = pill_h / 2.0; // vertical center

    // Left-to-right layout:
    // [4px pad] [Capture] [4px] [Drop Zone] [4px] [Text Badge] [4px] [Image Badge] [4px] [Clear] [4px] [Quit] [4px] [Expand] [4px] [Toggle] [4px pad]
    let mut x = PILL_PADDING;

    // Toggle visibility button (rightmost, fixed distance from right edge)
    let toggle_rect = D2D_RECT_F {
        left: pill_w - PILL_PADDING - TOGGLE_BUTTON_SIZE,
        top: cy - TOGGLE_BUTTON_SIZE / 2.0,
        right: pill_w - PILL_PADDING,
        bottom: cy + TOGGLE_BUTTON_SIZE / 2.0,
    };

    let capture_rect = D2D_RECT_F {
        left: x,
        top: cy - BUTTON_SIZE / 2.0,
        right: x + BUTTON_SIZE,
        bottom: cy + BUTTON_SIZE / 2.0,
    };
    x += BUTTON_SIZE + ELEMENT_GAP;

    // Drop zone: 2:1 rectangle
    let drop_zone_h = 34.0;
    let drop_zone_w = drop_zone_h * 2.0;
    let drop_zone_rect = D2D_RECT_F {
        left: x,
        top: cy - drop_zone_h / 2.0,
        right: x + drop_zone_w,
        bottom: cy + drop_zone_h / 2.0,
    };
    x += drop_zone_w + ELEMENT_GAP;

    // Text badge
    let text_badge_center_x = x + BADGE_RADIUS;
    let badge_center_y = cy;
    x += BADGE_RADIUS * 2.0 + ELEMENT_GAP;

    // Image badge
    let image_badge_center_x = x + BADGE_RADIUS;
    x += BADGE_RADIUS * 2.0 + ELEMENT_GAP;

    // Clear button
    let clear_rect = D2D_RECT_F {
        left: x,
        top: cy - BUTTON_SIZE / 2.0,
        right: x + BUTTON_SIZE,
        bottom: cy + BUTTON_SIZE / 2.0,
    };
    x += BUTTON_SIZE + ELEMENT_GAP;

    // Quit button
    let quit_rect = D2D_RECT_F {
        left: x,
        top: cy - BUTTON_SIZE / 2.0,
        right: x + BUTTON_SIZE,
        bottom: cy + BUTTON_SIZE / 2.0,
    };
    x += BUTTON_SIZE + ELEMENT_GAP;

    // Expand button
    let expand_rect = D2D_RECT_F {
        left: x,
        top: cy - BUTTON_SIZE / 2.0,
        right: x + BUTTON_SIZE,
        bottom: cy + BUTTON_SIZE / 2.0,
    };

    PillLayout {
        toggle_rect,
        capture_rect,
        drop_zone_rect,
        text_badge_center_x,
        image_badge_center_x,
        badge_center_y,
        clear_rect,
        quit_rect,
        expand_rect,
    }
}

/// Create a DirectWrite text format.
///
/// # Safety
/// Calls DirectWrite COM methods.
unsafe fn create_text_format(
    dwrite: &IDWriteFactory,
    size: f32,
    bold: bool,
) -> windows::core::Result<IDWriteTextFormat> {
    let weight = if bold {
        DWRITE_FONT_WEIGHT_BOLD
    } else {
        DWRITE_FONT_WEIGHT_NORMAL
    };
    let format = dwrite.CreateTextFormat(
        windows::core::w!("Segoe UI"),
        None,
        weight,
        DWRITE_FONT_STYLE_NORMAL,
        DWRITE_FONT_STRETCH_NORMAL,
        size,
        windows::core::w!("en-US"),
    )?;
    format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
    format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
    Ok(format)
}

/// Draw a dot on each top corner of the border of `rect`, which is rounded
/// with `corner_radius`: the dot is centred on the middle of the corner arc.
///
/// # Safety
/// Calls D2D COM methods on the render target.
unsafe fn draw_corner_dots(rt: &ID2D1DCRenderTarget, rect: &D2D_RECT_F, corner_radius: f32) {
    let brush = rt
        .CreateSolidColorBrush(&CORNER_DOT_COLOR, None)
        .expect("corner dot brush");
    let inset = corner_radius * (1.0 - std::f32::consts::FRAC_1_SQRT_2);
    let y = rect.top + inset;
    for x in [rect.left + inset, rect.right - inset] {
        let dot = D2D1_ELLIPSE {
            point: windows_numerics::Vector2 { X: x, Y: y },
            radiusX: CORNER_DOT_RADIUS,
            radiusY: CORNER_DOT_RADIUS,
        };
        rt.FillEllipse(&dot, &brush);
    }
}

/// Create a dashed stroke style for the drop zone border.
///
/// # Safety
/// Calls D2D COM methods.
unsafe fn create_dash_style(factory: &ID2D1Factory) -> windows::core::Result<ID2D1StrokeStyle> {
    let props = D2D1_STROKE_STYLE_PROPERTIES {
        dashStyle: D2D1_DASH_STYLE_DASH,
        startCap: D2D1_CAP_STYLE_FLAT,
        endCap: D2D1_CAP_STYLE_FLAT,
        dashCap: D2D1_CAP_STYLE_FLAT,
        lineJoin: D2D1_LINE_JOIN_MITER,
        miterLimit: 10.0,
        dashOffset: 0.0,
    };
    factory.CreateStrokeStyle(&props, None)
}

/// Draw the collapsed pill UI.
///
/// # Safety
/// Calls D2D and DirectWrite COM methods on the render target.
pub unsafe fn draw_collapsed(rt: &ID2D1DCRenderTarget, dwrite: &IDWriteFactory, state: &AppState) {
    let layout = compute_pill_layout();

    // ── Brushes (always needed for toggle button) ──────────────────────────

    let text_brush = rt
        .CreateSolidColorBrush(&TEXT_COLOR, None)
        .expect("text brush");
    let button_fmt = create_text_format(dwrite, 14.0, false).expect("button format");

    let toggle_border_brush = rt
        .CreateSolidColorBrush(
            &D2D1_COLOR_F {
                r: 0.6,
                g: 0.6,
                b: 0.6,
                a: 0.08,
            },
            None,
        )
        .expect("toggle border brush");
    let toggle_fill_brush = rt
        .CreateSolidColorBrush(
            &D2D1_COLOR_F {
                r: 0.7,
                g: 0.7,
                b: 0.7,
                a: 0.01,
            },
            None,
        )
        .expect("toggle fill brush");
    let toggle_rounded = D2D1_ROUNDED_RECT {
        rect: layout.toggle_rect,
        radiusX: 4.0,
        radiusY: 4.0,
    };
    rt.DrawRoundedRectangle(&toggle_rounded, &toggle_border_brush, 1.0, None);
    rt.FillRoundedRectangle(&toggle_rounded, &toggle_fill_brush);
    draw_corner_dots(rt, &toggle_rounded.rect, toggle_rounded.radiusX);

    // ── Drop zone (always visible, even when hidden) ────────────────────────

    let has_items = state.has_buffered_items();
    let drop_border_color = if has_items {
        DROP_ZONE_ACTIVE_BORDER
    } else {
        DROP_ZONE_BORDER
    };
    let drop_border_brush = rt
        .CreateSolidColorBrush(&drop_border_color, None)
        .expect("drop border brush");

    // Safety: Calls D2D factory COM method to create stroke style.
    let factory: ID2D1Factory = rt.GetFactory().expect("factory");
    let dash_style = create_dash_style(&factory).expect("dash style");

    let dz_rounded = D2D1_ROUNDED_RECT {
        rect: layout.drop_zone_rect,
        radiusX: 6.0,
        radiusY: 6.0,
    };
    rt.DrawRoundedRectangle(&dz_rounded, &drop_border_brush, 1.5, Some(&dash_style));

    // Fill with near-invisible brush so the drop zone registers drag hits even when hidden
    let dz_fill_brush = rt
        .CreateSolidColorBrush(
            &D2D1_COLOR_F {
                r: 0.5,
                g: 0.5,
                b: 0.5,
                a: 0.01,
            },
            None,
        )
        .expect("dz fill brush");
    rt.FillRoundedRectangle(&dz_rounded, &dz_fill_brush);

    // ── Capture button (available beside the drop zone, including hidden mode) ──

    let capture_border_brush = rt
        .CreateSolidColorBrush(&DROP_ZONE_BORDER, None)
        .expect("capture border brush");
    let capture_fill_brush = rt
        .CreateSolidColorBrush(
            &D2D1_COLOR_F {
                r: 0.18,
                g: 0.50,
                b: 0.62,
                a: 0.008,
            },
            None,
        )
        .expect("capture fill brush");
    let capture_rounded = D2D1_ROUNDED_RECT {
        rect: layout.capture_rect,
        radiusX: 4.0,
        radiusY: 4.0,
    };
    rt.FillRoundedRectangle(&capture_rounded, &capture_fill_brush);
    rt.DrawRoundedRectangle(&capture_rounded, &capture_border_brush, 1.0, None);

    // ── When hidden, skip all other elements ────────────────────────────────
    if state.hidden {
        return;
    }

    // ── Remaining brushes ──────────────────────────────────────────────────

    let bg_brush = rt.CreateSolidColorBrush(&BG_COLOR, None).expect("bg brush");
    let pill_w = PILL_WIDTH as f32;
    let pill_h = PILL_HEIGHT as f32;
    let bg_rounded = D2D1_ROUNDED_RECT {
        rect: D2D_RECT_F {
            left: 0.0,
            top: 0.0,
            right: pill_w,
            bottom: pill_h,
        },
        radiusX: PILL_CORNER_RADIUS,
        radiusY: PILL_CORNER_RADIUS,
    };
    rt.FillRoundedRectangle(&bg_rounded, &bg_brush);
    let accent_brush = rt
        .CreateSolidColorBrush(&ACCENT_COLOR, None)
        .expect("accent brush");

    let badge_fmt = create_text_format(dwrite, 8.0, true).expect("badge format");

    // ── Badges (only visible when count > 0) ────────────────────────────────

    let badge_text_brush = rt
        .CreateSolidColorBrush(
            &D2D1_COLOR_F {
                r: 0.5,
                g: 0.5,
                b: 0.5,
                a: 0.15,
            },
            None,
        )
        .expect("badge text brush");

    if state.buffer.len() > 0 {
        let count_str = state.buffer.len().to_string();
        let count_text: Vec<u16> = count_str.encode_utf16().collect();
        let badge_rect = D2D_RECT_F {
            left: layout.text_badge_center_x - BADGE_RADIUS,
            top: layout.badge_center_y - BADGE_RADIUS,
            right: layout.text_badge_center_x + BADGE_RADIUS,
            bottom: layout.badge_center_y + BADGE_RADIUS,
        };
        rt.DrawText(
            &count_text,
            &badge_fmt,
            &badge_rect,
            &badge_text_brush,
            D2D1_DRAW_TEXT_OPTIONS_NONE,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }
    if state.image_count() > 0 {
        let count = state.image_count();
        let count_str = count.to_string();
        let count_text: Vec<u16> = count_str.encode_utf16().collect();
        let badge_rect = D2D_RECT_F {
            left: layout.image_badge_center_x - BADGE_RADIUS,
            top: layout.badge_center_y - BADGE_RADIUS,
            right: layout.image_badge_center_x + BADGE_RADIUS,
            bottom: layout.badge_center_y + BADGE_RADIUS,
        };
        rt.DrawText(
            &count_text,
            &badge_fmt,
            &badge_rect,
            &badge_text_brush,
            D2D1_DRAW_TEXT_OPTIONS_NONE,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }

    // ── Clear button (×) ────────────────────────────────────────────────────

    let clear_text: Vec<u16> = "\u{00D7}".encode_utf16().collect(); // × (multiplication sign)
    rt.DrawText(
        &clear_text,
        &button_fmt,
        &layout.clear_rect,
        &text_brush,
        D2D1_DRAW_TEXT_OPTIONS_NONE,
        DWRITE_MEASURING_MODE_NATURAL,
    );

    // ── Quit button (power icon: circle with vertical line) ─────────────────

    let quit_cx = (layout.quit_rect.left + layout.quit_rect.right) / 2.0;
    let quit_cy = (layout.quit_rect.top + layout.quit_rect.bottom) / 2.0;
    let quit_r = 7.0;
    let quit_ellipse = D2D1_ELLIPSE {
        point: windows_numerics::Vector2 {
            X: quit_cx,
            Y: quit_cy + 1.0,
        },
        radiusX: quit_r,
        radiusY: quit_r,
    };
    let dim_brush = rt
        .CreateSolidColorBrush(
            &D2D1_COLOR_F {
                r: 0.6,
                g: 0.6,
                b: 0.6,
                a: 0.10,
            },
            None,
        )
        .expect("dim brush");
    rt.DrawEllipse(&quit_ellipse, &dim_brush, 1.5, None);
    // Vertical line at top of circle (power symbol)
    rt.DrawLine(
        windows_numerics::Vector2 {
            X: quit_cx,
            Y: quit_cy - quit_r + 1.0,
        },
        windows_numerics::Vector2 {
            X: quit_cx,
            Y: quit_cy - 2.0,
        },
        &dim_brush,
        1.5,
        None,
    );

    // ── Expand button (▶) ───────────────────────────────────────────────────

    let expand_text: Vec<u16> = "\u{25B6}".encode_utf16().collect(); // ▶
    rt.DrawText(
        &expand_text,
        &button_fmt,
        &layout.expand_rect,
        &accent_brush,
        D2D1_DRAW_TEXT_OPTIONS_NONE,
        DWRITE_MEASURING_MODE_NATURAL,
    );
}

/// Hit test for the collapsed pill. Returns the action for the click position.
pub fn hit_test_collapsed(x: f32, y: f32, hidden: bool) -> CollapsedAction {
    let layout = compute_pill_layout();

    // Toggle button is always active
    if point_in_rect(x, y, &layout.toggle_rect) {
        return CollapsedAction::ToggleVisibility;
    }

    if point_in_rect(x, y, &layout.capture_rect) {
        return CollapsedAction::Capture;
    }

    // When hidden, only toggle, capture, and drag are available
    if hidden {
        return CollapsedAction::DragHandle;
    }
    if point_in_rect(x, y, &layout.clear_rect) {
        return CollapsedAction::Clear;
    }
    if point_in_rect(x, y, &layout.quit_rect) {
        return CollapsedAction::Quit;
    }
    if point_in_rect(x, y, &layout.expand_rect) {
        return CollapsedAction::Expand;
    }

    // Default: drag handle
    CollapsedAction::DragHandle
}

fn point_in_rect(x: f32, y: f32, rect: &D2D_RECT_F) -> bool {
    x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom
}

// ── Scroll state ──────────────────────────────────────────────────────────────

pub struct ScrollState {
    pub offset: f32,
    pub max_offset: f32,
}

impl ScrollState {
    pub fn new() -> Self {
        Self {
            offset: 0.0,
            max_offset: 0.0,
        }
    }

    /// Scroll by delta (positive = scroll down). Clamps to [0, max_offset].
    pub fn scroll_by(&mut self, delta: f32) {
        self.offset = (self.offset + delta).clamp(0.0, self.max_offset);
    }

    /// Recompute max_offset given total content height and visible area height.
    pub fn update_max(&mut self, total_content: f32, visible_area: f32) {
        self.max_offset = (total_content - visible_area).max(0.0);
        // Clamp current offset if content shrank
        self.offset = self.offset.clamp(0.0, self.max_offset);
    }
}

// ── Expanded panel hit test result ─────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExpandedAction {
    SelectTab(Tab),
    DeleteEntry(usize), // entry ID
    DeleteImageEntry(usize),
    Send,
    Collapse,
    ToggleVisibility,
    DragHandle,
}

// ── Expanded panel layout helpers ──────────────────────────────────────────────

/// Create a DirectWrite text format with left alignment.
///
/// # Safety
/// Calls DirectWrite COM methods.
unsafe fn create_left_text_format(
    dwrite: &IDWriteFactory,
    size: f32,
    bold: bool,
) -> windows::core::Result<IDWriteTextFormat> {
    let weight = if bold {
        DWRITE_FONT_WEIGHT_BOLD
    } else {
        DWRITE_FONT_WEIGHT_NORMAL
    };
    let format = dwrite.CreateTextFormat(
        windows::core::w!("Segoe UI"),
        None,
        weight,
        DWRITE_FONT_STYLE_NORMAL,
        DWRITE_FONT_STRETCH_NORMAL,
        size,
        windows::core::w!("en-US"),
    )?;
    format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)?;
    format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
    Ok(format)
}

/// Create a DirectWrite text format with left alignment and top paragraph alignment,
/// with word wrapping enabled.
///
/// # Safety
/// Calls DirectWrite COM methods.
unsafe fn create_wrap_text_format(
    dwrite: &IDWriteFactory,
    size: f32,
) -> windows::core::Result<IDWriteTextFormat> {
    let format = dwrite.CreateTextFormat(
        windows::core::w!("Segoe UI"),
        None,
        DWRITE_FONT_WEIGHT_NORMAL,
        DWRITE_FONT_STYLE_NORMAL,
        DWRITE_FONT_STRETCH_NORMAL,
        size,
        windows::core::w!("en-US"),
    )?;
    format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)?;
    format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?;
    format.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
    Ok(format)
}

/// Measure the height a wrapped text entry needs at the given width.
///
/// # Safety
/// Calls DirectWrite COM methods.
unsafe fn measure_entry_height(
    dwrite: &IDWriteFactory,
    text: &str,
    available_width: f32,
    font_size: f32,
) -> f32 {
    let text_u16: Vec<u16> = text.encode_utf16().collect();
    let fmt = match create_wrap_text_format(dwrite, font_size) {
        Ok(f) => f,
        Err(_) => return MIN_ENTRY_HEIGHT,
    };
    let layout = match dwrite.CreateTextLayout(&text_u16, &fmt, available_width, 100000.0) {
        Ok(l) => l,
        Err(_) => return MIN_ENTRY_HEIGHT,
    };
    let mut metrics = DWRITE_TEXT_METRICS::default();
    if layout.GetMetrics(&mut metrics).is_err() {
        return MIN_ENTRY_HEIGHT;
    }
    let text_h = metrics.height;
    (text_h + ENTRY_VPAD * 2.0).max(MIN_ENTRY_HEIGHT)
}

/// Compute total content height for all buffer entries (for scroll calculation).
///
/// # Safety
/// Calls DirectWrite COM methods.
pub unsafe fn compute_buffer_content_height(
    dwrite: &IDWriteFactory,
    entries: &[crate::buffer::BufferEntry],
    image_entries: &[crate::buffer::ImageBufferEntry],
    panel_w: f32,
) -> f32 {
    let entry_gap = 4.0_f32;
    let text_width = panel_w - ENTRY_PADDING * 4.0 - BUTTON_SIZE;
    let mut total = ENTRY_PADDING;
    for entry in entries {
        let h = measure_entry_height(dwrite, &entry.text, text_width, 12.0);
        total += h + entry_gap;
    }
    total += image_entries.len() as f32 * (MIN_ENTRY_HEIGHT + entry_gap);
    total
}

/// Compute the toggle button rect for the expanded panel.
/// Positioned in the tab bar, at the right side (same offset from right edge as collapsed pill).
fn expanded_toggle_rect(panel_w: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: panel_w - PILL_PADDING - TOGGLE_BUTTON_SIZE,
        top: (TAB_BAR_HEIGHT - TOGGLE_BUTTON_SIZE) / 2.0,
        right: panel_w - PILL_PADDING,
        bottom: (TAB_BAR_HEIGHT + TOGGLE_BUTTON_SIZE) / 2.0,
    }
}
/// Draw the expanded panel UI.
///
/// # Safety
/// Calls D2D and DirectWrite COM methods on the render target.
pub unsafe fn draw_expanded(
    rt: &ID2D1DCRenderTarget,
    dwrite: &IDWriteFactory,
    state: &AppState,
    scroll_offset: f32,
    panel_w: f32,
    panel_h: f32,
) {
    // ── Toggle visibility button (•) — always drawn ─────────────────────────────

    let text_brush = rt
        .CreateSolidColorBrush(&TEXT_COLOR, None)
        .expect("text brush");
    let button_fmt = create_text_format(dwrite, 14.0, false).expect("button format");

    let toggle_rect = expanded_toggle_rect(panel_w);

    let toggle_border_brush = rt
        .CreateSolidColorBrush(
            &D2D1_COLOR_F {
                r: 0.6,
                g: 0.6,
                b: 0.6,
                a: 0.08,
            },
            None,
        )
        .expect("toggle border brush");
    let toggle_fill_brush = rt
        .CreateSolidColorBrush(
            &D2D1_COLOR_F {
                r: 0.7,
                g: 0.7,
                b: 0.7,
                a: 0.01,
            },
            None,
        )
        .expect("toggle fill brush");
    let toggle_rounded = D2D1_ROUNDED_RECT {
        rect: toggle_rect,
        radiusX: 4.0,
        radiusY: 4.0,
    };
    rt.DrawRoundedRectangle(&toggle_rounded, &toggle_border_brush, 1.0, None);
    rt.FillRoundedRectangle(&toggle_rounded, &toggle_fill_brush);
    draw_corner_dots(rt, &toggle_rounded.rect, toggle_rounded.radiusX);

    // ── When hidden, skip all other elements ────────────────────────────────
    if state.hidden {
        return;
    }

    // ── Remaining brushes ──────────────────────────────────────────────────

    let bg_brush = rt.CreateSolidColorBrush(&BG_COLOR, None).expect("bg brush");
    let accent_brush = rt
        .CreateSolidColorBrush(&ACCENT_COLOR, None)
        .expect("accent brush");
    let dim_brush = rt
        .CreateSolidColorBrush(&DIM_TEXT_COLOR, None)
        .expect("dim brush");
    let _disabled_brush = rt
        .CreateSolidColorBrush(&DISABLED_COLOR, None)
        .expect("disabled brush");
    let entry_bg_brush = rt
        .CreateSolidColorBrush(&ENTRY_BG_COLOR, None)
        .expect("entry bg brush");

    // ── Text formats ────────────────────────────────────────────────────────

    let tab_fmt = create_text_format(dwrite, 13.0, false).expect("tab format");
    let entry_fmt = create_wrap_text_format(dwrite, 12.0).expect("entry format");
    let send_fmt = create_text_format(dwrite, 13.0, true).expect("send format");
    let placeholder_fmt = create_text_format(dwrite, 13.0, false).expect("placeholder format");
    let response_fmt = create_wrap_text_format(dwrite, 12.0).expect("response format");

    let active_tab = match state.dock_state {
        DockState::Expanded { active_tab } => active_tab,
        _ => Tab::Buffer,
    };

    // ── Background ───────────────────────────────────────────────────────────

    let bg_rounded = D2D1_ROUNDED_RECT {
        rect: D2D_RECT_F {
            left: 0.0,
            top: 0.0,
            right: panel_w,
            bottom: panel_h,
        },
        radiusX: PILL_CORNER_RADIUS,
        radiusY: PILL_CORNER_RADIUS,
    };
    rt.FillRoundedRectangle(&bg_rounded, &bg_brush);

    // ── Tab bar ──────────────────────────────────────────────────────────────

    // Buffer tab
    let buffer_tab_rect = D2D_RECT_F {
        left: ENTRY_PADDING,
        top: 0.0,
        right: ENTRY_PADDING + TAB_WIDTH,
        bottom: TAB_BAR_HEIGHT,
    };
    let buffer_tab_brush = if active_tab == Tab::Buffer {
        &text_brush
    } else {
        &dim_brush
    };
    let buffer_tab_format = &tab_fmt;
    let buffer_text: Vec<u16> = "Buffer".encode_utf16().collect();
    rt.DrawText(
        &buffer_text,
        buffer_tab_format,
        &buffer_tab_rect,
        buffer_tab_brush,
        D2D1_DRAW_TEXT_OPTIONS_NONE,
        DWRITE_MEASURING_MODE_NATURAL,
    );

    // Active underline for Buffer tab

    // Response tab
    let response_tab_rect = D2D_RECT_F {
        left: ENTRY_PADDING + TAB_WIDTH + ELEMENT_GAP,
        top: 0.0,
        right: ENTRY_PADDING + TAB_WIDTH * 2.0 + ELEMENT_GAP,
        bottom: TAB_BAR_HEIGHT,
    };
    let response_tab_brush = if active_tab == Tab::Response {
        &text_brush
    } else {
        &dim_brush
    };
    let response_tab_format = &tab_fmt;
    let response_text: Vec<u16> = "Response".encode_utf16().collect();
    rt.DrawText(
        &response_text,
        response_tab_format,
        &response_tab_rect,
        response_tab_brush,
        D2D1_DRAW_TEXT_OPTIONS_NONE,
        DWRITE_MEASURING_MODE_NATURAL,
    );

    // Collapse button [◀] — to the left of toggle button
    let collapse_rect = D2D_RECT_F {
        left: panel_w - PILL_PADDING - TOGGLE_BUTTON_SIZE - ELEMENT_GAP - COLLAPSE_BUTTON_SIZE,
        top: (TAB_BAR_HEIGHT - COLLAPSE_BUTTON_SIZE) / 2.0,
        right: panel_w - PILL_PADDING - TOGGLE_BUTTON_SIZE - ELEMENT_GAP,
        bottom: (TAB_BAR_HEIGHT + COLLAPSE_BUTTON_SIZE) / 2.0,
    };
    let collapse_text: Vec<u16> = "\u{25C0}".encode_utf16().collect(); // ◀
    rt.DrawText(
        &collapse_text,
        &button_fmt,
        &collapse_rect,
        &accent_brush,
        D2D1_DRAW_TEXT_OPTIONS_NONE,
        DWRITE_MEASURING_MODE_NATURAL,
    );

    // ── Content area ────────────────────────────────────────────────────────

    let content_top = TAB_BAR_HEIGHT;
    let content_bottom = panel_h - SEND_BUTTON_HEIGHT - SEND_BUTTON_MARGIN * 2.0;
    let content_height = content_bottom - content_top;

    // Clip to content area using axis-aligned clip
    rt.PushAxisAlignedClip(
        &D2D_RECT_F {
            left: 0.0,
            top: content_top,
            right: panel_w,
            bottom: content_bottom,
        },
        windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    );

    match active_tab {
        Tab::Buffer => {
            let entries = state.buffer.entries();
            if !state.has_buffered_items() {
                // Empty state placeholder
                let empty_text: Vec<u16> = "Capture images or drag text here to start"
                    .encode_utf16()
                    .collect();
                let empty_rect = D2D_RECT_F {
                    left: ENTRY_PADDING,
                    top: content_top + content_height / 2.0 - 20.0,
                    right: panel_w - ENTRY_PADDING,
                    bottom: content_top + content_height / 2.0 + 20.0,
                };
                rt.DrawText(
                    &empty_text,
                    &placeholder_fmt,
                    &empty_rect,
                    &dim_brush,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                    DWRITE_MEASURING_MODE_NATURAL,
                );
            } else {
                let entry_gap = 4.0_f32;
                let text_width = panel_w - ENTRY_PADDING * 4.0 - BUTTON_SIZE;
                let mut cur_y = content_top + ENTRY_PADDING - scroll_offset;

                for entry in entries.iter() {
                    let entry_h = measure_entry_height(dwrite, &entry.text, text_width, 12.0);

                    // Skip entries above visible area
                    if cur_y + entry_h < content_top {
                        cur_y += entry_h + entry_gap;
                        continue;
                    }
                    // Stop drawing below visible area
                    if cur_y > content_bottom {
                        break;
                    }

                    // Entry card background
                    let entry_rect = D2D_RECT_F {
                        left: ENTRY_PADDING,
                        top: cur_y,
                        right: panel_w - ENTRY_PADDING,
                        bottom: cur_y + entry_h,
                    };
                    let entry_rounded = D2D1_ROUNDED_RECT {
                        rect: entry_rect,
                        radiusX: 6.0,
                        radiusY: 6.0,
                    };
                    rt.FillRoundedRectangle(&entry_rounded, &entry_bg_brush);

                    // Full wrapped entry text
                    let text_u16: Vec<u16> = entry.text.encode_utf16().collect();
                    let text_rect = D2D_RECT_F {
                        left: ENTRY_PADDING * 2.0,
                        top: cur_y + ENTRY_VPAD,
                        right: panel_w - ENTRY_PADDING * 2.0 - BUTTON_SIZE,
                        bottom: cur_y + entry_h - ENTRY_VPAD,
                    };
                    rt.DrawText(
                        &text_u16,
                        &entry_fmt,
                        &text_rect,
                        &text_brush,
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                        DWRITE_MEASURING_MODE_NATURAL,
                    );

                    // Delete button [×] at right side, vertically centered
                    let delete_rect = D2D_RECT_F {
                        left: panel_w - ENTRY_PADDING - BUTTON_SIZE,
                        top: cur_y + (entry_h - BUTTON_SIZE) / 2.0,
                        right: panel_w - ENTRY_PADDING,
                        bottom: cur_y + (entry_h + BUTTON_SIZE) / 2.0,
                    };
                    let delete_text: Vec<u16> = "\u{00D7}".encode_utf16().collect();
                    rt.DrawText(
                        &delete_text,
                        &button_fmt,
                        &delete_rect,
                        &dim_brush,
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                        DWRITE_MEASURING_MODE_NATURAL,
                    );

                    cur_y += entry_h + entry_gap;
                }

                for entry in state.image_buffer.entries().iter() {
                    let entry_h = MIN_ENTRY_HEIGHT;
                    if cur_y + entry_h < content_top {
                        cur_y += entry_h + entry_gap;
                        continue;
                    }
                    if cur_y > content_bottom {
                        break;
                    }

                    let entry_rect = D2D_RECT_F {
                        left: ENTRY_PADDING,
                        top: cur_y,
                        right: panel_w - ENTRY_PADDING,
                        bottom: cur_y + entry_h,
                    };
                    let entry_rounded = D2D1_ROUNDED_RECT {
                        rect: entry_rect,
                        radiusX: 6.0,
                        radiusY: 6.0,
                    };
                    rt.FillRoundedRectangle(&entry_rounded, &entry_bg_brush);

                    let label_u16: Vec<u16> = entry.label.encode_utf16().collect();
                    let label_rect = D2D_RECT_F {
                        left: ENTRY_PADDING * 2.0,
                        top: cur_y + ENTRY_VPAD,
                        right: panel_w - ENTRY_PADDING * 2.0 - BUTTON_SIZE,
                        bottom: cur_y + entry_h - ENTRY_VPAD,
                    };
                    rt.DrawText(
                        &label_u16,
                        &entry_fmt,
                        &label_rect,
                        &text_brush,
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                        DWRITE_MEASURING_MODE_NATURAL,
                    );

                    let delete_rect = D2D_RECT_F {
                        left: panel_w - ENTRY_PADDING - BUTTON_SIZE,
                        top: cur_y + (entry_h - BUTTON_SIZE) / 2.0,
                        right: panel_w - ENTRY_PADDING,
                        bottom: cur_y + (entry_h + BUTTON_SIZE) / 2.0,
                    };
                    let delete_text: Vec<u16> = "\u{00D7}".encode_utf16().collect();
                    rt.DrawText(
                        &delete_text,
                        &button_fmt,
                        &delete_rect,
                        &dim_brush,
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                        DWRITE_MEASURING_MODE_NATURAL,
                    );

                    cur_y += entry_h + entry_gap;
                }
            }
        }
        Tab::Response => {
            // Response content
            let response_text_str = state.last_response.as_deref().unwrap_or("No response yet");
            let response_brush = if state.last_response.is_some() {
                &text_brush
            } else {
                &dim_brush
            };
            let response_u16: Vec<u16> = response_text_str.encode_utf16().collect();
            let response_rect = D2D_RECT_F {
                left: ENTRY_PADDING,
                top: content_top + ENTRY_PADDING - scroll_offset,
                right: panel_w - ENTRY_PADDING,
                bottom: content_top + content_height + 1000.0 - scroll_offset, // large enough for wrapping
            };
            rt.DrawText(
                &response_u16,
                &response_fmt,
                &response_rect,
                response_brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    // Pop content clip
    rt.PopAxisAlignedClip();

    // ── Send button (Buffer tab only) ───────────────────────────────────────

    if active_tab == Tab::Buffer {
        let send_top = panel_h - SEND_BUTTON_MARGIN - SEND_BUTTON_HEIGHT;
        let send_rect = D2D_RECT_F {
            left: SEND_BUTTON_MARGIN,
            top: send_top,
            right: panel_w - SEND_BUTTON_MARGIN,
            bottom: send_top + SEND_BUTTON_HEIGHT,
        };
        let send_rounded = D2D1_ROUNDED_RECT {
            rect: send_rect,
            radiusX: 8.0,
            radiusY: 8.0,
        };

        let can_send = state.has_buffered_items() && state.send_state == SendState::Idle;
        let send_border_brush = rt
            .CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    r: 0.6,
                    g: 0.6,
                    b: 0.6,
                    a: 0.08,
                },
                None,
            )
            .expect("send border brush");
        let send_fill_brush = rt
            .CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    r: 0.7,
                    g: 0.7,
                    b: 0.7,
                    a: 0.01,
                },
                None,
            )
            .expect("send fill brush");
        rt.DrawRoundedRectangle(&send_rounded, &send_border_brush, 1.0, None);
        rt.FillRoundedRectangle(&send_rounded, &send_fill_brush);
        draw_corner_dots(rt, &send_rect, send_rounded.radiusX);

        let send_label = if state.send_state == SendState::Sending {
            "Sending..."
        } else {
            "Send to API"
        };
        let send_text_u16: Vec<u16> = send_label.encode_utf16().collect();
        let white_brush = rt
            .CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    r: 0.5,
                    g: 0.5,
                    b: 0.5,
                    a: if can_send { 0.15 } else { 0.06 },
                },
                None,
            )
            .expect("white brush");
        rt.DrawText(
            &send_text_u16,
            &send_fmt,
            &send_rect,
            &white_brush,
            D2D1_DRAW_TEXT_OPTIONS_NONE,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }
}

/// # Safety
/// Calls DirectWrite COM methods for text measurement.
pub unsafe fn hit_test_expanded(
    x: f32,
    y: f32,
    state: &AppState,
    scroll_offset: f32,
    panel_w: f32,
    panel_h: f32,
    dwrite: &IDWriteFactory,
) -> ExpandedAction {
    // Toggle button is always active
    let toggle_rect = expanded_toggle_rect(panel_w);
    if point_in_rect(x, y, &toggle_rect) {
        return ExpandedAction::ToggleVisibility;
    }

    // When hidden, only toggle and drag are available
    if state.hidden {
        return ExpandedAction::DragHandle;
    }

    // Collapse button
    let collapse_rect = D2D_RECT_F {
        left: panel_w - PILL_PADDING - TOGGLE_BUTTON_SIZE - ELEMENT_GAP - COLLAPSE_BUTTON_SIZE,
        top: (TAB_BAR_HEIGHT - COLLAPSE_BUTTON_SIZE) / 2.0,
        right: panel_w - PILL_PADDING - TOGGLE_BUTTON_SIZE - ELEMENT_GAP,
        bottom: (TAB_BAR_HEIGHT + COLLAPSE_BUTTON_SIZE) / 2.0,
    };
    if point_in_rect(x, y, &collapse_rect) {
        return ExpandedAction::Collapse;
    }

    // Buffer tab
    let buffer_tab_rect = D2D_RECT_F {
        left: ENTRY_PADDING,
        top: 0.0,
        right: ENTRY_PADDING + TAB_WIDTH,
        bottom: TAB_BAR_HEIGHT,
    };
    if point_in_rect(x, y, &buffer_tab_rect) {
        return ExpandedAction::SelectTab(Tab::Buffer);
    }

    // Response tab
    let response_tab_rect = D2D_RECT_F {
        left: ENTRY_PADDING + TAB_WIDTH + ELEMENT_GAP,
        top: 0.0,
        right: ENTRY_PADDING + TAB_WIDTH * 2.0 + ELEMENT_GAP,
        bottom: TAB_BAR_HEIGHT,
    };
    if point_in_rect(x, y, &response_tab_rect) {
        return ExpandedAction::SelectTab(Tab::Response);
    }

    let active_tab = match state.dock_state {
        DockState::Expanded { active_tab } => active_tab,
        _ => Tab::Buffer,
    };

    // Send button (Buffer tab only)
    if active_tab == Tab::Buffer {
        let send_top = panel_h - SEND_BUTTON_MARGIN - SEND_BUTTON_HEIGHT;
        let send_rect = D2D_RECT_F {
            left: SEND_BUTTON_MARGIN,
            top: send_top,
            right: panel_w - SEND_BUTTON_MARGIN,
            bottom: send_top + SEND_BUTTON_HEIGHT,
        };
        if point_in_rect(x, y, &send_rect) {
            return ExpandedAction::Send;
        }
    }

    if active_tab == Tab::Buffer {
        let content_top = TAB_BAR_HEIGHT;
        let entry_gap = 4.0_f32;
        let text_width = panel_w - ENTRY_PADDING * 4.0 - BUTTON_SIZE;
        let entries = state.buffer.entries();
        let mut cur_y = content_top + ENTRY_PADDING - scroll_offset;
        for entry in entries.iter() {
            let entry_h = measure_entry_height(dwrite, &entry.text, text_width, 12.0);
            let delete_rect = D2D_RECT_F {
                left: panel_w - ENTRY_PADDING - BUTTON_SIZE,
                top: cur_y + (entry_h - BUTTON_SIZE) / 2.0,
                right: panel_w - ENTRY_PADDING,
                bottom: cur_y + (entry_h + BUTTON_SIZE) / 2.0,
            };
            if point_in_rect(x, y, &delete_rect) {
                return ExpandedAction::DeleteEntry(entry.id);
            }
            cur_y += entry_h + entry_gap;
        }
        for entry in state.image_buffer.entries().iter() {
            let entry_h = MIN_ENTRY_HEIGHT;
            let delete_rect = D2D_RECT_F {
                left: panel_w - ENTRY_PADDING - BUTTON_SIZE,
                top: cur_y + (entry_h - BUTTON_SIZE) / 2.0,
                right: panel_w - ENTRY_PADDING,
                bottom: cur_y + (entry_h + BUTTON_SIZE) / 2.0,
            };
            if point_in_rect(x, y, &delete_rect) {
                return ExpandedAction::DeleteImageEntry(entry.id);
            }
            cur_y += entry_h + entry_gap;
        }
    }

    // Default: drag handle
    ExpandedAction::DragHandle
}
