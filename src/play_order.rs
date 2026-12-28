//! The rank of each remaining queue entry before shuffle. Ranks are a permutation,
//! so repeated IDs, edited metadata and file/song collisions stay independent.
//! A 10.x state without ranks (or with corrupt ranks) still plays in saved order.
use super::{App, Item, Player, Pref};
use rand::Rng;

type Ranks = Option<Vec<usize>>;

pub(super) enum Undo {
    Replace(Vec<Item>, Ranks),
    Move { from: usize, to: usize, ranks: Ranks },
    Remove { at: usize, track: Box<Item>, rank: Option<usize> },
}

fn valid(order: &[usize], len: usize) -> bool {
    if len == 0 || order.len() != len { return false; }
    let mut seen = vec![false; len];
    for &rank in order {
        if rank >= len || std::mem::replace(&mut seen[rank], true) { return false; }
    }
    true
}

fn relocate<T>(queue: &mut [T], from: usize, to: usize) -> bool {
    if from == to || from.max(to) >= queue.len() { return false; }
    if from < to {
        queue[from..=to].rotate_left(1);
    } else {
        queue[to..=from].rotate_right(1);
    }
    true
}

impl Pref {
    pub(super) fn validate_order(&mut self) {
        if self.shuffle_order.as_ref().is_some_and(|r| !valid(r, self.queue.len())) {
            self.shuffle_order = None;
        }
    }

    fn toggle_order(&mut self) -> bool {
        self.validate_order();
        if let Some(mut ranks) = self.shuffle_order.take() {
            for i in 0..ranks.len() {
                while ranks[i] != i {
                    let target = ranks[i];
                    self.queue.swap(i, target);
                    ranks.swap(i, target);
                }
            }
        } else {
            if self.queue.len() < 2 { return false; }
            let mut ranks: Vec<_> = (0..self.queue.len()).collect();
            let mut rng = rand::rng();
            for i in (1..ranks.len()).rev() {
                let j = rng.random_range(0..=i);
                self.queue.swap(i, j);
                ranks.swap(i, j);
            }
            self.shuffle_order = Some(ranks);
        }
        true
    }

    fn insert_upcoming(&mut self, at: usize, track: Item, rank: Option<usize>) {
        if let Some(rank) = rank {
            let ranks = self.shuffle_order.get_or_insert_with(Vec::new);
            for r in ranks.iter_mut() { if *r >= rank { *r += 1; } }
            ranks.insert(at, rank);
        }
        self.queue.insert(at, track);
    }

    pub(super) fn extend_upcoming(&mut self, rows: Vec<Item>) {
        if let Some(ranks) = self.shuffle_order.as_mut() {
            ranks.extend(self.queue.len()..self.queue.len() + rows.len());
        }
        self.queue.extend(rows);
    }

    pub(super) fn take_upcoming(&mut self, at: usize) -> (Item, Option<usize>) {
        let track = self.queue.remove(at);
        let rank = self.shuffle_order.as_mut().map(|ranks| {
            let removed = ranks.remove(at);
            for r in ranks { if *r > removed { *r -= 1; } }
            removed
        });
        if self.queue.is_empty() { self.shuffle_order = None; }
        (track, rank)
    }

    fn revert(&mut self, change: Undo) {
        match change {
            Undo::Replace(tracks, ranks) => {
                self.queue = tracks;
                self.shuffle_order = ranks;
            }
            Undo::Move {from, to, ranks} => {
                if relocate(&mut self.queue, to, from) {
                    self.shuffle_order = ranks;
                }
            }
            Undo::Remove {at, track, rank} if at <= self.queue.len() => {
                self.insert_upcoming(at, *track, rank)
            }
            _ => {}
        }
    }
}

impl Player {
    pub(super) fn discard_undo(&mut self, w: &App) {
        self.listening.undo = None;
        w.set_queue_undo(false);
    }

    fn record_change(&mut self, w: &App, change: Undo) {
        self.commit_queue(w);
        self.listening.undo = Some(change);
        w.set_queue_undo(true);
    }

    pub(super) fn replace_upcoming(&mut self, w: &App, new: Vec<Item>) {
        let tracks = std::mem::replace(&mut self.cfg.queue, new);
        let ranks = self.cfg.shuffle_order.take();
        if tracks.is_empty() { self.commit_queue(w); }
        else { self.record_change(w, Undo::Replace(tracks, ranks)); }
    }

    pub(super) fn undo_upcoming(&mut self, w: &App) {
        if let Some(change) = self.listening.undo.take() {
            self.cfg.revert(change);
            self.commit_queue(w);
            self.note(w, "Queue restored");
        }
    }

