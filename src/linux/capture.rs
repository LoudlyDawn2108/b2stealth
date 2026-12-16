//! Screen-area capture for the Linux dock.
use std::{cell::RefCell, rc::Rc};

use gtk::{gdk, glib, prelude::*};

/// Capture selection outline as RGBA, 0.0–1.0. Raise the alpha to make it stronger.
const SELECTION_BORDER: (f64, f64, f64, f64) = (0.6, 0.6, 0.6, 0.35);

type Selection = Option<((f64, f64), (f64, f64))>;
type CaptureDone = Box<dyn FnOnce(Result<Vec<u8>, String>)>;

fn selection_rect(selection: Selection) -> Option<(f64, f64, f64, f64)> {
    let ((x0, y0), (x1, y1)) = selection?;
    Some((x0.min(x1), y0.min(y1), (x1 - x0).abs(), (y1 - y0).abs()))
}

/// Freezes the screen, lets the user drag a rectangle over it and passes the
/// selected area to `done` as PNG bytes. Esc or a right click cancels.
pub fn select_area(done: impl FnOnce(Result<Vec<u8>, String>) + 'static) {
    let root = gdk::Window::default_root_window();
    let (width, height) = (root.width(), root.height());
    let Some(shot) = root.pixbuf(0, 0, width, height) else {
        done(Err("Could not read the screen".into()));
        return;
    };
    // The snapshot is in device pixels; events and drawing are in logical ones.
    let scale = f64::from(shot.width()) / f64::from(width.max(1));

    let overlay = gtk::Window::new(gtk::WindowType::Popup);
    overlay.set_app_paintable(true);
    overlay.move_(0, 0);
    overlay.set_size_request(width, height);
    overlay.add_events(
        gdk::EventMask::BUTTON_PRESS_MASK
            | gdk::EventMask::BUTTON_RELEASE_MASK
            | gdk::EventMask::POINTER_MOTION_MASK
            | gdk::EventMask::KEY_PRESS_MASK,
    );

    let selection: Rc<std::cell::Cell<Selection>> = Rc::default();
    let done: Rc<RefCell<Option<CaptureDone>>> = Rc::new(RefCell::new(Some(Box::new(done))));
    let finish = {
        let overlay = overlay.clone();
        move |result: Result<Vec<u8>, String>| {
            if let Some(seat) = overlay.display().default_seat() {
                seat.ungrab();
            }
            overlay.close();
            if let Some(done) = done.borrow_mut().take() {
                done(result);
            }
        }
    };

    {
        let shot = shot.clone();
        let selection = selection.clone();
        overlay.connect_draw(move |_, cr| {
            if cr.save().is_ok() {
                cr.scale(1.0 / scale, 1.0 / scale);
                cr.set_source_pixbuf(&shot, 0.0, 0.0);
                let _ = cr.paint();
                let _ = cr.restore();
            }
            if let Some((x, y, w, h)) = selection_rect(selection.get()) {
                // A faint 1 px grey line, in keeping with the dock's dim look.
                cr.rectangle(x.floor() + 0.5, y.floor() + 0.5, w.floor(), h.floor());
                let (r, g, b, a) = SELECTION_BORDER;
                cr.set_source_rgba(r, g, b, a);
                cr.set_line_width(1.0);
                let _ = cr.stroke();
            }
            glib::Propagation::Stop
        });
    }
    {
        let selection = selection.clone();
        let finish = finish.clone();
        overlay.connect_button_press_event(move |overlay, event| {
            match event.button() {
                1 => {
                    let point = event.position();
                    selection.set(Some((point, point)));
                    overlay.queue_draw();
                }
                3 => finish(Err("Capture cancelled".into())),
                _ => {}
            }
            glib::Propagation::Stop
        });
    }
    {
        let selection = selection.clone();
        overlay.connect_motion_notify_event(move |overlay, event| {
            if let Some((start, _)) = selection.get() {
                selection.set(Some((start, event.position())));
                overlay.queue_draw();
            }
            glib::Propagation::Stop
        });
    }
    {
        let selection = selection.clone();
        let finish = finish.clone();
        overlay.connect_button_release_event(move |_, event| {
            if event.button() != 1 {
                return glib::Propagation::Stop;
            }
            let Some((start, _)) = selection.get() else {
                return glib::Propagation::Stop;
            };
            let Some((x, y, w, h)) = selection_rect(Some((start, event.position()))) else {
                return glib::Propagation::Stop;
            };
            let px = |v: f64| (v * scale).round() as i32;
            let (x, y) = (px(x).max(0), px(y).max(0));
            let w = px(w).min(shot.width() - x);
            let h = px(h).min(shot.height() - y);
            if w < 3 || h < 3 {
                finish(Err("Capture cancelled".into()));
                return glib::Propagation::Stop;
            }
            let result = shot
                .new_subpixbuf(x, y, w, h)
                .save_to_bufferv("png", &[])
                .map_err(|e| format!("Could not encode the capture: {e}"));
            finish(result);
            glib::Propagation::Stop
        });
    }
    overlay.connect_key_press_event(move |_, event| {
        if event.keyval() == gdk::keys::constants::Escape {
            finish(Err("Capture cancelled".into()));
        }
        glib::Propagation::Stop
    });

    overlay.show_all();
    if let Some(surface) = overlay.window() {
        let display = surface.display();
        let cursor = gdk::Cursor::for_display(&display, gdk::CursorType::Crosshair);
        if let Some(seat) = display.default_seat() {
            seat.grab(
                &surface,
                gdk::SeatCapabilities::ALL,
                false,
                cursor.as_ref(),
                None,
                None,
            );
        }
    }
}
