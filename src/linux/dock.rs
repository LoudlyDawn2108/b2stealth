//! The dock's look and hit areas on Linux. It is drawn with cairo from the
//! same sizes, positions, colours and glyphs as `ui.rs` on Windows, so both
//! builds look and react alike.
use std::f64::consts::{FRAC_PI_2, PI};

use gtk::{cairo, gdk, pango};

use crate::app::{AppState, DockState, SendState, Tab};

pub const PILL_SIZE: (i32, i32) = (272, 50);
pub const PANEL_SIZE: (i32, i32) = (500, 300);
pub const MIN_PANEL_SIZE: (i32, i32) = (350, 300);
/// Pixels scrolled per mouse-wheel notch.
pub const SCROLL_STEP: f64 = 40.0;

const RESIZE_BORDER: f64 = 6.0;
const PILL_CORNER_RADIUS: f64 = 12.0;
const PILL_PADDING: f64 = 4.0;
const BUTTON_SIZE: f64 = 24.0;
const TOGGLE_BUTTON_SIZE: f64 = 32.0;
const BADGE_RADIUS: f64 = 10.0;
const ELEMENT_GAP: f64 = 4.0;
const DROP_ZONE_SIZE: (f64, f64) = (68.0, 34.0);
const TAB_BAR_HEIGHT: f64 = 40.0;
const TAB_WIDTH: f64 = 100.0;
const MIN_ENTRY_HEIGHT: f64 = 36.0;
const ENTRY_VPAD: f64 = 10.0;
const ENTRY_PADDING: f64 = 12.0;
const ENTRY_GAP: f64 = 4.0;
const SEND_BUTTON_HEIGHT: f64 = 44.0;
const SEND_BUTTON_MARGIN: f64 = 12.0;
const COLLAPSE_BUTTON_SIZE: f64 = 28.0;
/// Segoe UI is what Windows uses; the rest are common Mint fallbacks.
const FONT_FAMILY: &str = "Segoe UI,Noto Sans,Ubuntu,Sans";

#[derive(Clone, Copy)]
struct Rgba(f64, f64, f64, f64);

const BG: Rgba = Rgba(0.92, 0.92, 0.92, 0.035);
const TEXT: Rgba = Rgba(0.55, 0.55, 0.55, 0.13);
const ACCENT: Rgba = Rgba(0.6, 0.6, 0.6, 0.09);
const DIM_TEXT: Rgba = Rgba(0.65, 0.65, 0.65, 0.09);
const BORDER: Rgba = Rgba(0.6, 0.6, 0.6, 0.08);
const DROP_ZONE_ACTIVE_BORDER: Rgba = Rgba(0.6, 0.6, 0.6, 0.10);
const BUTTON_FILL: Rgba = Rgba(0.7, 0.7, 0.7, 0.01);
const DROP_ZONE_FILL: Rgba = Rgba(0.5, 0.5, 0.5, 0.01);
const CAPTURE_FILL: Rgba = Rgba(0.18, 0.50, 0.62, 0.008);
const BADGE_TEXT: Rgba = Rgba(0.5, 0.5, 0.5, 0.15);
const QUIT_ICON: Rgba = Rgba(0.6, 0.6, 0.6, 0.10);
const ENTRY_BG: Rgba = Rgba(0.88, 0.88, 0.88, 0.04);
/// Two dots sitting on the rounded top corners of the visibility toggle's and
/// the Send button's borders, a little darker than the border, so both can
/// still be found when the rest of the dock is barely visible.
const CORNER_DOT: Rgba = Rgba(0.5, 0.5, 0.5, 0.18);
const CORNER_DOT_RADIUS: f64 = 1.5;
/// Without a compositor the window cannot blend with the desktop, so it gets
/// a solid background and every colour is made this many times stronger.
const OPAQUE_BG: Rgba = Rgba(0.133, 0.161, 0.2, 1.0);
const OPAQUE_ALPHA_GAIN: f64 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl Rect {
    const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.x + self.w && y >= self.y && y <= self.y + self.h
    }

    /// The whole pixels this rectangle touches, plus `margin` on each side.
    fn pixels(&self, margin: f64) -> cairo::RectangleInt {
        let (x, y) = ((self.x - margin).floor(), (self.y - margin).floor());
        let right = (self.x + self.w + margin).ceil();
        let bottom = (self.y + self.h + margin).ceil();
        cairo::RectangleInt::new(x as i32, y as i32, (right - x) as i32, (bottom - y) as i32)
    }
}

