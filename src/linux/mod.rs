//! GTK 3 front end for Linux/X11. The whole dock is one drawing area painted
//! by `dock.rs`, so it looks and behaves like the Windows build: a pill that
//! expands into a Buffer/Response panel, hides behind a toggle, and folds
//! back to the pill when a reply arrives.
mod capture;
mod dock;

use std::{cell::Cell, cell::RefCell, rc::Rc, sync::mpsc, time::Duration};

use base64::{engine::general_purpose::STANDARD, Engine};
use gtk::{gdk, glib, prelude::*};

use crate::{
    api::{self, HttpApiClient},
    app::Tab,
};
use dock::{Action, Dock, MIN_PANEL_SIZE, PILL_SIZE, SCROLL_STEP};

#[derive(Clone)]
struct Ui {
    window: gtk::Window,
    area: gtk::DrawingArea,
    dock: Rc<RefCell<Dock>>,
}

impl Ui {
    fn size(&self) -> (f64, f64) {
        (
            f64::from(self.area.allocated_width()),
            f64::from(self.area.allocated_height()),
        )
    }

    /// Repaints, and limits clicks and drops to what is drawn while hidden.
    fn refresh(&self) {
        let (w, h) = self.size();
        let dock = self.dock.borrow();
        let region = dock.input_region(w, h);
        self.window.input_shape_combine_region(region.as_ref());
        // Without a compositor nothing is see-through, so cut the window itself.
        self.window
            .shape_combine_region(if dock.opaque { region.as_ref() } else { None });
        self.area.queue_draw();
    }

    /// Sizes the window for the pill or the panel, keeping its top-right
    /// corner in place as the Windows dock does.
    fn fit_to_state(&self) {
        let (expanded, size) = {
            let dock = self.dock.borrow();
            let size = if dock.expanded() { dock.panel_size } else { PILL_SIZE };
            (dock.expanded(), size)
        };
        let min = if expanded { MIN_PANEL_SIZE } else { PILL_SIZE };
        let (old_width, _) = self.window.size();
        let (x, y) = self.window.position();
        let mut x = x + old_width - size.0;
        let mut y = y;
        if let Some(monitor) = self
            .window
            .window()
            .and_then(|surface| surface.display().monitor_at_window(&surface))
        {
            let area = monitor.workarea();
            x = x.clamp(area.x(), area.x() + (area.width() - size.0).max(0));
            y = y.clamp(area.y(), area.y() + (area.height() - size.1).max(0));
        }
        self.area.set_size_request(min.0, min.1);
        // Let GTK apply the new minimum size before resizing the window.
        let ui = self.clone();
        glib::idle_add_local_once(move || {
            if ui.dock.borrow().expanded() == expanded {
                ui.window.resize(size.0, size.1);
                ui.window.move_(x, y);
                // Apply both at once so the window never shows the new spot
                // at the old size.
                if let Some(surface) = ui.window.window() {
                    surface.move_resize(x, y, size.0, size.1);
                }
            }
        });
        self.refresh();
    }

    fn perform(&self, action: Action) {
        match action {
            Action::Drag => return,
            Action::Quit => return gtk::main_quit(),
            Action::Capture => return self.capture(),
            Action::Send => return self.send(),
            _ => {}
        }
        let resize = {
            let mut dock = self.dock.borrow_mut();
            let dock = &mut *dock;
            match action {
                Action::Expand | Action::Collapse => {
                    dock.state.toggle_expand();
                    dock.scroll = 0.0;
                    true
                }
                Action::SelectTab(tab) => {
                    dock.state.set_tab(tab);
                    dock.scroll = 0.0;
                    false
                }
                Action::Clear => {
                    dock.state.clear_buffer();
                    false
                }
                Action::ToggleVisibility => {
                    dock.state.toggle_hidden();
                    false
                }
                Action::DeleteEntry(id) => {
                    dock.state.remove_entry(id);
                    false
                }
                Action::DeleteImage(id) => {
                    dock.state.remove_image_entry(id);
                    false
                }
                Action::Drag | Action::Quit | Action::Capture | Action::Send => false,
            }
        };
        if resize {
            self.fit_to_state();
        } else {
            self.refresh();
        }
    }

