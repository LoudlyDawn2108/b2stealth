// Buffer storage

pub struct BufferEntry {
    pub id: usize,
    pub text: String,
}

pub struct ImageBufferEntry {
    pub id: usize,
    pub data_url: String,
    pub label: String,
}

pub struct BufferStore {
    entries: Vec<BufferEntry>,
    next_id: usize,
}

pub struct ImageBufferStore {
    entries: Vec<ImageBufferEntry>,
    next_id: usize,
}

impl BufferStore {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            next_id: 0,
        }
    }

    /// Adds text to the buffer and returns the entry ID.
    pub fn add(&mut self, text: String) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        self.entries.push(BufferEntry { id, text });
        id
    }

    /// Removes an entry by ID, returning the removed text if found.
    pub fn remove(&mut self, id: usize) -> Option<String> {
        if let Some(pos) = self.entries.iter().position(|e| e.id == id) {
            Some(self.entries.remove(pos).text)
        } else {
            None
        }
    }

    /// Clears all entries from the buffer.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Returns a slice of all buffer entries.
    pub fn entries(&self) -> &[BufferEntry] {
        &self.entries
    }

    /// Returns the number of entries in the buffer.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns true if the buffer has no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns a reference to an entry by ID, if it exists.
    pub fn get(&self, id: usize) -> Option<&BufferEntry> {
        self.entries.iter().find(|e| e.id == id)
    }
}

impl ImageBufferStore {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            next_id: 0,
        }
    }

    /// Adds an image Data URL to the buffer and returns the entry ID.
    pub fn add(&mut self, data_url: String, label: String) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        self.entries.push(ImageBufferEntry {
            id,
            data_url,
            label,
        });
        id
    }

    /// Removes an image by ID, returning the removed entry if found.
    pub fn remove(&mut self, id: usize) -> Option<ImageBufferEntry> {
        self.entries
            .iter()
            .position(|e| e.id == id)
            .map(|pos| self.entries.remove(pos))
    }

    /// Clears all image entries from the buffer.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Returns a slice of all image buffer entries.
    pub fn entries(&self) -> &[ImageBufferEntry] {
        &self.entries
    }

    /// Returns the number of image entries in the buffer.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns true if the image buffer has no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns a reference to an image entry by ID, if it exists.
    pub fn get(&self, id: usize) -> Option<&ImageBufferEntry> {
        self.entries.iter().find(|e| e.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_is_empty() {
        let store = BufferStore::new();
        assert!(store.is_empty());
        assert_eq!(store.len(), 0);
    }

    #[test]
    fn test_add_single() {
        let mut store = BufferStore::new();
        let id = store.add("hello".to_string());
        assert_eq!(store.len(), 1);
        let entry = store.get(id).expect("entry should exist");
        assert_eq!(entry.text, "hello");
    }

    #[test]
    fn test_add_multiple() {
        let mut store = BufferStore::new();
        let id1 = store.add("first".to_string());
        let id2 = store.add("second".to_string());
        let id3 = store.add("third".to_string());
        assert_eq!(store.len(), 3);
        assert_eq!(store.get(id1).unwrap().text, "first");
        assert_eq!(store.get(id2).unwrap().text, "second");
        assert_eq!(store.get(id3).unwrap().text, "third");
    }

    #[test]
    fn test_remove_existing() {
        let mut store = BufferStore::new();
        let id = store.add("removable".to_string());
        assert_eq!(store.len(), 1);
        let removed = store.remove(id);
        assert_eq!(removed, Some("removable".to_string()));
        assert_eq!(store.len(), 0);
    }

    #[test]
    fn test_remove_nonexistent() {
        let mut store = BufferStore::new();
        store.add("exists".to_string());
        let removed = store.remove(999);
        assert!(removed.is_none());
        assert_eq!(store.len(), 1);
    }

    #[test]
    fn test_remove_twice() {
        let mut store = BufferStore::new();
        let id = store.add("once".to_string());
        assert!(store.remove(id).is_some());
        assert!(store.remove(id).is_none());
    }

    #[test]
    fn test_clear() {
        let mut store = BufferStore::new();
        store.add("a".to_string());
        store.add("b".to_string());
        store.add("c".to_string());
        store.clear();
        assert_eq!(store.len(), 0);
        assert!(store.is_empty());
    }

    #[test]
    fn test_clear_empty() {
        let mut store = BufferStore::new();
        store.clear();
        assert!(store.is_empty());
        assert_eq!(store.len(), 0);
    }

    #[test]
    fn test_id_uniqueness() {
        let mut store = BufferStore::new();
        let id1 = store.add("first".to_string());
        store.remove(id1);
        let id2 = store.add("second".to_string());
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_get_existing() {
        let mut store = BufferStore::new();
        let id = store.add("findme".to_string());
        let entry = store.get(id);
        assert!(entry.is_some());
        assert_eq!(entry.unwrap().text, "findme");
        assert_eq!(entry.unwrap().id, id);
    }

    #[test]
    fn test_get_nonexistent() {
        let store = BufferStore::new();
        assert!(store.get(42).is_none());
    }

    #[test]
    fn test_entries_order() {
        let mut store = BufferStore::new();
        store.add("alpha".to_string());
        store.add("beta".to_string());
        store.add("gamma".to_string());
        let entries = store.entries();
        assert_eq!(entries[0].text, "alpha");
        assert_eq!(entries[1].text, "beta");
        assert_eq!(entries[2].text, "gamma");
    }

    #[test]
    fn test_image_add_single() {
        let mut store = ImageBufferStore::new();
        let id = store.add(
            "data:image/png;base64,abc".to_string(),
            "Image 1".to_string(),
        );
        assert_eq!(store.len(), 1);
        let entry = store.get(id).expect("image entry should exist");
        assert_eq!(entry.data_url, "data:image/png;base64,abc");
        assert_eq!(entry.label, "Image 1");
    }

    #[test]
    fn test_image_remove_existing() {
        let mut store = ImageBufferStore::new();
        let id = store.add(
            "data:image/png;base64,abc".to_string(),
            "Image 1".to_string(),
        );
        let removed = store.remove(id).expect("remove image entry");
        assert_eq!(removed.data_url, "data:image/png;base64,abc");
        assert!(store.is_empty());
    }

    #[test]
    fn test_image_entries_order() {
        let mut store = ImageBufferStore::new();
        store.add("data:image/png;base64,a".to_string(), "Image 1".to_string());
        store.add("data:image/png;base64,b".to_string(), "Image 2".to_string());
        let entries = store.entries();
        assert_eq!(entries[0].label, "Image 1");
        assert_eq!(entries[1].label, "Image 2");
    }
}