/// What a click at a point does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Capture,
    Clear,
    Quit,
    Expand,
    Collapse,
    ToggleVisibility,
    SelectTab(Tab),
    DeleteEntry(usize),
    DeleteImage(usize),
    Send,
    /// Not a control: pressing here moves the dock.
    Drag,
}

struct PillLayout {
    toggle: Rect,
    capture: Rect,
    drop_zone: Rect,
    text_badge: Rect,
    image_badge: Rect,
    clear: Rect,
    quit: Rect,
    expand: Rect,
}

/// Left to right: capture, drop zone, text and image counts, clear, quit,
/// expand; the visibility toggle sits at the right edge.
fn pill_layout() -> PillLayout {
    let (w, h) = (f64::from(PILL_SIZE.0), f64::from(PILL_SIZE.1));
    let cy = h / 2.0;
    let square = |x: f64, size: f64| Rect::new(x, cy - size / 2.0, size, size);
    let mut x = PILL_PADDING;
    let mut next = |width: f64| {
        let left = x;
        x += width + ELEMENT_GAP;
        left
    };
    let capture = square(next(BUTTON_SIZE), BUTTON_SIZE);
    let (zone_w, zone_h) = DROP_ZONE_SIZE;
    let drop_zone = Rect::new(next(zone_w), cy - zone_h / 2.0, zone_w, zone_h);
    let text_badge = square(next(BADGE_RADIUS * 2.0), BADGE_RADIUS * 2.0);
    let image_badge = square(next(BADGE_RADIUS * 2.0), BADGE_RADIUS * 2.0);
    let clear = square(next(BUTTON_SIZE), BUTTON_SIZE);
    let quit = square(next(BUTTON_SIZE), BUTTON_SIZE);
    let expand = square(next(BUTTON_SIZE), BUTTON_SIZE);
    PillLayout {
        toggle: square(w - PILL_PADDING - TOGGLE_BUTTON_SIZE, TOGGLE_BUTTON_SIZE),
        capture,
        drop_zone,
        text_badge,
        image_badge,
        clear,
        quit,
        expand,
    }
}

struct PanelLayout {
    toggle: Rect,
    collapse: Rect,
    buffer_tab: Rect,
    response_tab: Rect,
    send: Rect,
    content_top: f64,
    content_bottom: f64,
}

fn panel_layout(w: f64, h: f64) -> PanelLayout {
    let toggle = Rect::new(
        w - PILL_PADDING - TOGGLE_BUTTON_SIZE,
        (TAB_BAR_HEIGHT - TOGGLE_BUTTON_SIZE) / 2.0,
        TOGGLE_BUTTON_SIZE,
        TOGGLE_BUTTON_SIZE,
    );
    PanelLayout {
        collapse: Rect::new(
            toggle.x - ELEMENT_GAP - COLLAPSE_BUTTON_SIZE,
            (TAB_BAR_HEIGHT - COLLAPSE_BUTTON_SIZE) / 2.0,
            COLLAPSE_BUTTON_SIZE,
            COLLAPSE_BUTTON_SIZE,
        ),
        toggle,
        buffer_tab: Rect::new(ENTRY_PADDING, 0.0, TAB_WIDTH, TAB_BAR_HEIGHT),
        response_tab: Rect::new(
            ENTRY_PADDING + TAB_WIDTH + ELEMENT_GAP,
            0.0,
            TAB_WIDTH,
            TAB_BAR_HEIGHT,
        ),
        send: Rect::new(
            SEND_BUTTON_MARGIN,
            h - SEND_BUTTON_MARGIN - SEND_BUTTON_HEIGHT,
            w - SEND_BUTTON_MARGIN * 2.0,
            SEND_BUTTON_HEIGHT,
        ),
        content_top: TAB_BAR_HEIGHT,
        content_bottom: h - SEND_BUTTON_HEIGHT - SEND_BUTTON_MARGIN * 2.0,
    }
}

