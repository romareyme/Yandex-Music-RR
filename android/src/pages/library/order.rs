use std::collections::{HashMap, VecDeque};
pub(crate) fn ordered<'a>(ids: impl Iterator<Item = &'a str>, saved: &[String]) -> Vec<usize> {
    let mut pending: HashMap<&str, VecDeque<usize>> = HashMap::new();
    for (i, id) in ids.enumerate() {
        pending.entry(id).or_default().push_back(i);
    }
    let mut out: Vec<_> = saved
        .iter()
        .filter_map(|id| pending.get_mut(id.as_str())?.pop_front())
        .collect();
    let mut rest: Vec<_> = pending.into_values().flatten().collect();
    rest.sort_unstable();
    out.extend(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_duplicates_and_appends_new_tracks() {
        let saved = ["c", "b", "a", "b", "gone"].map(String::from);
        assert_eq!(
            ordered(["a", "b", "x", "c", "b", "y"].into_iter(), &saved),
            [3, 1, 0, 4, 2, 5]
        );
    }
    #[test]
    fn ignores_deleted_and_excess_entries() {
        let saved = ["b", "b", "b", "other"].map(String::from);
        assert_eq!(ordered(["a", "b", "x"].into_iter(), &saved), [1, 0, 2]);
        assert_eq!(ordered(["c", "b", "x"].into_iter(), &[]), [0, 1, 2]);
    }
}
