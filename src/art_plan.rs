use std::collections::{HashMap, HashSet, VecDeque};

pub const VISIBLE_HEAD: usize = 24;
pub const MAX_INFLIGHT: usize = 24;
pub const MAX_STAGED_PER_LIST: usize = 120;

#[derive(Default, Debug)]
pub struct RowIndex {
    by_key: HashMap<String, Vec<usize>>,
    len: usize,
}

impl RowIndex {
    pub fn clear(&mut self) {
        self.by_key.clear();
        self.len = 0;
    }

    pub fn begin(&mut self, len: usize) {
        self.by_key.clear();
        self.len = len;
    }

    pub fn push(&mut self, key: String, index: usize) {
        self.by_key.entry(key).or_default().push(index);
    }

    pub fn rebuild<F>(&mut self, len: usize, mut key_at: F)
    where
        F: FnMut(usize) -> String,
    {
        self.by_key.clear();
        self.len = len;
        for i in 0..len {
            self.by_key.entry(key_at(i)).or_default().push(i);
        }
    }

    pub fn rows_for_dirty<F>(
        &mut self,
        dirty: &HashSet<String>,
        len: usize,
        mut key_at: F,
    ) -> Vec<usize>
    where
        F: FnMut(usize) -> String,
    {
        if len == 0 {
            if self.len != 0 {
                self.clear();
            }
            return Vec::new();
        }
        if dirty.is_empty() {
            return Vec::new();
        }
        if self.len != len {
            self.rebuild(len, &mut key_at);
        }

        let mut stale = false;
        let mut out = Vec::new();
        for key in dirty {
            if let Some(indices) = self.by_key.get(key) {
                for &i in indices {
                    if i < len && key_at(i) == *key {
                        out.push(i);
                    } else {
                        stale = true;
                        break;
                    }
                }
            }
            if stale {
                break;
            }
        }

        if stale {
            self.rebuild(len, &mut key_at);
            out.clear();
            for key in dirty {
                if let Some(indices) = self.by_key.get(key) {
                    out.extend_from_slice(indices);
                }
            }
        }

        out.sort_unstable();
        out.dedup();
        out
    }
}

#[derive(Default, Debug)]
pub struct ThumbPlanner {
    list_head: VecDeque<String>,
    list_tail: VecDeque<String>,
    queue_head: VecDeque<String>,
    queue_tail: VecDeque<String>,
    prefer_queue: bool,
    viewport: [Option<(usize, usize)>; 2],
    visible: [VecDeque<String>; 2],
}

impl ThumbPlanner {
    pub fn clear_list(&mut self) {
        self.list_head.clear();
        self.list_tail.clear();
        self.viewport[0] = None;
        self.visible[0].clear();
    }

    pub fn is_empty(&self) -> bool {
        self.visible.iter().all(VecDeque::is_empty)
            && self.list_head.is_empty()
            && self.list_tail.is_empty()
            && self.queue_head.is_empty()
            && self.queue_tail.is_empty()
    }

    pub fn set_slot(&mut self, is_queue: bool, keys: Vec<String>) {
        self.viewport[is_queue as usize] = None;
        self.visible[is_queue as usize].clear();
        self.prefer_queue = is_queue;
        let (head, tail) = if is_queue {
            (&mut self.queue_head, &mut self.queue_tail)
        } else {
            (&mut self.list_head, &mut self.list_tail)
        };
        head.clear();
        tail.clear();
        for (i, key) in keys.into_iter().take(MAX_STAGED_PER_LIST).enumerate() {
            if i < VISIBLE_HEAD {
                head.push_back(key);
            } else {
                tail.push_back(key);
            }
        }
    }

    // Reprioritize after a fast fling, including jumps beyond the initial
    // staging budget. Revisit a half-screen behind and prefetch one ahead.
    pub fn focus(
        &mut self, queue: bool, first: usize, count: usize, len: usize,
        mut missing: impl FnMut(usize) -> Option<String>,
    ) {
        let slot = queue as usize;
        if self.viewport[slot] == Some((first, count)) { return; }
        self.viewport[slot] = Some((first, count));
        let todo = &mut self.visible[slot];
        todo.clear();
        if first >= len || count == 0 { return; }
        self.prefer_queue = queue;
        let end = (first + count * 2).min(len);
        for i in (first..end).chain((first.saturating_sub(count / 2)..first).rev()) {
            if let Some(key) = missing(i) { todo.push_back(key); }
        }
    }

