// Application state machine

use crate::buffer::{BufferStore, ImageBufferStore};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tab {
    Buffer,
    Response,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DockState {
    Collapsed,
    Expanded { active_tab: Tab },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SendState {
    Idle,
    Sending,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CaptureMode {
    Idle,
    Armed,
    Running,
}

pub struct AppState {
    pub dock_state: DockState,
    pub send_state: SendState,
    pub capture_mode: CaptureMode,
    pub buffer: BufferStore,
    pub image_buffer: ImageBufferStore,
    pub last_response: Option<String>,
    pub hidden: bool,
    last_tab: Tab,
    hidden_before_capture: Option<bool>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            dock_state: DockState::Collapsed,
            send_state: SendState::Idle,
            capture_mode: CaptureMode::Idle,
            buffer: BufferStore::new(),
            image_buffer: ImageBufferStore::new(),
            last_response: None,
            hidden: false,
            last_tab: Tab::Buffer,
            hidden_before_capture: None,
        }
    }

    /// Toggle between Collapsed and Expanded states.
    /// When expanding, restores the last active tab (default: Buffer).
    pub fn toggle_expand(&mut self) {
        match self.dock_state {
            DockState::Collapsed => {
                self.dock_state = DockState::Expanded {
                    active_tab: self.last_tab,
                };
            }
            DockState::Expanded { active_tab } => {
                self.last_tab = active_tab;
                self.dock_state = DockState::Collapsed;
            }
        }
    }

    /// Toggle visibility of all UI elements except the toggle button itself.
    pub fn toggle_hidden(&mut self) {
        self.hidden = !self.hidden;
    }

    /// Force collapse the dock.
    pub fn collapse(&mut self) {
        if let DockState::Expanded { active_tab } = self.dock_state {
            self.last_tab = active_tab;
        }
        self.dock_state = DockState::Collapsed;
    }

    /// Force expand the dock, restoring the last active tab.
    pub fn expand(&mut self) {
        self.dock_state = DockState::Expanded {
            active_tab: self.last_tab,
        };
    }

    /// Set the active tab. Only has effect when expanded.
    pub fn set_tab(&mut self, tab: Tab) {
        if let DockState::Expanded { ref mut active_tab } = self.dock_state {
            *active_tab = tab;
            self.last_tab = tab;
        }
    }

    /// Start sending if Idle and buffer has entries. Returns true on success.
    pub fn start_send(&mut self) -> bool {
        if self.send_state == SendState::Idle && self.has_buffered_items() {
            self.send_state = SendState::Sending;
            true
        } else {
            false
        }
    }

    pub fn arm_capture(&mut self) -> bool {
        if self.capture_mode == CaptureMode::Idle {
            self.capture_mode = CaptureMode::Armed;
            self.hidden_before_capture = Some(self.hidden);
            self.hidden = true;
            true
        } else {
            false
        }
    }

    pub fn start_capture(&mut self) {
        self.capture_mode = CaptureMode::Running;
    }

    pub fn finish_capture(&mut self) {
        self.capture_mode = CaptureMode::Idle;
        self.restore_hidden_after_capture();
    }

    pub fn cancel_capture(&mut self) {
        self.capture_mode = CaptureMode::Idle;
        self.restore_hidden_after_capture();
    }

    fn restore_hidden_after_capture(&mut self) {
        if let Some(hidden) = self.hidden_before_capture.take() {
            self.hidden = hidden;
        }
    }

    /// Complete a send operation. Sets state back to Idle and stores result.
    pub fn complete_send(&mut self, result: Result<String, String>) {
        self.send_state = SendState::Idle;
        match result {
            Ok(response) => self.last_response = Some(response),
            Err(error) => self.last_response = Some(error),
        }
    }

    /// Add text to the buffer. Returns the entry ID.
    pub fn add_text(&mut self, text: String) -> usize {
        self.buffer.add(text)
    }

    /// Add an image Data URL to the buffer. Returns the entry ID.
    pub fn add_image(&mut self, data_url: String) -> usize {
        let label = format!("Image {}", self.image_buffer.len() + 1);
        self.image_buffer.add(data_url, label)
    }

    /// Remove an entry by ID. Returns the removed text if found.
    pub fn remove_entry(&mut self, id: usize) -> Option<String> {
        self.buffer.remove(id)
    }

    /// Remove an image entry by ID.
    pub fn remove_image_entry(&mut self, id: usize) -> bool {
        self.image_buffer.remove(id).is_some()
    }

    /// Clear all buffer entries.
    pub fn clear_buffer(&mut self) {
        self.buffer.clear();
        self.image_buffer.clear();
    }

    pub fn has_buffered_items(&self) -> bool {
        !self.buffer.is_empty() || !self.image_buffer.is_empty()
    }

    pub fn image_count(&self) -> usize {
        self.image_buffer.len()
    }

    /// Returns the window size for the current dock state.
    pub fn window_size(&self) -> (i32, i32) {
        match self.dock_state {
            DockState::Collapsed => (272, 50),
            DockState::Expanded { .. } => (500, 700),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_initial_state() {
        let app = AppState::new();
        assert_eq!(app.dock_state, DockState::Collapsed);
        assert_eq!(app.send_state, SendState::Idle);
        assert_eq!(app.capture_mode, CaptureMode::Idle);
        assert!(app.buffer.is_empty());
        assert!(app.image_buffer.is_empty());
        assert!(app.last_response.is_none());
        assert!(!app.hidden);
    }

    #[test]
    fn test_toggle_expand_from_collapsed() {
        let mut app = AppState::new();
        app.toggle_expand();
        assert_eq!(
            app.dock_state,
            DockState::Expanded {
                active_tab: Tab::Buffer
            }
        );
    }

    #[test]
    fn test_toggle_expand_from_expanded() {
        let mut app = AppState::new();
        app.toggle_expand(); // Collapsed → Expanded
        app.toggle_expand(); // Expanded → Collapsed
        assert_eq!(app.dock_state, DockState::Collapsed);
    }

    #[test]
    fn test_collapse_when_expanded() {
        let mut app = AppState::new();
        app.expand();
        app.collapse();
        assert_eq!(app.dock_state, DockState::Collapsed);
    }

    #[test]
    fn test_collapse_preserves_tab_for_next_expand() {
        let mut app = AppState::new();
        app.expand();
        app.set_tab(Tab::Response);
        app.collapse();
        app.expand();
        assert_eq!(
            app.dock_state,
            DockState::Expanded {
                active_tab: Tab::Response
            }
        );
    }

    #[test]
    fn test_collapse_when_already_collapsed() {
        let mut app = AppState::new();
        app.collapse();
        assert_eq!(app.dock_state, DockState::Collapsed);
    }

    #[test]
    fn test_set_tab_when_expanded() {
        let mut app = AppState::new();
        app.expand();
        app.set_tab(Tab::Response);
        assert_eq!(
            app.dock_state,
            DockState::Expanded {
                active_tab: Tab::Response
            }
        );
    }

    #[test]
    fn test_set_tab_when_collapsed() {
        let mut app = AppState::new();
        app.set_tab(Tab::Response);
        // Should be no-op when collapsed
        assert_eq!(app.dock_state, DockState::Collapsed);
    }

    #[test]
    fn test_start_send_with_entries() {
        let mut app = AppState::new();
        app.add_text("something".to_string());
        assert!(app.start_send());
        assert_eq!(app.send_state, SendState::Sending);
    }

    #[test]
    fn test_start_send_with_image() {
        let mut app = AppState::new();
        app.add_image("data:image/png;base64,abc".to_string());
        assert!(app.start_send());
        assert_eq!(app.send_state, SendState::Sending);
    }

    #[test]
    fn test_arm_capture_hides_bar_until_finish() {
        let mut app = AppState::new();
        assert!(app.arm_capture());
        assert!(app.hidden);
        app.finish_capture();
        assert!(!app.hidden);
    }

    #[test]
    fn test_cancel_capture_restores_previous_hidden_state() {
        let mut app = AppState::new();
        app.toggle_hidden();
        assert!(app.arm_capture());
        assert!(app.hidden);
        app.cancel_capture();
        assert!(app.hidden);
    }

    #[test]
    fn test_start_send_empty_buffer() {
        let mut app = AppState::new();
        assert!(!app.start_send());
        assert_eq!(app.send_state, SendState::Idle);
    }

    #[test]
    fn test_start_send_while_sending() {
        let mut app = AppState::new();
        app.add_text("data".to_string());
        app.start_send();
        assert!(!app.start_send());
        assert_eq!(app.send_state, SendState::Sending);
    }

    #[test]
    fn test_complete_send_success() {
        let mut app = AppState::new();
        app.add_text("data".to_string());
        app.start_send();
        app.complete_send(Ok("response text".to_string()));
        assert_eq!(app.send_state, SendState::Idle);
        assert_eq!(app.last_response, Some("response text".to_string()));
    }

    #[test]
    fn test_complete_send_error() {
        let mut app = AppState::new();
        app.add_text("data".to_string());
        app.start_send();
        app.complete_send(Err("network error".to_string()));
        assert_eq!(app.send_state, SendState::Idle);
        assert_eq!(app.last_response, Some("network error".to_string()));
    }

    #[test]
    fn test_add_text() {
        let mut app = AppState::new();
        let id = app.add_text("hello world".to_string());
        assert_eq!(app.buffer.len(), 1);
        assert_eq!(app.buffer.get(id).unwrap().text, "hello world");
    }

    #[test]
    fn test_add_image() {
        let mut app = AppState::new();
        let id = app.add_image("data:image/png;base64,abc".to_string());
        assert_eq!(app.image_count(), 1);
        let entry = app.image_buffer.get(id).expect("image should exist");
        assert_eq!(entry.data_url, "data:image/png;base64,abc");
        assert_eq!(entry.label, "Image 1");
    }

    #[test]
    fn test_remove_entry() {
        let mut app = AppState::new();
        let id = app.add_text("removable".to_string());
        let removed = app.remove_entry(id);
        assert_eq!(removed, Some("removable".to_string()));
        assert!(app.buffer.is_empty());
    }

    #[test]
    fn test_clear_buffer() {
        let mut app = AppState::new();
        app.add_text("a".to_string());
        app.add_text("b".to_string());
        app.add_image("data:image/png;base64,c".to_string());
        app.clear_buffer();
        assert!(app.buffer.is_empty());
        assert!(app.image_buffer.is_empty());
    }

    #[test]
    fn test_window_size_collapsed() {
        let app = AppState::new();
        assert_eq!(app.window_size(), (272, 50));
    }

    #[test]
    fn test_window_size_expanded() {
        let mut app = AppState::new();
        app.expand();
        assert_eq!(app.window_size(), (500, 700));
    }
}
