pub(crate) const LIMIT: usize = 60;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) artists: String,
    pub(crate) cover: Option<String>,
}

pub(crate) fn remember(entries: &mut Vec<Entry>, entry: Entry) -> bool {
    if entries.first() == Some(&entry) {
        return false;
    }
    entries.retain(|e| e.id != entry.id);
    entries.insert(0, entry);
    entries.truncate(LIMIT);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(i: usize) -> Entry {
        Entry { id: i.to_string(), title: format!("Track {i}"), artists: "Artist".into(), cover: None }
    }

    #[test]
    fn replay_moves_the_track_to_the_top_without_a_duplicate() {
        let mut entries = vec![entry(2), entry(1)];
        assert!(remember(&mut entries, entry(1)));
        assert_eq!(entries, vec![entry(1), entry(2)]);
        assert!(!remember(&mut entries, entry(1)));
    }

    #[test]
    fn history_keeps_the_most_recent_entries_within_the_limit() {
        let mut entries = Vec::new();
        for i in 0..=LIMIT {
            remember(&mut entries, entry(i));
        }
        assert_eq!(entries.len(), LIMIT);
        assert_eq!(entries.first(), Some(&entry(LIMIT)));
        assert_eq!(entries.last(), Some(&entry(1)));
    }
}