fn text_layout(
    pango: &pango::Context,
    text: &str,
    size: f64,
    bold: bool,
    width: f64,
    align: pango::Alignment,
) -> pango::Layout {
    let layout = pango::Layout::new(pango);
    let mut font = pango::FontDescription::from_string(FONT_FAMILY);
    font.set_absolute_size(size * f64::from(pango::SCALE));
    if bold {
        font.set_weight(pango::Weight::Bold);
    }
    layout.set_font_description(Some(&font));
    layout.set_width((width.max(1.0) * f64::from(pango::SCALE)) as i32);
    layout.set_wrap(pango::WrapMode::WordChar);
    layout.set_alignment(align);
    layout.set_text(text);
    layout
}

fn text_height(layout: &pango::Layout) -> f64 {
    f64::from(layout.pixel_size().1)
}

/// Width of the wrapped text inside a buffer card.
fn entry_text_width(w: f64) -> f64 {
    w - ENTRY_PADDING * 4.0 - BUTTON_SIZE
}

struct Row<'a> {
    card: Rect,
    delete: Rect,
    text: &'a str,
    action: Action,
}

pub struct Dock {
    pub state: AppState,
    /// How far the expanded panel's content is scrolled, in pixels.
    pub scroll: f64,
    /// Size the panel reopens at; follows the user's resizing.
    pub panel_size: (i32, i32),
    /// True when no compositor blends the window with the desktop.
    pub opaque: bool,
}

impl Dock {
    pub fn new() -> Self {
        Self {
            state: AppState::new(),
            scroll: 0.0,
            panel_size: PANEL_SIZE,
            opaque: false,
        }
    }

    pub fn expanded(&self) -> bool {
        matches!(self.state.dock_state, DockState::Expanded { .. })
    }

    fn active_tab(&self) -> Tab {
        match self.state.dock_state {
            DockState::Expanded { active_tab } => active_tab,
            DockState::Collapsed => Tab::Buffer,
        }
    }