    /// Hides the dock while the request runs; the reply folds it back to the
    /// pill, ready to reopen on the Response tab.
    fn send(&self) {
        let (prompt, images) = {
            let mut dock = self.dock.borrow_mut();
            let state = &mut dock.state;
            if !state.start_send() {
                return;
            }
            state.hidden = true;
            let prompt = state
                .buffer
                .entries()
                .iter()
                .map(|e| e.text.as_str())
                .collect::<Vec<_>>()
                .join("\n----\n");
            let images = state
                .image_buffer
                .entries()
                .iter()
                .map(|e| e.data_url.clone())
                .collect::<Vec<_>>();
            (prompt, images)
        };
        self.refresh();
        let (tx, rx) = mpsc::channel();
        api::send_async(HttpApiClient::from_env(), prompt, images, move |result| {
            let _ = tx.send(result.map(|r| r.text).map_err(|e| e.to_string()));
        });
        let ui = self.clone();
        glib::timeout_add_local(Duration::from_millis(100), move || {
            let result = match rx.try_recv() {
                Ok(result) => result,
                Err(mpsc::TryRecvError::Empty) => return glib::ControlFlow::Continue,
                Err(mpsc::TryRecvError::Disconnected) => Err("Send failed".into()),
            };
            {
                let mut dock = ui.dock.borrow_mut();
                let dock = &mut *dock;
                let state = &mut dock.state;
                state.complete_send(result);
                state.hidden = false;
                // Passing through the panel stores Response as the tab to
                // reopen, even if the user collapsed it while waiting.
                state.expand();
                state.set_tab(Tab::Response);
                state.collapse();
                dock.scroll = 0.0;
            }
            ui.fit_to_state();
            glib::ControlFlow::Break
        });
    }

    fn capture(&self) {
        if !self.dock.borrow_mut().state.arm_capture() {
            return;
        }
        // The window manager places a re-shown window anew, so put it back
        // where it was afterwards.
        let (x, y) = self.window.position();
        self.window.hide();
        let ui = self.clone();
        // Give the compositor time to remove the dock before the screen is read.
        glib::timeout_add_local_once(Duration::from_millis(250), move || {
            ui.dock.borrow_mut().state.start_capture();
            capture::select_area(move |result| {
                ui.window.move_(x, y);
                ui.window.show();
                {
                    let mut dock = ui.dock.borrow_mut();
                    match result {
                        Ok(bytes) => {
                            dock.state.finish_capture();
                            dock.state.add_image(format!(
                                "data:image/png;base64,{}",
                                STANDARD.encode(bytes)
                            ));
                        }
                        Err(error) => {
                            eprintln!("[b2stealth] Capture failed: {error}");
                            dock.state.cancel_capture();
                        }
                    }
                }
                ui.refresh();
            });
        });
    }
}

fn edge_cursor(edge: gdk::WindowEdge) -> gdk::CursorType {
    match edge {
        gdk::WindowEdge::NorthWest => gdk::CursorType::TopLeftCorner,
        gdk::WindowEdge::North => gdk::CursorType::TopSide,
        gdk::WindowEdge::NorthEast => gdk::CursorType::TopRightCorner,
        gdk::WindowEdge::West => gdk::CursorType::LeftSide,
        gdk::WindowEdge::East => gdk::CursorType::RightSide,
        gdk::WindowEdge::SouthWest => gdk::CursorType::BottomLeftCorner,
        gdk::WindowEdge::South => gdk::CursorType::BottomSide,
        _ => gdk::CursorType::BottomRightCorner,
    }
}

/// Makes the window see-through where the dock draws nothing, falling back
/// to a solid dock when no compositor is running.
fn use_transparency(ui: &Ui) {
    let window = &ui.window;
    window.set_app_paintable(true);
    window.connect_draw(|_, cr| {
        if cr.save().is_ok() {
            cr.set_operator(gtk::cairo::Operator::Source);
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.0);
            let _ = cr.paint();
            let _ = cr.restore();
        }
        glib::Propagation::Proceed
    });
    let Some(screen) = gdk::Screen::default() else {
        ui.dock.borrow_mut().opaque = true;
        return;
    };
    let visual = screen.rgba_visual();
    if let Some(visual) = visual.as_ref() {
        window.set_visual(Some(visual));
    }
    let has_alpha = visual.is_some();
    ui.dock.borrow_mut().opaque = !has_alpha || !screen.is_composited();
    let ui = ui.clone();
    screen.connect_composited_changed(move |screen| {
        ui.dock.borrow_mut().opaque = !has_alpha || !screen.is_composited();
        ui.refresh();
    });
}

