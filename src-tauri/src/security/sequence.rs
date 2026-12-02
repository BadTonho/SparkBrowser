use std::collections::{HashMap, HashSet, VecDeque};

const MAX_RETIRED: usize = 256;

#[derive(Default)]
struct Document {
    id: String,
    last: u64,
    retired: HashSet<String>,
    retired_order: VecDeque<String>,
}
#[derive(Default)]
pub struct Sequences(HashMap<String, Document>);
impl Sequences {
    pub fn remove(&mut self, label: &str) {
        self.0.remove(label);
        self.0.remove(&format!("{label}:activity"));
        self.0.remove(&format!("{label}:autofill"));
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
    pub fn admit(&mut self, label: &str, document: &str, sequence: u64) -> bool {
        if document.is_empty() || document.len() > 128 || sequence == 0 {
            return false;
        }
        let state = self.0.entry(label.into()).or_default();
        if state.id != document {
            if state.retired.contains(document) {
                return false;
            }
            // Keep recently retired documents rejected for this WebView generation without
            // growing unboundedly if a page reloads in a loop.
            if !state.id.is_empty() {
                let old = std::mem::take(&mut state.id);
                if state.retired.insert(old.clone()) {
                    state.retired_order.push_back(old);
                    while state.retired_order.len() > MAX_RETIRED {
                        if let Some(evicted) = state.retired_order.pop_front() {
                            state.retired.remove(&evicted);
                        }
                    }
                }
            }
            state.id = document.into();
            state.last = 0;
        }
        if sequence <= state.last {
            return false;
        }
        state.last = sequence;
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replay_and_retired_documents_cannot_repeat_actions() {
        let mut state = Sequences::default();
        assert!(state.admit("view", "first", 1));
        assert!(!state.admit("view", "first", 1));
        assert!(state.admit("view", "second", 1));
        assert!(!state.admit("view", "first", 2));
        state.remove("view");
        assert!(state.admit("view", "first", 1));
    }
}