    /// Buffer cards from the top of the list, `scroll` pixels up.
    fn buffer_rows(&self, pango: &pango::Context, w: f64, scroll: f64) -> Vec<Row<'_>> {
        let text_width = entry_text_width(w);
        let mut y = TAB_BAR_HEIGHT + ENTRY_PADDING - scroll;
        let texts = self.state.buffer.entries().iter().map(|e| {
            let layout = text_layout(pango, &e.text, 12.0, false, text_width, pango::Alignment::Left);
            let height = (text_height(&layout) + ENTRY_VPAD * 2.0).max(MIN_ENTRY_HEIGHT);
            (e.text.as_str(), height, Action::DeleteEntry(e.id))
        });
        let images = self
            .state
            .image_buffer
            .entries()
            .iter()
            .map(|e| (e.label.as_str(), MIN_ENTRY_HEIGHT, Action::DeleteImage(e.id)));
        texts
            .chain(images)
            .map(|(text, height, action)| {
                let card = Rect::new(ENTRY_PADDING, y, w - ENTRY_PADDING * 2.0, height);
                let delete = Rect::new(
                    w - ENTRY_PADDING - BUTTON_SIZE,
                    y + (height - BUTTON_SIZE) / 2.0,
                    BUTTON_SIZE,
                    BUTTON_SIZE,
                );
                y += height + ENTRY_GAP;
                Row {
                    card,
                    delete,
                    text,
                    action,
                }
            })
            .collect()
    }

    fn response_text(&self) -> (&str, Rgba) {
        match self.state.last_response.as_deref() {
            Some(text) => (text, TEXT),
            None => ("No response yet", DIM_TEXT),
        }
    }

    fn content_height(&self, pango: &pango::Context, w: f64) -> f64 {
        match self.active_tab() {
            Tab::Buffer => {
                let rows = self.buffer_rows(pango, w, 0.0);
                rows.last().map_or(0.0, |row| {
                    row.card.y + row.card.h + ENTRY_GAP - TAB_BAR_HEIGHT
                })
            }
            Tab::Response => {
                let layout = text_layout(
                    pango,
                    self.response_text().0,
                    12.0,
                    false,
                    w - ENTRY_PADDING * 2.0,
                    pango::Alignment::Left,
                );
                text_height(&layout) + ENTRY_PADDING * 2.0
            }
        }
    }

    /// The scroll offset limited to the content that is there now.
    fn clamped_scroll(&self, pango: &pango::Context, w: f64, h: f64) -> f64 {
        let layout = panel_layout(w, h);
        let visible = layout.content_bottom - layout.content_top;
        let max = (self.content_height(pango, w) - visible).max(0.0);
        self.scroll.clamp(0.0, max)
    }

    pub fn scroll_by(&mut self, pango: &pango::Context, delta: f64, w: f64, h: f64) {
        if self.expanded() && !self.state.hidden {
            self.scroll += delta;
            self.scroll = self.clamped_scroll(pango, w, h);
        }
    }

    /// The window edge a press at this point resizes, as the expanded panel's
    /// border does on Windows.
    pub fn resize_edge(&self, x: f64, y: f64, w: f64, h: f64) -> Option<gdk::WindowEdge> {
        if !self.expanded() || self.state.hidden {
            return None;
        }
        let left = x < RESIZE_BORDER;
        let right = x >= w - RESIZE_BORDER;
        let top = y < RESIZE_BORDER;
        let bottom = y >= h - RESIZE_BORDER;
        Some(match (top, bottom, left, right) {
            (true, _, true, _) => gdk::WindowEdge::NorthWest,
            (true, _, _, true) => gdk::WindowEdge::NorthEast,
            (_, true, true, _) => gdk::WindowEdge::SouthWest,
            (_, true, _, true) => gdk::WindowEdge::SouthEast,
            (_, _, true, _) => gdk::WindowEdge::West,
            (_, _, _, true) => gdk::WindowEdge::East,
            (true, ..) => gdk::WindowEdge::North,
            (_, true, ..) => gdk::WindowEdge::South,
            _ => return None,
        })
    }

    pub fn hit_test(&self, pango: &pango::Context, x: f64, y: f64, w: f64, h: f64) -> Action {
        if !self.expanded() {
            let layout = pill_layout();
            let buttons = [
                (layout.toggle, Action::ToggleVisibility, true),
                (layout.capture, Action::Capture, true),
                (layout.clear, Action::Clear, false),
                (layout.quit, Action::Quit, false),
                (layout.expand, Action::Expand, false),
            ];
            return buttons
                .into_iter()
                .find(|(rect, _, always)| (*always || !self.state.hidden) && rect.contains(x, y))
                .map_or(Action::Drag, |(_, action, _)| action);
        }

        let layout = panel_layout(w, h);
        if layout.toggle.contains(x, y) {
            return Action::ToggleVisibility;
        }
        if self.state.hidden {
            return Action::Drag;
        }
        if layout.collapse.contains(x, y) {
            return Action::Collapse;
        }
        if layout.buffer_tab.contains(x, y) {
            return Action::SelectTab(Tab::Buffer);
        }
        if layout.response_tab.contains(x, y) {
            return Action::SelectTab(Tab::Response);
        }
        if self.active_tab() != Tab::Buffer {
            return Action::Drag;
        }
        if layout.send.contains(x, y) {
            return Action::Send;
        }
        if y < layout.content_top || y > layout.content_bottom {
            return Action::Drag;
        }
        let scroll = self.clamped_scroll(pango, w, h);
        self.buffer_rows(pango, w, scroll)
            .into_iter()
            .find(|row| row.delete.contains(x, y))
            .map_or(Action::Drag, |row| row.action)
    }

    /// The parts of a `w`×`h` window that take clicks and drops, or `None`
    /// for all of it. When hidden, only the controls still drawn do, so the
    /// empty rest lets clicks through like the Windows dock's clear pixels.
    pub fn input_region(&self, w: f64, h: f64) -> Option<cairo::Region> {
        if !self.state.hidden {
            return None;
        }
        let rects = if self.expanded() {
            vec![panel_layout(w, h).toggle]
        } else {
            let layout = pill_layout();
            vec![layout.toggle, layout.capture, layout.drop_zone]
        };
        let region = cairo::Region::create();
        for rect in rects {
            let _ = region.union_rectangle(&rect.pixels(1.0));
        }
        Some(region)
    }

    pub fn draw(&self, cr: &cairo::Context, pango: &pango::Context, w: f64, h: f64) {
        let paint = Painter {
            cr,
            pango,
            opaque: self.opaque,
        };
        if self.opaque {
            paint.color(OPAQUE_BG);
            let _ = cr.paint();
        }
        if self.expanded() {
            self.draw_panel(&paint, w, h);
        } else {
            self.draw_pill(&paint);
        }
    }

    fn draw_pill(&self, paint: &Painter) {
        let layout = pill_layout();
        paint.toggle(layout.toggle);

        // The drop zone and capture button stay visible while hidden.
        let border = if self.state.has_buffered_items() {
            DROP_ZONE_ACTIVE_BORDER
        } else {
            BORDER
        };
        paint.rounded(layout.drop_zone, 6.0);
        paint.color(border);
        paint.cr.set_line_width(1.5);
        paint.cr.set_dash(&[3.0, 3.0], 0.0);
        let _ = paint.cr.stroke();
        paint.cr.set_dash(&[], 0.0);
        paint.fill(layout.drop_zone, 6.0, DROP_ZONE_FILL);

        paint.fill(layout.capture, 4.0, CAPTURE_FILL);
        paint.stroke(layout.capture, 4.0, BORDER, 1.0);

        if self.state.hidden {
            return;
        }
        let (w, h) = (f64::from(PILL_SIZE.0), f64::from(PILL_SIZE.1));
        paint.fill(Rect::new(0.0, 0.0, w, h), PILL_CORNER_RADIUS, BG);

        for (count, rect) in [
            (self.state.buffer.len(), layout.text_badge),
            (self.state.image_count(), layout.image_badge),
        ] {
            if count > 0 {
                paint.text(&count.to_string(), rect, 8.0, true, BADGE_TEXT);
            }
        }
        paint.text("\u{00D7}", layout.clear, 14.0, false, TEXT);

        // Power symbol: a ring with a short stroke through its top.
        let cx = layout.quit.x + layout.quit.w / 2.0;
        let cy = layout.quit.y + layout.quit.h / 2.0;
        let r = 7.0;
        paint.color(QUIT_ICON);
        paint.cr.set_line_width(1.5);
        paint.cr.new_path();
        paint.cr.arc(cx, cy + 1.0, r, 0.0, 2.0 * PI);
        let _ = paint.cr.stroke();
        paint.cr.move_to(cx, cy - r + 1.0);
        paint.cr.line_to(cx, cy - 2.0);
        let _ = paint.cr.stroke();

        paint.triangle(layout.expand, true, ACCENT);
    }

    fn draw_panel(&self, paint: &Painter, w: f64, h: f64) {
        let layout = panel_layout(w, h);
        paint.toggle(layout.toggle);
        if self.state.hidden {
            return;
        }
        paint.fill(Rect::new(0.0, 0.0, w, h), PILL_CORNER_RADIUS, BG);

        let tab = self.active_tab();
        let tab_color = |t: Tab| if t == tab { TEXT } else { DIM_TEXT };
        paint.text("Buffer", layout.buffer_tab, 13.0, false, tab_color(Tab::Buffer));
        paint.text("Response", layout.response_tab, 13.0, false, tab_color(Tab::Response));
        paint.triangle(layout.collapse, false, ACCENT);

        let cr = paint.cr;
        let top = layout.content_top;
        let bottom = layout.content_bottom;
        let scroll = self.clamped_scroll(paint.pango, w, h);
        if cr.save().is_ok() {
            cr.rectangle(0.0, top, w, (bottom - top).max(0.0));
            cr.clip();
            match tab {
                Tab::Buffer if !self.state.has_buffered_items() => {
                    let middle = top + (bottom - top) / 2.0;
                    let rect = Rect::new(ENTRY_PADDING, middle - 20.0, w - ENTRY_PADDING * 2.0, 40.0);
                    paint.text(
                        "Capture images or drag text here to start",
                        rect,
                        13.0,
                        false,
                        DIM_TEXT,
                    );
                }
                Tab::Buffer => {
                    for row in self.buffer_rows(paint.pango, w, scroll) {
                        if row.card.y + row.card.h < top {
                            continue;
                        }
                        if row.card.y > bottom {
                            break;
                        }
                        paint.fill(row.card, 6.0, ENTRY_BG);
                        paint.text_top(
                            row.text,
                            ENTRY_PADDING * 2.0,
                            row.card.y + ENTRY_VPAD,
                            entry_text_width(w),
                            TEXT,
                        );
                        paint.text("\u{00D7}", row.delete, 14.0, false, DIM_TEXT);
                    }
                }
                Tab::Response => {
                    let (text, color) = self.response_text();
                    paint.text_top(
                        text,
                        ENTRY_PADDING,
                        top + ENTRY_PADDING - scroll,
                        w - ENTRY_PADDING * 2.0,
                        color,
                    );
                }
            }
            let _ = cr.restore();
        }

        if tab == Tab::Buffer {
            paint.button(layout.send, 8.0);
            paint.corner_dots(layout.send, 8.0);
            let sending = self.state.send_state == SendState::Sending;
            let can_send = self.state.has_buffered_items() && !sending;
            let label = if sending { "Sending..." } else { "Send to API" };
            let alpha = if can_send { 0.15 } else { 0.06 };
            paint.text(label, layout.send, 13.0, true, Rgba(0.5, 0.5, 0.5, alpha));
        }
    }
}