fn connect_pointer(ui: &Ui) {
    let area = &ui.area;
    area.add_events(
        gdk::EventMask::BUTTON_PRESS_MASK
            | gdk::EventMask::BUTTON_RELEASE_MASK
            | gdk::EventMask::POINTER_MOTION_MASK
            | gdk::EventMask::SCROLL_MASK,
    );
    // The control under the press; a click acts only if released on it too.
    let pressed: Rc<Cell<Option<Action>>> = Rc::default();
    {
        let ui = ui.clone();
        let pressed = pressed.clone();
        area.connect_button_press_event(move |area, event| {
            if event.button() != 1 || event.event_type() != gdk::EventType::ButtonPress {
                return glib::Propagation::Proceed;
            }
            let (x, y) = event.position();
            let (w, h) = ui.size();
            let (root_x, root_y) = event.root();
            let (root_x, root_y) = (root_x as i32, root_y as i32);
            let (edge, action) = {
                let dock = ui.dock.borrow();
                let edge = dock.resize_edge(x, y, w, h);
                (edge, dock.hit_test(&area.pango_context(), x, y, w, h))
            };
            // As on Windows, a button acts on release; anywhere else moves the dock.
            pressed.set(None);
            if let Some(edge) = edge {
                ui.window
                    .begin_resize_drag(edge, 1, root_x, root_y, event.time());
            } else if action == Action::Drag {
                ui.window.begin_move_drag(1, root_x, root_y, event.time());
            } else {
                pressed.set(Some(action));
            }
            glib::Propagation::Stop
        });
    }
    {
        let ui = ui.clone();
        area.connect_button_release_event(move |area, event| {
            if event.button() != 1 {
                return glib::Propagation::Proceed;
            }
            let (x, y) = event.position();
            let (w, h) = ui.size();
            let action = {
                let dock = ui.dock.borrow();
                if dock.resize_edge(x, y, w, h).is_some() {
                    Action::Drag
                } else {
                    dock.hit_test(&area.pango_context(), x, y, w, h)
                }
            };
            if pressed.take() == Some(action) {
                ui.perform(action);
            }
            glib::Propagation::Stop
        });
    }
    {
        let ui = ui.clone();
        let shown = Cell::new(None);
        area.connect_motion_notify_event(move |area, event| {
            let (x, y) = event.position();
            let (w, h) = ui.size();
            let edge = ui.dock.borrow().resize_edge(x, y, w, h);
            if shown.replace(edge) != edge {
                if let Some(surface) = area.window() {
                    let cursor = edge.and_then(|edge| {
                        gdk::Cursor::for_display(&surface.display(), edge_cursor(edge))
                    });
                    surface.set_cursor(cursor.as_ref());
                }
            }
            glib::Propagation::Proceed
        });
    }
    {
        let ui = ui.clone();
        area.connect_scroll_event(move |area, event| {
            let delta = match event.direction() {
                gdk::ScrollDirection::Up => -SCROLL_STEP,
                gdk::ScrollDirection::Down => SCROLL_STEP,
                _ => return glib::Propagation::Proceed,
            };
            let (w, h) = ui.size();
            ui.dock
                .borrow_mut()
                .scroll_by(&area.pango_context(), delta, w, h);
            area.queue_draw();
            glib::Propagation::Stop
        });
    }
}

pub fn run() {
    if let Err(error) = gtk::init() {
        eprintln!("Unable to start GTK: {error}");
        return;
    }
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title("B2Stealth");
    window.set_decorated(false);
    window.set_keep_above(true);
    // Like the Windows tool window: no taskbar entry, and clicking the dock
    // leaves the keyboard focus in the app underneath.
    window.set_skip_taskbar_hint(true);
    window.set_skip_pager_hint(true);
    window.set_accept_focus(false);
    window.set_focus_on_map(false);
    window.set_default_size(PILL_SIZE.0, PILL_SIZE.1);
    window.connect_delete_event(|_, _| {
        gtk::main_quit();
        glib::Propagation::Proceed
    });

    let area = gtk::DrawingArea::new();
    area.set_size_request(PILL_SIZE.0, PILL_SIZE.1);
    window.add(&area);
    let ui = Ui {
        window: window.clone(),
        area: area.clone(),
        dock: Rc::new(RefCell::new(Dock::new())),
    };
    use_transparency(&ui);

    {
        let dock = ui.dock.clone();
        area.connect_draw(move |area, cr| {
            let (w, h) = (
                f64::from(area.allocated_width()),
                f64::from(area.allocated_height()),
            );
            dock.borrow().draw(cr, &area.pango_context(), w, h);
            glib::Propagation::Stop
        });
    }
    {
        let ui = ui.clone();
        area.connect_size_allocate(move |_, allocation| {
            {
                let mut dock = ui.dock.borrow_mut();
                let (w, h) = (allocation.width(), allocation.height());
                if dock.expanded() && w >= MIN_PANEL_SIZE.0 && h >= MIN_PANEL_SIZE.1 {
                    dock.panel_size = (w, h);
                }
            }
            ui.refresh();
        });
    }
    connect_pointer(&ui);

    // Text dropped anywhere on the dock joins the buffer. No highlight, so
    // the dock stays as faint during a drag as it does on Windows.
    window.drag_dest_set(
        gtk::DestDefaults::MOTION | gtk::DestDefaults::DROP,
        &[],
        gdk::DragAction::COPY,
    );
    window.drag_dest_add_text_targets();
    {
        let ui = ui.clone();
        window.connect_drag_data_received(move |_, _, _, _, data, _, _| {
            if let Some(text) = data.text() {
                let text = text.trim();
                if !text.is_empty() {
                    ui.dock.borrow_mut().state.add_text(text.to_string());
                    ui.refresh();
                }
            }
        });
    }

    if let Some(monitor) = gdk::Display::default().and_then(|display| display.primary_monitor()) {
        let area = monitor.workarea();
        window.move_(
            area.x() + (area.width() - PILL_SIZE.0 - 20).max(0),
            area.y() + ((area.height() - PILL_SIZE.1) / 2).max(0),
        );
    }
    window.show_all();
    gtk::main();
}
