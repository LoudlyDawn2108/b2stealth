//! GTK 3 front end for Linux/X11.
use std::{cell::RefCell, rc::Rc, sync::mpsc, time::Duration};

use base64::{engine::general_purpose::STANDARD, Engine};
use gtk::{gdk, glib, prelude::*};

use crate::{
    api::{self, HttpApiClient},
    app::{AppState, DockState},
};

type Shared = Rc<RefCell<AppState>>;

const PILL_SIZE: (i32, i32) = (272, 50);
const PANEL_SIZE: (i32, i32) = (500, 300);
// Match the resting Windows palette in ui.rs.
const DOCK_CSS: &str = "
    @define-color dock_text rgba(140, 140, 140, 0.13);
    @define-color dock_secondary rgba(166, 166, 166, 0.09);
    @define-color dock_accent rgba(153, 153, 153, 0.09);
    #b2stealth-window { background: transparent; }
    .b2stealth-dock {
        background-color: rgba(235, 235, 235, 0.035);
        border: 1px solid transparent;
        border-radius: 12px;
        padding: 7px;
        color: @dock_text;
    }
    .b2stealth-dock.pill {
        border-radius: 25px;
        padding: 6px 8px;
    }
    .b2stealth-dock label, .b2stealth-dock entry, .b2stealth-dock textview text {
        color: @dock_text;
        text-shadow: none;
    }
    .b2stealth-dock button image {
        color: rgb(140, 140, 140);
        opacity: 0.13;
        -gtk-icon-shadow: none;
    }
    .b2stealth-dock button, .b2stealth-dock entry,
    .b2stealth-dock notebook, .b2stealth-dock notebook header,
    .b2stealth-dock notebook tabs, .b2stealth-dock notebook tab,
    .b2stealth-dock notebook stack, .b2stealth-dock scrolledwindow,
    .b2stealth-dock viewport, .b2stealth-dock textview,
    .b2stealth-dock textview text, .b2stealth-dock scrollbar,
    .b2stealth-dock scrollbar trough {
        background: transparent;
        border-color: transparent;
        box-shadow: none;
        text-shadow: none;
    }
    .b2stealth-dock button {
        background-color: rgba(179, 179, 179, 0.01);
        border-color: rgba(153, 153, 153, 0.08);
        color: @dock_text;
    }
    .b2stealth-dock button:disabled label {
        color: rgba(128, 128, 128, 0.06);
    }
    .b2stealth-dock button:hover, .b2stealth-dock button:active {
        background-color: rgba(128, 128, 128, 0.05);
    }
    .b2stealth-dock entry {
        border-color: rgba(153, 153, 153, 0.08);
        caret-color: @dock_text;
    }
    .b2stealth-dock .input-hint,
    .b2stealth-dock notebook tab label {
        color: @dock_secondary;
    }
    .b2stealth-dock notebook tab:checked {
        border-bottom-color: @dock_accent;
    }
    .b2stealth-dock notebook tab:checked label {
        color: @dock_text;
    }
    .b2stealth-dock entry selection, .b2stealth-dock textview text selection,
    .b2stealth-dock scrollbar slider {
        background: @dock_accent;
        border-color: transparent;
        box-shadow: none;
    }
    .b2stealth-dock entry selection, .b2stealth-dock textview text selection {
        color: @dock_text;
    }
    .b2stealth-dock button:focus, .b2stealth-dock entry:focus {
        outline: 1px solid @dock_accent;
    }
    .b2stealth-dock .dock-controls button { padding: 2px 5px; min-width: 0; min-height: 26px; }
    .b2stealth-dock .grip {
        color: @dock_secondary;
        border: 1px dashed rgba(153, 153, 153, 0.08);
        border-radius: 12px;
        padding: 3px 6px;
    }
    .b2stealth-dock.opaque { background-color: #222933; }
    .b2stealth-dock.opaque label, .b2stealth-dock.opaque button image,
    .b2stealth-dock.opaque entry, .b2stealth-dock.opaque textview text {
        color: #b7bcc3;
    }
    .b2stealth-dock.opaque button image { opacity: 1; }
    .b2stealth-dock.opaque entry { caret-color: #b7bcc3; }
";

fn style_dock(window: &gtk::Window, root: &gtk::Box) {
    window.set_widget_name("b2stealth-window");
    window.set_decorated(false);
    if let Some(screen) = gdk::Screen::default() {
        let visual = screen.rgba_visual();
        if let Some(visual) = visual.as_ref() {
            window.set_visual(Some(visual));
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
        }
        if visual.is_none() || !screen.is_composited() {
            root.style_context().add_class("opaque");
        }
        let root = root.downgrade();
        screen.connect_composited_changed(move |screen| {
            if let Some(root) = root.upgrade() {
                let style = root.style_context();
                if visual.is_some() && screen.is_composited() {
                    style.remove_class("opaque");
                } else {
                    style.add_class("opaque");
                }
            }
        });
        let css = gtk::CssProvider::new();
        match css.load_from_data(DOCK_CSS.as_bytes()) {
            Ok(()) => gtk::StyleContext::add_provider_for_screen(
                &screen,
                &css,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            ),
            Err(error) => eprintln!("Unable to style the dock: {error}"),
        }
    }
    root.style_context().add_class("b2stealth-dock");
    root.style_context().add_class("pill");
}

fn drag_handle(window: &gtk::Window, label: &str, resize: bool) -> gtk::EventBox {
    let handle = gtk::EventBox::new();
    let label = gtk::Label::new(Some(label));
    label.style_context().add_class("grip");
    handle.add(&label);
    handle.set_tooltip_text(Some(if resize {
        "Drag to resize the panel"
    } else {
        "Drop text here, or drag this handle to move the dock"
    }));
    let window = window.downgrade();
    handle.connect_button_press_event(move |_, event| {
        if event.button() != 1 {
            return glib::Propagation::Proceed;
        }
        let Some(window) = window.upgrade() else {
            return glib::Propagation::Proceed;
        };
        let (x, y) = event.root();
        if resize {
            window.begin_resize_drag(
                gdk::WindowEdge::SouthEast,
                1,
                x as i32,
                y as i32,
                event.time(),
            );
        } else {
            window.begin_move_drag(1, x as i32, y as i32, event.time());
        }
        glib::Propagation::Stop
    });
    handle
}

fn refresh(list: &gtk::Box, state: &Shared) {
    for child in list.children() {
        list.remove(&child);
    }
    let entries: Vec<_> = state
        .borrow()
        .buffer
        .entries()
        .iter()
        .map(|e| (e.id, e.text.clone()))
        .collect();
    let images: Vec<_> = state
        .borrow()
        .image_buffer
        .entries()
        .iter()
        .map(|e| (e.id, e.label.clone()))
        .collect();
    for (id, text, image) in entries
        .into_iter()
        .map(|(id, text)| (id, text, false))
        .chain(images.into_iter().map(|(id, label)| (id, label, true)))
    {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let label = gtk::Label::new(Some(&text));
        label.set_line_wrap(true);
        label.set_xalign(0.0);
        label.set_selectable(true);
        row.pack_start(&label, true, true, 0);
        let remove = gtk::Button::with_label("×");
        let state = state.clone();
        let refresh_list = list.clone();
        remove.connect_clicked(move |_| {
            if image {
                state.borrow_mut().remove_image_entry(id);
            } else {
                state.borrow_mut().remove_entry(id);
            }
            refresh(&refresh_list, &state);
        });
        row.pack_end(&remove, false, false, 0);
        list.pack_start(&row, false, false, 0);
    }
    list.show_all();
}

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
fn select_area(done: impl FnOnce(Result<Vec<u8>, String>) + 'static) {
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

pub fn run() {
    if let Err(error) = gtk::init() {
        eprintln!("Unable to start GTK: {error}");
        return;
    }
    let state = Rc::new(RefCell::new(AppState::new()));
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title("B2Stealth");
    window.set_default_size(PILL_SIZE.0, PILL_SIZE.1);
    window.set_keep_above(true);
    window.connect_delete_event(|_, _| {
        gtk::main_quit();
        glib::Propagation::Proceed
    });

    let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
    style_dock(&window, &root);
    root.set_size_request(PILL_SIZE.0, PILL_SIZE.1);
    window.add(&root);
    let controls = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    controls.style_context().add_class("dock-controls");
    root.pack_start(&controls, false, false, 0);
    let clear = gtk::Button::with_label("Clear");
    let capture = gtk::Button::from_icon_name(Some("camera-photo-symbolic"), gtk::IconSize::Button);
    capture.set_tooltip_text(Some("Capture area"));
    let send = gtk::Button::with_label("Send");
    let toggle = gtk::Button::with_label("Expand");
    let quit = gtk::Button::with_label("×");
    quit.set_tooltip_text(Some("Quit B2Stealth"));
    quit.connect_clicked(|_| gtk::main_quit());
    controls.pack_start(&drag_handle(&window, "Drop text", false), true, true, 0);
    for button in [&clear, &capture, &toggle, &quit] {
        controls.pack_start(button, false, false, 0);
    }

    let expanded = gtk::Box::new(gtk::Orientation::Vertical, 6);
    root.pack_start(&expanded, true, true, 0);
    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let status = gtk::Label::new(None);
    status.set_xalign(0.0);
    status.set_ellipsize(gtk::pango::EllipsizeMode::End);
    footer.pack_start(&send, false, false, 0);
    footer.pack_start(&status, true, true, 0);
    footer.pack_end(&drag_handle(&window, "◢", true), false, false, 0);

    let notebook = gtk::Notebook::new();
    expanded.pack_start(&notebook, true, true, 0);
    let list = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let scroll = gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    scroll.add(&list);
    notebook.append_page(&scroll, Some(&gtk::Label::new(Some("Buffer"))));
    let response = gtk::TextView::new();
    response.set_editable(false);
    response.set_wrap_mode(gtk::WrapMode::WordChar);
    let response_scroll =
        gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    response_scroll.add(&response);
    notebook.append_page(&response_scroll, Some(&gtk::Label::new(Some("Response"))));
    let input = gtk::Entry::new();
    let input_area = gtk::Overlay::new();
    input_area.add(&input);
    // GTK 3's built-in placeholder drops the foreground alpha.
    let hint = gtk::Label::new(Some("Type or drop text here, then press Enter"));
    hint.style_context().add_class("input-hint");
    hint.set_halign(gtk::Align::Start);
    hint.set_margin_start(10);
    hint.set_ellipsize(gtk::pango::EllipsizeMode::End);
    input_area.add_overlay(&hint);
    input_area.set_overlay_pass_through(&hint, true);
    hint.set_no_show_all(true);
    hint.show();
    let update_hint = move |input: &gtk::Entry| {
        hint.set_visible(input.text().is_empty() && !input.has_focus());
    };
    input.connect_changed(update_hint.clone());
    input.connect_has_focus_notify(update_hint);
    expanded.pack_start(&input_area, false, false, 0);
    expanded.pack_start(&footer, false, false, 0);

    {
        let window = window.downgrade();
        let root = root.downgrade();
        let expanded = expanded.downgrade();
        let state = state.clone();
        let panel_size = std::cell::Cell::new(PANEL_SIZE);
        toggle.connect_clicked(move |toggle| {
            let (Some(window), Some(root), Some(expanded)) =
                (window.upgrade(), root.upgrade(), expanded.upgrade())
            else {
                return;
            };
            let (old_width, old_height) = window.size();
            let (x, y) = window.position();
            let opening = {
                let mut state = state.borrow_mut();
                state.toggle_expand();
                matches!(state.dock_state, DockState::Expanded { .. })
            };
            let size = if opening {
                root.style_context().remove_class("pill");
                root.set_size_request(350, 300);
                expanded.show();
                toggle.set_label("Collapse");
                panel_size.get()
            } else {
                if old_width >= 350 && old_height >= 300 {
                    panel_size.set((old_width, old_height));
                }
                expanded.hide();
                root.style_context().add_class("pill");
                root.set_size_request(PILL_SIZE.0, PILL_SIZE.1);
                toggle.set_label("Expand");
                PILL_SIZE
            };
            let mut x = x + old_width - size.0;
            let mut y = y;
            if let Some(monitor) = window
                .window()
                .and_then(|surface| surface.display().monitor_at_window(&surface))
            {
                let area = monitor.workarea();
                x = x.clamp(area.x(), area.x() + (area.width() - size.0).max(0));
                y = y.clamp(area.y(), area.y() + (area.height() - size.1).max(0));
            }
            // Let GTK apply the new child sizes before sending the window resize.
            let state = state.clone();
            glib::idle_add_local_once(move || {
                if matches!(state.borrow().dock_state, DockState::Expanded { .. }) == opening {
                    window.resize(size.0, size.1);
                    window.move_(x, y);
                }
            });
        });
    }
    {
        let state = state.clone();
        let list = list.clone();
        input.connect_activate(move |entry| {
            let text = entry.text().to_string();
            if !text.trim().is_empty() {
                state.borrow_mut().add_text(text);
                entry.set_text("");
                refresh(&list, &state);
            }
        });
    }
    window.drag_dest_set(gtk::DestDefaults::ALL, &[], gdk::DragAction::COPY);
    window.drag_dest_add_text_targets();
    {
        let state = state.clone();
        let list = list.clone();
        window.connect_drag_data_received(move |_, _, _, _, data, _, _| {
            if let Some(text) = data.text() {
                if !text.trim().is_empty() {
                    state.borrow_mut().add_text(text.to_string());
                    refresh(&list, &state);
                }
            }
        });
    }
    {
        let state = state.clone();
        let list = list.clone();
        clear.connect_clicked(move |_| {
            state.borrow_mut().clear_buffer();
            refresh(&list, &state);
        });
    }
    {
        let state = state.clone();
        let status = status.clone();
        let response = response.clone();
        let notebook = notebook.clone();
        let send = send.clone();
        send.clone().connect_clicked(move |_| {
            let (prompt, images) = {
                let mut state = state.borrow_mut();
                if !state.start_send() {
                    return;
                }
                (
                    state
                        .buffer
                        .entries()
                        .iter()
                        .map(|e| e.text.as_str())
                        .collect::<Vec<_>>()
                        .join("\n----\n"),
                    state
                        .image_buffer
                        .entries()
                        .iter()
                        .map(|e| e.data_url.clone())
                        .collect::<Vec<_>>(),
                )
            };
            send.set_sensitive(false);
            status.set_text("Sending…");
            let (tx, rx) = mpsc::channel();
            api::send_async(HttpApiClient::from_env(), prompt, images, move |result| {
                let _ = tx.send(result.map(|r| r.text).map_err(|e| e.to_string()));
            });
            let state = state.clone();
            let status = status.clone();
            let response = response.clone();
            let notebook = notebook.clone();
            let send = send.clone();
            glib::timeout_add_local(Duration::from_millis(100), move || match rx.try_recv() {
                Ok(result) => {
                    state.borrow_mut().complete_send(result.clone());
                    if let Some(buffer) = response.buffer() {
                        buffer.set_text(&result.unwrap_or_else(|e| e));
                    }
                    notebook.set_current_page(Some(1));
                    status.set_text("");
                    send.set_sensitive(true);
                    glib::ControlFlow::Break
                }
                Err(mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
                Err(_) => {
                    state.borrow_mut().complete_send(Err("Send failed".into()));
                    status.set_text("Send failed");
                    send.set_sensitive(true);
                    glib::ControlFlow::Break
                }
            });
        });
    }
    {
        let window = window.clone();
        let state = state.clone();
        let list = list.clone();
        let status = status.clone();
        capture.connect_clicked(move |capture| {
            // The window manager places a re-shown window anew, so put it back
            // where it was afterwards.
            let (x, y) = window.position();
            window.hide();
            let window = window.clone();
            let state = state.clone();
            let list = list.clone();
            let status = status.clone();
            let capture = capture.clone();
            // Give the compositor time to remove the dock before the screen is read.
            glib::timeout_add_local_once(Duration::from_millis(250), move || {
                select_area(move |result| {
                    window.move_(x, y);
                    window.show();
                    match result {
                        Ok(bytes) => {
                            state.borrow_mut().add_image(format!(
                                "data:image/png;base64,{}",
                                STANDARD.encode(bytes)
                            ));
                            refresh(&list, &state);
                            status.set_text("Captured");
                            capture.set_tooltip_text(Some("Capture area"));
                        }
                        Err(e) => {
                            status.set_text(&e);
                            capture.set_tooltip_text(Some(&e));
                        }
                    }
                });
            });
        });
    }
    expanded.show_all();
    expanded.hide();
    expanded.set_no_show_all(true);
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
