// UI layout and drawing

use crate::app::AppState;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DCRenderTarget, ID2D1Factory, ID2D1StrokeStyle, D2D1_CAP_STYLE_FLAT, D2D1_DASH_STYLE_DASH,
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_LINE_JOIN_MITER, D2D1_ROUNDED_RECT,
    D2D1_STROKE_STYLE_PROPERTIES,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteTextFormat, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
};

// ── Layout constants (collapsed pill: 300×50) ──────────────────────────────

pub const PILL_WIDTH: i32 = 300;
pub const PILL_HEIGHT: i32 = 50;
pub const PILL_CORNER_RADIUS: f32 = 12.0;
pub const PILL_PADDING: f32 = 8.0;
pub const ICON_SIZE: f32 = 20.0;
pub const BUTTON_SIZE: f32 = 24.0;
pub const BADGE_RADIUS: f32 = 10.0;
pub const ELEMENT_GAP: f32 = 6.0;

// ── Colors (ultra-minimal ghost style) ─────────────────────────────────────

pub const BG_COLOR: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0.1,
    g: 0.1,
    b: 0.1,
    a: 0.5,
};
pub const TEXT_COLOR: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0.9,
    g: 0.9,
    b: 0.9,
    a: 0.85,
};
pub const ACCENT_COLOR: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0.3,
    g: 0.6,
    b: 1.0,
    a: 0.8,
};
pub const DROP_ZONE_BORDER: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0.5,
    g: 0.5,
    b: 0.5,
    a: 0.4,
};
pub const _BUTTON_HOVER_COLOR: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.15,
};

// Drop zone border becomes brighter when buffer has entries
const DROP_ZONE_ACTIVE_BORDER: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0.3,
    g: 0.6,
    b: 1.0,
    a: 0.6,
};

// ── Hit test result ────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CollapsedAction {
    Clear,
    Quit,
    Expand,
    DragHandle,
}

// ── Pill element positions (computed once, reused for drawing and hit-test) ──

struct PillLayout {
    // App icon (small accent-colored rounded square)
    icon_rect: D2D_RECT_F,
    // Drop zone (dashed border rectangle)
    drop_zone_rect: D2D_RECT_F,
    // Badge circle center + radius
    badge_center_x: f32,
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
    // [8px pad] [Icon 20×20] [6px] [Drop Zone ~120×34] [6px] [Badge 20×20] [6px] [Clear 24×24] [6px] [Quit 24×24] [6px] [Expand 24×24] [8px pad]
    let mut x = PILL_PADDING;

    // App icon
    let icon_rect = D2D_RECT_F {
        left: x,
        top: cy - ICON_SIZE / 2.0,
        right: x + ICON_SIZE,
        bottom: cy + ICON_SIZE / 2.0,
    };
    x += ICON_SIZE + ELEMENT_GAP;

    // Drop zone: calculate remaining space
    // Total used by remaining elements:
    // badge(20) + gap(6) + clear(24) + gap(6) + quit(24) + gap(6) + expand(24) + pad(8) = 118
    let remaining_right = BADGE_RADIUS * 2.0
        + ELEMENT_GAP
        + BUTTON_SIZE
        + ELEMENT_GAP
        + BUTTON_SIZE
        + ELEMENT_GAP
        + BUTTON_SIZE
        + PILL_PADDING;
    let drop_zone_width = pill_w - x - ELEMENT_GAP - remaining_right;
    let drop_zone_height = 34.0;
    let drop_zone_rect = D2D_RECT_F {
        left: x,
        top: cy - drop_zone_height / 2.0,
        right: x + drop_zone_width,
        bottom: cy + drop_zone_height / 2.0,
    };
    x += drop_zone_width + ELEMENT_GAP;

    // Badge
    let badge_center_x = x + BADGE_RADIUS;
    let badge_center_y = cy;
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
        icon_rect,
        drop_zone_rect,
        badge_center_x,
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
    let pill_w = PILL_WIDTH as f32;
    let pill_h = PILL_HEIGHT as f32;

    // ── Brushes ─────────────────────────────────────────────────────────────

