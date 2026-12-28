//! Per-page layouts. Only Done commits the draft to the user's preferences.
use super::{App, Player, WidgetBox};
use serde::{Deserialize, Serialize};
use slint::{Model, ModelRc, VecModel};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Tile {
    kind: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}
pub(super) type Boards = BTreeMap<i32, Vec<Tile>>;
#[derive(Default)]
pub(super) struct Editor {
    page: i32,
    draft: Vec<Tile>,
    undo: Vec<Vec<Tile>>,
    redo: Vec<Vec<Tile>>,
    editing: bool,
}
impl Tile {
    fn valid(self) -> bool {
        (0..12).contains(&self.kind)
            && (4..=12).contains(&self.w)
            && (if self.kind == 5 {
                self.h == 1 || (3..=12).contains(&self.h)
            } else {
                (3..=12).contains(&self.h)
            })
            && (0..=12 - self.w).contains(&self.x)
            && (0..=240).contains(&self.y)
    }
    fn overlaps(self, b: Self) -> bool {
        self.x < b.x + b.w && b.x < self.x + self.w && self.y < b.y + b.h && b.y < self.y + self.h
    }
}
fn allowed(page: i32, k: i32) -> bool {
    match k {
        0..=5 => true,
        6 => page != 6,
        7 => page == 4 || page == 5,
        8..=11 => page == 0,
        _ => false,
    }
}
fn valid(page: i32, tiles: &[Tile]) -> bool {
    tiles.len() <= 12
        && tiles.iter().enumerate().all(|(i, a)| {
            a.valid()
                && allowed(page, a.kind)
                && tiles[..i]
                    .iter()
                    .all(|b| b.kind != a.kind && !b.overlaps(*a))
        })
}
fn initial(page: i32, order: &[usize], hidden: &[bool]) -> Vec<Tile> {
    let mut v = Vec::new();
    let mut put = |kind, x, y, w, h| v.push(Tile { kind, x, y, w, h });
    match page {
        0 => {
            put(0, 0, 0, 7, 5);
            put(1, 7, 0, 5, 5);
            put(5, 0, 5, 12, 1);
            let mut row = 6;
            for &id in order {
                if id < 4 && !hidden[id] {
                    put(8 + id as i32, 0, row, 12, 6);
                    row += 6
                }
            }
        }
        4 | 5 => {
            put(7, 0, 0, 5, 5);
            put(6, 5, 0, 7, 9);
            put(0, 0, 5, 5, 4);
        }
        6 => {
            put(0, 0, 0, 6, 5);
            put(1, 6, 0, 6, 9);
            put(2, 0, 5, 6, 4);
        }
        _ => {
            put(6, 0, 0, 8, 9);
            put(0, 8, 0, 4, 4);
            put(3, 8, 4, 4, 5);
        }
    }
    v
}
// A same-size drop swaps positions. Otherwise the displaced tiles slide down
// in visual order, preserving explicit gaps wherever possible.
fn place(v: &mut [Tile], i: usize, t: Tile) {
    let old = v[i];
    if let Some(j) = v.iter().position(|b| {
        b.kind != t.kind
            && b.x == t.x
            && b.y == t.y
            && b.w == t.w
            && b.h == t.h
            && old.w == b.w
            && old.h == b.h
    }) {
        v[j].x = old.x;
        v[j].y = old.y;
        v[i] = t;
        return;
    }
    v[i] = t;
    let mut ids = (0..v.len()).filter(|&j| j != i).collect::<Vec<_>>();
    ids.sort_by_key(|&j| v[j].y);
    let mut placed = vec![t];
    for j in ids {
        while let Some(y) = placed
            .iter()
            .filter(|b| b.overlaps(v[j]))
            .map(|b| b.y + b.h)
            .max()
        {
            v[j].y = y;
        }
        placed.push(v[j]);
    }
}
impl Editor {
    fn draw(&self, w: &App) {
        let rows = self
            .draft
            .iter()
            .map(|t| WidgetBox {
                kind: t.kind,
                col: t.x,
                row: t.y,
                cols: t.w,
                rows: t.h,
            })
            .collect::<Vec<_>>();
        w.set_widget_height(self.draft.iter().map(|a| a.y + a.h).max().unwrap_or(0));
        let current = w.get_widget_tiles();
        if rows.len() == current.row_count()
            && rows
                .iter()
                .enumerate()
                .all(|(i, r)| current.row_data(i).is_some_and(|v| v.kind == r.kind))
        {
            for (i, r) in rows.into_iter().enumerate() {
                current.set_row_data(i, r);
            }
        } else {
            w.set_widget_tiles(ModelRc::new(VecModel::from(rows)));
        }
        let available = (0..12)
            .filter(|&k| allowed(self.page, k) && !self.draft.iter().any(|a| a.kind == k))
            .collect::<Vec<_>>();
        w.set_available_tiles(ModelRc::new(VecModel::from(available)));
        w.set_widget_edit(self.editing);
        w.set_widget_undo(!self.undo.is_empty());
        w.set_widget_redo(!self.redo.is_empty());
    }
    fn record(&mut self, w: &App, next: Vec<Tile>) {
        if next == self.draft || !valid(self.page, &next) {
            return;
        }
        if self.undo.len() >= 40 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.undo.push(std::mem::replace(&mut self.draft, next));
        self.draw(w);
    }
    pub fn drop_tile(&mut self, w: &App, kind: i32, x: i32, y: i32, width: i32, height: i32) {
        if !self.editing {
            return;
        }
        let Some(i) = self.draft.iter().position(|a| a.kind == kind) else {
            return;
        };
        let mut v = self.draft.clone();
        let cols = width.clamp(4, 12);
        let max_y = w.get_widget_height() + 2;
        place(
            &mut v,
            i,
            Tile {
                kind,
                x: x.clamp(0, 12 - cols),
                y: y.clamp(0, max_y.min(200)),
                w: cols,
                h: if kind == 5 { 1 } else { height.clamp(3, 12) },
            },
        );
        let old = self.draft[i];
        let new = v[i];
        if old.y == new.y && old.h > new.h {
            close_gap(&mut v, new.y + new.h, old.y + old.h);
        }
        self.record(w, v)
    }
}
// Remove only the rows actually vacated. Preserve intentional spacing elsewhere.
fn close_gap(tiles: &mut [Tile], start: i32, end: i32) {
    for row in (start..end).rev() {
        if !tiles.iter().any(|t| t.y <= row && row < t.y + t.h) {
            for tile in tiles.iter_mut().filter(|t| t.y > row) {
                tile.y -= 1;
            }
        }
    }
}
// Older layouts stored Mood as a tall general-purpose card.
// Collapse only rows that are empty across the entire board.
fn fit_mood(tiles: &mut [Tile]) {
    let Some(i) = tiles.iter().position(|a| a.kind == 5 && a.h > 1) else {
        return;
    };
    let end = tiles[i].y + tiles[i].h;
    tiles[i].h = 1;
    let occupied = tiles
        .iter()
        .filter(|a| a.y < end)
        .map(|a| a.y + a.h)
        .max()
        .unwrap_or(end);
    let delta = (end - occupied).max(0);
    for t in tiles.iter_mut().filter(|a| a.y >= end) {
        t.y -= delta;
    }
}
#[test]
fn mood_collapse_respects_neighbors() {
    let mut v = [
        Tile {
            kind: 5,
            x: 0,
            y: 0,
            w: 12,
            h: 3,
        },
        Tile {
            kind: 1,
            x: 0,
            y: 3,
            w: 6,
            h: 4,
        },
    ];
    fit_mood(&mut v);
    fit_mood(&mut v);
    assert_eq!((v[0].h, v[1].y), (1, 1));
    let mut v = [
        Tile {
            kind: 5,
            x: 0,
            y: 0,
            w: 6,
            h: 3,
        },
        Tile {
            kind: 1,
            x: 6,
            y: 0,
            w: 6,
            h: 4,
        },
        Tile {
            kind: 0,
            x: 0,
            y: 4,
            w: 12,
            h: 5,
        },
    ];
    fit_mood(&mut v);
    assert_eq!(v[2].y, 4);
    assert!(valid(0, &v));
}
impl Player {
    pub(super) fn load_widgets(&mut self, w: &App) {
        let page = w.get_layout_slot();
        let saved = self
            .cfg
            .boards
            .get(&page)
            .filter(|v| page != 3 && !v.is_empty() && valid(page, v));
        self.widgets = Editor {
            page,
            draft: saved.cloned().unwrap_or_default(),
            ..Default::default()
        };
        fit_mood(&mut self.widgets.draft);
        self.widgets.draw(w);
        w.set_widget_custom(saved.is_some());
        w.set_widget_original(false);
        w.set_widget_gallery(false);
    }
    pub(super) fn widget_action(&mut self, w: &App, op: &str, k: i32) {
        if op == "edit" {
            if !w.get_editable() || self.widgets.editing || w.get_layout_slot() == 3 {
                return;
            }
            self.load_widgets(w);
            if !w.get_widget_custom() {
                self.widgets.draft = initial(
                    self.widgets.page,
                    &super::preferences::normalized(&self.cfg.order),
                    &self.cfg.layout.hidden,
                );
            }
            self.widgets.editing = true;
            self.widgets.draw(w);
            w.set_settings_open(false);
            return;
        }
        if !self.widgets.editing || self.widgets.page != w.get_layout_slot() {
            return;
        }
        let e = &mut self.widgets;
        let mut v = e.draft.clone();
        w.set_widget_gallery(false);
        match op {
            "add" if allowed(e.page, k) && !v.iter().any(|a| a.kind == k) => {
                let (cols, rows) = match k {
                    5 => (12, 1),
                    1 | 6 | 8..=11 => (6, 6),
                    _ => (6, 4),
                };
                for y in 0..=240 {
                    for x in 0..=12 - cols {
                        let tile = Tile {
                            kind: k,
                            x,
                            y,
                            w: cols,
                            h: rows,
                        };
                        if v.iter().all(|a| !a.overlaps(tile)) {
                            v.push(tile);
                            e.record(w, v);
                            w.invoke_widget_reveal(y, rows);
                            return;
                        }
                    }
                }
            }
            "delete" => {
                if let Some(tile) = v.iter().find(|a| a.kind == k).copied() {
                    v.retain(|a| a.kind != k);
                    close_gap(&mut v, tile.y, tile.y + tile.h);
                }
                e.record(w, v);
            }
            "undo" => {
                if let Some(prev) = e.undo.pop() {
                    e.redo.push(std::mem::replace(&mut e.draft, prev));
                    e.draw(w);
                }
            }
            "redo" => {
                if let Some(next) = e.redo.pop() {
                    e.undo.push(std::mem::replace(&mut e.draft, next));
                    e.draw(w);
                }
            }
            "reset" => e.record(
                w,
                initial(
                    e.page,
                    &super::preferences::normalized(&self.cfg.order),
                    &self.cfg.layout.hidden,
                ),
            ),
            "done" if !v.is_empty() => {
                if e.page == 6 {
                    w.set_verse_open(false);
                }
                let defaults = initial(
                    e.page,
                    &super::preferences::normalized(&self.cfg.order),
                    &self.cfg.layout.hidden,
                );
                if v == defaults {
                    self.cfg.boards.remove(&e.page);
                } else {
                    self.cfg.boards.insert(e.page, v);
                }
                self.save();
                self.load_widgets(w);
            }
            "cancel" => self.load_widgets(w),
            _ => {}
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_pages_round_trip() {
        for page in 0..7 {
            let mut v = initial(page, &[3, 1, 2, 0], &[false; 4]);
            assert!(valid(page, &v));
            for n in 0..40 {
                let i = n % v.len();
                let mut t = v[i];
                t.x = 0;
                t.y = (n % 8) as i32;
                t.w = 4 + (n % 9) as i32;
                place(&mut v, i, t);
                assert!(valid(page, &v));
            }
            let s = serde_json::to_string(&v).unwrap();
            assert_eq!(v, serde_json::from_str::<Vec<Tile>>(&s).unwrap());
        }
    }
    #[test]
    fn close_only_vacated_rows() {
        let mut v = [
            Tile {
                kind: 1,
                x: 0,
                y: 0,
                w: 4,
                h: 3,
            },
            Tile {
                kind: 2,
                x: 0,
                y: 7,
                w: 8,
                h: 3,
            },
        ];
        close_gap(&mut v, 0, 5);
        assert_eq!(v[1].y, 5);
        assert_eq!(v[0].y, 0);
        assert!(valid(0, &v));
    }
    #[test]
    fn swap_and_reject_invalid() {
        let mut a = Tile {
            kind: 0,
            x: 0,
            y: 0,
            w: 6,
            h: 4,
        };
        let b = Tile { kind: 1, x: 6, ..a };
        let mut v = [a, b];
        a.x = 6;
        place(&mut v, 0, a);
        assert_eq!(v[1].x, 0);
        assert!(valid(6, &v));
        assert!(!valid(6, &[a, b]));
        assert!(!valid(6, &[Tile { x: 8, ..a }]));
    }
}

#[cfg(feature = "lab")]
pub(super) fn check_ui(w: &App, dir: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    use slint::{
        platform::{PointerEventButton, WindowEvent},
        ComponentHandle, LogicalPosition,
    };
    use std::{cell::RefCell, rc::Rc};
    let shot = |name: &str| -> Result<(), Box<dyn std::error::Error>> {
        let buf = w.window().take_snapshot()?;
        image::save_buffer(
            dir.join(format!("widgets-{name}.png")),
            buf.as_bytes(),
            buf.width(),
            buf.height(),
            image::ColorType::Rgba8,
        )?;
        Ok(())
    };
    w.set_queue(ModelRc::new(VecModel::from(vec![w.get_song(); 6])));
    w.set_songs(ModelRc::new(VecModel::from(vec![w.get_song(); 8])));
    let state = Rc::new(RefCell::new(Editor::default()));
    let weak = w.as_weak();
    let shared = state.clone();
    w.on_widget_drop(move |id, x, y, a, b| {
        eprintln!("drop {id} {x} {y} {a} {b}");
        shared
            .borrow_mut()
            .drop_tile(&weak.upgrade().unwrap(), id, x, y, a, b);
    });
    for (page, slot) in [(2, 1), (3, 2), (4, 3), (5, 4), (4, 5), (0, 6), (1, 0)] {
        w.set_page(page);
        w.set_artist_view(slot == 5);
        w.set_combined_search(slot == 3);
        assert_eq!(slot, w.get_layout_slot());
        if slot == 3 {
            assert!(!w.get_editable());
            continue;
        }
        *state.borrow_mut() = Editor {
            page: slot,
            editing: true,
            draft: initial(slot, &[0, 1, 2, 3], &[false; 4]),
            ..Default::default()
        };
        state.borrow().draw(w);
        shot(&slot.to_string())?;
    }
    let drag = |x, y, dx, dy| {
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        w.window()
            .dispatch_event(WindowEvent::PointerPressed { position, button });
        let position = LogicalPosition::new(x + dx, y + dy);
        w.window()
            .dispatch_event(WindowEvent::PointerMoved { position });
        w.window()
            .dispatch_event(WindowEvent::PointerReleased { position, button });
    };
    drag(384., 215., 61., 50.);
    shot("drop")?;
    assert_eq!(state.borrow().draft[0].x, 1);
    drag(636., 456., -70., -52.);
    shot("resize")?;
    assert_eq!(
        (state.borrow().draft[0].w, state.borrow().draft[0].h),
        (6, 4)
    );
    w.set_widget_gallery(true);
    shot("gallery")?;
    w.set_widget_gallery(false);
    w.set_widget_edit(false);
    w.set_widget_custom(true);
    shot("done")?;
    w.window().set_size(slint::LogicalSize::new(1840., 1040.));
    w.set_shelves(ModelRc::new(VecModel::from(vec![
        super::Shelf {
            title: "Рекомендації".into(),
            first: 0,
            count: 8,
            category: 8,
        },
        super::Shelf {
            title: "Плейлисти".into(),
            first: 0,
            count: 8,
            category: 9,
        },
    ])));
    let wide = Editor {
        page: 0,
        draft: initial(0, &[0, 1, 2, 3], &[false; 4]),
        ..Default::default()
    };
    wide.draw(w);
    shot("wide")?;
    Ok(())
}