    pub(super) fn move_upcoming(&mut self, w: &App, from: usize, to: usize) {
        if relocate(&mut self.cfg.queue, from, to) {
            let ranks = self.cfg.shuffle_order.take();
            self.record_change(w, Undo::Move {from, to, ranks});
        }
    }

    pub(super) fn remove_upcoming(&mut self, w: &App, at: usize) {
        if at >= self.cfg.queue.len() { return; }
        let (track, rank) = self.cfg.take_upcoming(at);
        self.record_change(w, Undo::Remove {at, track: Box::new(track), rank});
    }

    pub(super) fn shuffle_upcoming(&mut self, w: &App) {
        if self.cfg.toggle_order() { self.commit_queue(w); }
    }

    pub(super) fn changed(&mut self, w: &App) {
        self.cfg.shuffle_order = None;
        self.commit_queue(w);
    }

    pub(super) fn commit_queue(&mut self, w: &App) {
        self.queue_fluid.note_manual_queue_change();
        self.discard_undo(w);
        w.set_shuffle(self.cfg.shuffle_order.is_some());
        self.render_queue(w);
        self.save();
    }

    pub(super) fn enqueue(&mut self, item: Item, first: bool) {
        if first {
            let rank = self.cfg.shuffle_order.as_ref().map(|_| 0);
            self.cfg.insert_upcoming(0, item, rank);
        } else {
            if let Some(ranks) = self.cfg.shuffle_order.as_mut() { ranks.push(ranks.len()); }
            self.cfg.queue.push(item);
        }
    }

    pub(super) fn consume_queue(&mut self, w: &App, i: usize) -> Item {
        let (item, _) = self.cfg.take_upcoming(i);
        self.shift_queue(w, i, false);
        self.commit_queue(w);
        item
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn song(title: &str) -> Item {
        Item { id: "repeat".into(), kind: "song".into(), title: title.into(), ..Default::default() }
    }
    fn titles(p: &Pref) -> Vec<&str> { p.queue.iter().map(|t| t.title.as_str()).collect() }

    #[test]
    fn shuffle_survives_state_reload_and_metadata_changes() {
        let mut p = Pref {queue: ["a","b","c","d"].map(song).into(), ..Default::default()};
        assert!(p.toggle_order());
        let mut p: Pref = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        p.validate_order();
        assert!(p.shuffle_order.is_some());
        let i = p.queue.iter().position(|t| t.title == "b").unwrap();
        p.take_upcoming(i);
        p.insert_upcoming(0, song("next"), Some(0));
        p.extend_upcoming(vec![song("last")]);
        p.queue.iter_mut().find(|t| t.title=="d").unwrap().title="updated".into();
        assert!(p.toggle_order());
        assert_eq!(titles(&p), ["next","a","c","updated","last"]);
        assert!(p.shuffle_order.is_none());
    }

    #[test]
    fn invalid_or_legacy_ranks_leave_queue_alone() {
        for ranks in [None,Some(vec![0,0]),Some(vec![2,0]),Some(vec![1]),Some(vec![])] {
            let mut p = Pref {queue: ["a","b"].map(song).into(), shuffle_order:ranks, ..Default::default()};
            p.validate_order();
            assert!(p.shuffle_order.is_none());
            assert_eq!(titles(&p), ["a","b"]);
        }
    }

    #[test]
    fn remove_and_undo_at_any_position_including_last_item() {
        let mut p = Pref {queue:["b","c","a"].map(song).into(), shuffle_order:Some(vec![1,2,0]), ..Default::default()};
        for at in 0..3 {
            let (track, rank) = p.take_upcoming(at);
            p.revert(Undo::Remove {at, track:Box::new(track),rank});
            assert_eq!(titles(&p), ["b","c","a"]);
            assert_eq!(p.shuffle_order, Some(vec![1,2,0]));
        }
        p.take_upcoming(0); p.take_upcoming(0);
        let (track, rank) = p.take_upcoming(0);
        assert!(p.shuffle_order.is_none());
        p.revert(Undo::Remove {at:0,track:Box::new(track),rank});
        assert_eq!(p.shuffle_order,Some(vec![0]));
    }

    #[test]
    fn drag_is_stable_and_reversible() {
        let mut p = Pref {queue:["a","b","c","d"].map(song).into(), ..Default::default()};
        assert!(!relocate(&mut p.queue, 2, 2));
        assert!(!relocate(&mut p.queue, usize::MAX, 0));
        assert!(relocate(&mut p.queue,0,3));
        assert_eq!(titles(&p), ["b","c","d","a"]);
        p.revert(Undo::Move {from:0,to:3,ranks:Some(vec![2,3,0,1])});
        assert_eq!(titles(&p), ["a","b","c","d"]);
        p.toggle_order();
        assert_eq!(titles(&p), ["c","d","a","b"]);
    }
}