    let bg_brush = rt.CreateSolidColorBrush(&BG_COLOR, None).expect("bg brush");
    let text_brush = rt
        .CreateSolidColorBrush(&TEXT_COLOR, None)
        .expect("text brush");
    let accent_brush = rt
        .CreateSolidColorBrush(&ACCENT_COLOR, None)
        .expect("accent brush");
    let has_entries = !state.buffer.is_empty();
    let drop_border_color = if has_entries {
        DROP_ZONE_ACTIVE_BORDER
    } else {
        DROP_ZONE_BORDER
    };
    let drop_border_brush = rt
        .CreateSolidColorBrush(&drop_border_color, None)
        .expect("drop border brush");

    // ── Text formats ────────────────────────────────────────────────────────

    let label_fmt = create_text_format(dwrite, 10.0, false).expect("label format");
    let button_fmt = create_text_format(dwrite, 12.0, false).expect("button format");
    let badge_fmt = create_text_format(dwrite, 8.0, true).expect("badge format");

    // ── Background rounded rect ─────────────────────────────────────────────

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

    // ── App icon (small accent rounded square) ──────────────────────────────

    let icon_rounded = D2D1_ROUNDED_RECT {
        rect: layout.icon_rect,
        radiusX: 4.0,
        radiusY: 4.0,
    };
    rt.FillRoundedRectangle(&icon_rounded, &accent_brush);

    // Draw "B" letter inside the icon
    let icon_text: Vec<u16> = "B".encode_utf16().collect();
    let icon_fmt = create_text_format(dwrite, 11.0, true).expect("icon format");
    rt.DrawText(
        &icon_text,
        &icon_fmt,
        &layout.icon_rect,
        &text_brush,
        D2D1_DRAW_TEXT_OPTIONS_NONE,
        DWRITE_MEASURING_MODE_NATURAL,
    );

    // ── Drop zone (dashed border rect) ──────────────────────────────────────

    // Safety: Calls D2D factory COM method to create stroke style.
    let factory: ID2D1Factory = rt.GetFactory().expect("factory");
    let dash_style = create_dash_style(&factory).expect("dash style");

    let dz_rounded = D2D1_ROUNDED_RECT {
        rect: layout.drop_zone_rect,
        radiusX: 6.0,
        radiusY: 6.0,
    };
    rt.DrawRoundedRectangle(&dz_rounded, &drop_border_brush, 1.5, Some(&dash_style));

    // "Drop" text centered in drop zone
    let drop_text: Vec<u16> = "Drop".encode_utf16().collect();
    rt.DrawText(
        &drop_text,
        &label_fmt,
        &layout.drop_zone_rect,
        &drop_border_brush,
        D2D1_DRAW_TEXT_OPTIONS_NONE,
        DWRITE_MEASURING_MODE_NATURAL,
    );

    // ── Badge (only visible when count > 0) ─────────────────────────────────

    if has_entries {
        let count = state.buffer.len();
        let ellipse = D2D1_ELLIPSE {
            point: windows_numerics::Vector2 {
                X: layout.badge_center_x,
                Y: layout.badge_center_y,
            },
            radiusX: BADGE_RADIUS,
            radiusY: BADGE_RADIUS,
        };
        rt.FillEllipse(&ellipse, &accent_brush);

        // Count text
        let count_str = count.to_string();
        let count_text: Vec<u16> = count_str.encode_utf16().collect();
        let badge_rect = D2D_RECT_F {
            left: layout.badge_center_x - BADGE_RADIUS,
            top: layout.badge_center_y - BADGE_RADIUS,
            right: layout.badge_center_x + BADGE_RADIUS,
            bottom: layout.badge_center_y + BADGE_RADIUS,
        };
        // White text on badge
        let white_brush = rt
            .CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 1.0,
                },
                None,
            )
            .expect("white brush");
        rt.DrawText(
            &count_text,
            &badge_fmt,
            &badge_rect,
            &white_brush,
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
                r: 0.9,
                g: 0.4,
                b: 0.4,
                a: 0.7,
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
pub fn hit_test_collapsed(x: f32, y: f32) -> CollapsedAction {
    let layout = compute_pill_layout();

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