struct Painter<'a> {
    cr: &'a cairo::Context,
    pango: &'a pango::Context,
    opaque: bool,
}

impl Painter<'_> {
    fn color(&self, c: Rgba) {
        let alpha = if self.opaque {
            (c.3 * OPAQUE_ALPHA_GAIN).min(1.0)
        } else {
            c.3
        };
        self.cr.set_source_rgba(c.0, c.1, c.2, alpha);
    }

    fn rounded(&self, r: Rect, radius: f64) {
        let cr = self.cr;
        let radius = radius.min(r.w / 2.0).min(r.h / 2.0);
        cr.new_path();
        cr.arc(r.x + r.w - radius, r.y + radius, radius, -FRAC_PI_2, 0.0);
        cr.arc(r.x + r.w - radius, r.y + r.h - radius, radius, 0.0, FRAC_PI_2);
        cr.arc(r.x + radius, r.y + r.h - radius, radius, FRAC_PI_2, PI);
        cr.arc(r.x + radius, r.y + radius, radius, PI, PI + FRAC_PI_2);
        cr.close_path();
    }

    fn fill(&self, r: Rect, radius: f64, c: Rgba) {
        self.rounded(r, radius);
        self.color(c);
        let _ = self.cr.fill();
    }

    fn stroke(&self, r: Rect, radius: f64, c: Rgba, width: f64) {
        self.rounded(r, radius);
        self.color(c);
        self.cr.set_line_width(width);
        let _ = self.cr.stroke();
    }

    /// A faint outlined box, as Windows draws the toggle and Send buttons.
    fn button(&self, r: Rect, radius: f64) {
        self.stroke(r, radius, BORDER, 1.0);
        self.fill(r, radius, BUTTON_FILL);
    }

    /// The visibility toggle: a faint box with a dot in each top corner.
    fn toggle(&self, r: Rect) {
        self.button(r, 4.0);
        self.corner_dots(r, 4.0);
    }

    /// A dot on each top corner of a border rounded with `corner_radius`,
    /// centred on the middle of the corner arc.
    fn corner_dots(&self, r: Rect, corner_radius: f64) {
        self.color(CORNER_DOT);
        let inset = corner_radius * (1.0 - std::f64::consts::FRAC_1_SQRT_2);
        let y = r.y + inset;
        for x in [r.x + inset, r.x + r.w - inset] {
            self.cr.new_path();
            self.cr.arc(x, y, CORNER_DOT_RADIUS, 0.0, 2.0 * PI);
            let _ = self.cr.fill();
        }
    }

    /// The ▶ (or ◀) glyph centred in `rect`, drawn as a path because Mint
    /// may otherwise pick a colour emoji font for it.
    fn triangle(&self, rect: Rect, right: bool, c: Rgba) {
        let (cx, cy) = (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
        let (half_w, half_h) = (4.5, 5.0);
        let (tip, base) = if right { (cx + half_w, cx - half_w) } else { (cx - half_w, cx + half_w) };
        let cr = self.cr;
        cr.new_path();
        cr.move_to(base, cy - half_h);
        cr.line_to(tip, cy);
        cr.line_to(base, cy + half_h);
        cr.close_path();
        self.color(c);
        let _ = cr.fill();
    }

    /// Text centred in `rect`.
    fn text(&self, text: &str, rect: Rect, size: f64, bold: bool, c: Rgba) {
        let layout = text_layout(self.pango, text, size, bold, rect.w, pango::Alignment::Center);
        self.cr.move_to(rect.x, rect.y + (rect.h - text_height(&layout)) / 2.0);
        self.color(c);
        pangocairo::functions::show_layout(self.cr, &layout);
        self.cr.new_path();
    }

    /// 12 px text wrapped to `width`, starting at the top left.
    fn text_top(&self, text: &str, x: f64, y: f64, width: f64, c: Rgba) {
        let layout = text_layout(self.pango, text, 12.0, false, width, pango::Alignment::Left);
        self.cr.move_to(x, y);
        self.color(c);
        pangocairo::functions::show_layout(self.cr, &layout);
        self.cr.new_path();
    }
}