    pub fn pump<F>(&mut self, in_flight: usize, mut dispatch: F) -> usize
    where
        F: FnMut(String) -> bool,
    {
        let budget = MAX_INFLIGHT.saturating_sub(in_flight);
        if budget == 0 {
            return 0;
        }
        let mut sent = 0;
        while sent < budget {
            let preferred = self.prefer_queue as usize;
            let next = self.visible[preferred].pop_front()
                .or_else(|| self.visible[1 - preferred].pop_front())
                .or_else(|| if self.prefer_queue {
                self.queue_head
                    .pop_front()
                    .or_else(|| self.list_head.pop_front())
                    .or_else(|| self.queue_tail.pop_front())
                    .or_else(|| self.list_tail.pop_front())
            } else {
                self.list_head
                    .pop_front()
                    .or_else(|| self.queue_head.pop_front())
                    .or_else(|| self.list_tail.pop_front())
                    .or_else(|| self.queue_tail.pop_front())
            });
            let Some(key) = next else {
                break;
            };
            if dispatch(key) {
                sent += 1;
            }
        }
        sent
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jump_beyond_initial_batch_preempts_stale_requests() {
        let mut plan = ThumbPlanner::default();
        plan.set_slot(false, vec!["head".into()]);
        plan.focus(false, 500, 10, 1_000, |i| Some(i.to_string()));
        plan.focus(false, 990, 10, 1_000, |i| Some(i.to_string()));
        plan.focus(false, 990, 10, 1_000, |_| panic!("unchanged viewport"));
        let mut keys = Vec::new();
        plan.pump(MAX_INFLIGHT - 3, |k| { keys.push(k); true });
        assert_eq!(keys, ["990", "991", "992"]);
        plan.set_slot(false, vec!["new page".into()]);
        plan.pump(0, |k| { assert_eq!(k, "new page"); true });
    }

    #[test]
    fn row_index_updates_duplicates_without_touching_unrelated_rows() {
        let items = vec!["a", "b", "a", "c", "b", "a"];
        let mut idx = RowIndex::default();
        idx.begin(items.len());
        for (i, k) in items.iter().enumerate() {
            idx.push((*k).to_string(), i);
        }

        let dirty: HashSet<String> = ["a".to_string(), "z".to_string()].into_iter().collect();
        let mut probes = 0usize;
        let rows = idx.rows_for_dirty(&dirty, items.len(), |i| {
            probes += 1;
            items[i].to_string()
        });
        assert_eq!(rows, vec![0, 2, 5]);
        assert_eq!(probes, 3);
    }

    #[test]
    fn row_index_handles_reordering_and_length_changes() {
        let mut items = vec!["a", "b", "c", "a"];
        let mut idx = RowIndex::default();
        idx.rebuild(items.len(), |i| items[i].to_string());

        // Permute in place without rebuilding first.
        items.swap(0, 2); // ["c", "b", "a", "a"]
        let dirty: HashSet<String> = ["a".to_string()].into_iter().collect();
        let rows = idx.rows_for_dirty(&dirty, items.len(), |i| items[i].to_string());
        assert_eq!(rows, vec![2, 3]);

        // Shrink list without rebuilding first.
        items.truncate(2); // ["c", "b"]
        let dirty_c: HashSet<String> = ["c".to_string()].into_iter().collect();
        let rows_c = idx.rows_for_dirty(&dirty_c, items.len(), |i| items[i].to_string());
        assert_eq!(rows_c, vec![0]);
    }

    #[test]
    fn thumb_planner_prioritizes_visible_head_and_respects_inflight_cap() {
        let mut plan = ThumbPlanner::default();
        let big_list: Vec<String> = (0..500).map(|i| format!("list-{i}")).collect();
        let queue: Vec<String> = (0..40).map(|i| format!("q-{i}")).collect();

        plan.set_slot(true, queue);
        plan.set_slot(false, big_list);

        let mut sent = Vec::new();
        let n = plan.pump(0, |k| {
            sent.push(k);
            true
        });
        assert_eq!(n, MAX_INFLIGHT);
        assert_eq!(sent.first().map(String::as_str), Some("list-0"));
        assert_eq!(sent.last().map(String::as_str), Some("list-23"));

        // Next batch should pull visible queue head before off-screen list tail.
        let mut batch2 = Vec::new();
        let n2 = plan.pump(MAX_INFLIGHT - 4, |k| {
            batch2.push(k);
            true
        });
        assert_eq!(n2, 4);
        assert_eq!(batch2, vec!["q-0", "q-1", "q-2", "q-3"]);

        // Switching to a new list replaces old off-screen list tail and prioritizes new head.
        plan.set_slot(false, vec!["new-0".into(), "new-1".into()]);
        let mut batch3 = Vec::new();
        plan.pump(MAX_INFLIGHT - 2, |k| {
            batch3.push(k);
            true
        });
        assert_eq!(batch3, vec!["new-0", "new-1"]);
    }

    #[test]
    fn thumb_planner_skips_cached_keys_without_wasting_budget() {
        let mut plan = ThumbPlanner::default();
        plan.set_slot(
            false,
            vec!["cached".into(), "fresh-1".into(), "cached".into(), "fresh-2".into()],
        );
        let mut dispatched = Vec::new();
        let n = plan.pump(MAX_INFLIGHT - 2, |k| {
            if k == "cached" {
                false
            } else {
                dispatched.push(k);
                true
            }
        });
        assert_eq!(n, 2);
        assert_eq!(dispatched, vec!["fresh-1", "fresh-2"]);
        assert!(plan.is_empty());
    }
}