#[cfg(test)]
mod tests {
    use pango::prelude::FontMapExt;

    use super::*;

    fn pango() -> pango::Context {
        pangocairo::FontMap::new().create_context()
    }

    fn center(r: Rect) -> (f64, f64) {
        (r.x + r.w / 2.0, r.y + r.h / 2.0)
    }

    fn pill_hit(dock: &Dock, r: Rect) -> Action {
        let (x, y) = center(r);
        let (w, h) = (f64::from(PILL_SIZE.0), f64::from(PILL_SIZE.1));
        dock.hit_test(&pango(), x, y, w, h)
    }

    #[test]
    fn pill_layout_matches_windows() {
        let layout = pill_layout();
        assert_eq!(layout.capture, Rect::new(4.0, 13.0, 24.0, 24.0));
        assert_eq!(layout.drop_zone, Rect::new(32.0, 8.0, 68.0, 34.0));
        assert_eq!(layout.text_badge.x, 104.0);
        assert_eq!(layout.image_badge.x, 128.0);
        assert_eq!(layout.clear.x, 152.0);
        assert_eq!(layout.quit.x, 180.0);
        assert_eq!(layout.expand.x, 208.0);
        assert_eq!(layout.toggle, Rect::new(236.0, 9.0, 32.0, 32.0));
    }

    #[test]
    fn pill_buttons() {
        let dock = Dock::new();
        let layout = pill_layout();
        assert_eq!(pill_hit(&dock, layout.expand), Action::Expand);
        assert_eq!(pill_hit(&dock, layout.clear), Action::Clear);
        assert_eq!(pill_hit(&dock, layout.quit), Action::Quit);
        assert_eq!(pill_hit(&dock, layout.capture), Action::Capture);
        assert_eq!(pill_hit(&dock, layout.toggle), Action::ToggleVisibility);
        assert_eq!(pill_hit(&dock, layout.drop_zone), Action::Drag);
    }

    #[test]
    fn hidden_pill_keeps_only_toggle_and_capture() {
        let mut dock = Dock::new();
        dock.state.toggle_hidden();
        let layout = pill_layout();
        assert_eq!(pill_hit(&dock, layout.expand), Action::Drag);
        assert_eq!(pill_hit(&dock, layout.quit), Action::Drag);
        assert_eq!(pill_hit(&dock, layout.capture), Action::Capture);
        assert_eq!(pill_hit(&dock, layout.toggle), Action::ToggleVisibility);
        assert!(dock.input_region(272.0, 50.0).is_some());
    }

    #[test]
    fn panel_controls() {
        let mut dock = Dock::new();
        dock.state.expand();
        let (w, h) = (500.0, 300.0);
        let layout = panel_layout(w, h);
        let hit = |dock: &Dock, r: Rect| {
            let (x, y) = center(r);
            dock.hit_test(&pango(), x, y, w, h)
        };
        assert_eq!(hit(&dock, layout.collapse), Action::Collapse);
        assert_eq!(hit(&dock, layout.response_tab), Action::SelectTab(Tab::Response));
        assert_eq!(hit(&dock, layout.send), Action::Send);
        let id = dock.state.add_text("hello".into());
        let rows = dock.buffer_rows(&pango(), w, 0.0);
        assert_eq!(hit(&dock, rows[0].delete), Action::DeleteEntry(id));
        assert!(dock.input_region(w, h).is_none());
    }

    #[test]
    fn panel_edges_resize() {
        let mut dock = Dock::new();
        assert_eq!(dock.resize_edge(1.0, 1.0, 500.0, 300.0), None);
        dock.state.expand();
        assert_eq!(dock.resize_edge(1.0, 1.0, 500.0, 300.0), Some(gdk::WindowEdge::NorthWest));
        assert_eq!(dock.resize_edge(499.0, 150.0, 500.0, 300.0), Some(gdk::WindowEdge::East));
        assert_eq!(dock.resize_edge(250.0, 150.0, 500.0, 300.0), None);
    }

    #[test]
    fn scroll_stays_within_content() {
        let mut dock = Dock::new();
        dock.state.expand();
        dock.scroll_by(&pango(), 400.0, 500.0, 300.0);
        assert_eq!(dock.scroll, 0.0);
        for i in 0..20 {
            dock.state.add_text(format!("entry {i}"));
        }
        dock.scroll_by(&pango(), 10_000.0, 500.0, 300.0);
        assert!(dock.scroll > 0.0);
        let before = dock.scroll;
        dock.scroll_by(&pango(), SCROLL_STEP, 500.0, 300.0);
        assert_eq!(dock.scroll, before);
    }
}
