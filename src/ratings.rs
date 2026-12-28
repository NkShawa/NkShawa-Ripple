use super::*;
use std::collections::{HashMap, HashSet};

struct Change {
    seq: u64,
    wanted: bool,
    when: Instant,
    track: Item,
}

// Account state is deliberately separate from the on-device saved tracks.
#[derive(Default)]
pub(super) struct Ratings {
    generation: u64,
    next: u64,
    loading: Option<Instant>,
    retry_at: Option<Instant>,
    retries: u8,
    synced: bool,
    liked: HashSet<String>,
    pending: HashMap<String, Change>,
}

fn online(t: &Item) -> bool {
    is_yt_song(t)
        && t.id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

impl Player {
    pub(super) fn render_ratings(&self, w: &App) {
        let now = self.cfg.current.as_ref();
        let busy = |t: &Item| {
            online(t)
                && (self.ratings.loading.is_some() || self.ratings.pending.contains_key(&t.id))
        };
        w.set_cloud_track(now.is_some_and(online));
        w.set_liked(now.is_some_and(|t| {
            if online(t) {
                self.ratings.liked.contains(&t.id)
            } else {
                self.cfg.saved.iter().any(|x| x.id == t.id)
            }
        }));
        w.set_rating_busy(now.is_some_and(busy));
        let picked = self.list.get(w.get_picking() as usize);
        w.set_menu_cloud(picked.is_some_and(online));
        w.set_menu_liked(picked.is_some_and(|t| online(t) && self.ratings.liked.contains(&t.id)));
        w.set_menu_busy(picked.is_some_and(busy));
    }

    pub(super) fn reset_ratings(&mut self, w: &App, generation: u64) {
        self.ratings = Ratings {
            generation,
            ..Default::default()
        };
        if w.get_logged_in() {
            self.ratings.loading = Some(Instant::now());
            self.send(w, json!({"op":"ratings","revision":generation}));
        }
        self.render_ratings(w);
    }

    pub(super) fn verify_account(&mut self, w: &App) {
        if self.net.is_none() {
            self.recovery.worker.reset();
            self.hot_reload_workers(w, true);
            if self.net.is_none() { self.recovery.worker.failed(Instant::now()); }
            return;
        }
        if !w.get_logged_in() {
            self.note(w, "Немає з’єднання з акаунтом YouTube Music.");
            return;
        }
        self.note(w, "Перевіряю вхід у YouTube Music…");
        self.ratings.loading = Some(Instant::now());
        self.send(
            w,
            json!({"op":"ratings","revision":self.ratings.generation,"refresh":true}),
        );
        self.render_ratings(w);
    }

    pub(super) fn rate_track(&mut self, w: &App, t: Item) {
        if !online(&t) {
            self.note(w, "Для цієї пісні немає ID YouTube Music.");
            return;
        }
        if !w.get_account_ready() {
            self.note(w, "Відновлюю вхід у YouTube Music…");
            return;
        }
        if !w.get_logged_in() || w.get_reconnect() {
            if w.get_mini() {
                self.act(w, "mini", 0);
            }
            w.set_login_status("Увійди в Google, щоб поставити лайк у YouTube Music.".into());
            w.set_login_pane(true);
            return;
        }
        if self.net.is_none() {
            self.note(w, "Немає зв’язку з YouTube Music.");
            return;
        }
        if self.ratings.pending.contains_key(&t.id) || self.ratings.loading.is_some() {
            return;
        }
        if !self.ratings.synced {
            // Don't guess whether a click should add or remove a like while offline.
            self.verify_account(w);
            return;
        }
        self.ratings.next += 1;
        let seq = self.ratings.next;
        let wanted = !self.ratings.liked.contains(&t.id);
        let cmd = json!({"op":"rating","id":t.id,"liked":wanted,"seq":seq,"revision":self.ratings.generation});
        self.ratings.pending.insert(
            t.id.clone(),
            Change {
                seq,
                wanted,
                when: Instant::now(),
                track: t,
            },
        );
        self.render_ratings(w);
        self.send(w, cmd);
    }

    pub(super) fn rating_response(&mut self, w: &App, v: &Value, err: bool) {
        if !w.get_logged_in() || v["revision"].as_u64() != Some(self.ratings.generation) {
            return;
        }
        let id = strval(v, "id");
        let change = if id.is_empty() {
            self.ratings.loading = None;
            None
        } else {
            let Some(wait) = self.ratings.pending.get(id) else {
                return;
            };
            if v["seq"].as_u64() != Some(wait.seq) {
                return;
            }
            self.ratings.pending.remove(id)
        };
        if v["reauth"] == true {
            w.set_reconnect(true);
        }
        if err && change.is_none() && !self.ratings.synced && self.ratings.retry_at.is_none() {
            self.schedule_check();
        }
        if let Some(ids) = v["ids"].as_array() {
            let name=strval(v,"account").trim();
            if !name.is_empty() && w.get_account_name().is_empty() {
                w.set_account_name(name.into());
                w.set_initial(name.chars().next().unwrap().to_uppercase().to_string().into());
            }
            self.ratings.retry_at=None;self.ratings.retries=0;
            self.ratings.synced = true;
            self.ratings.liked = ids
                .iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect();
            w.set_reconnect(false);
        }
        if v["refresh"] == true && !err && self.ratings.synced {
            self.note(w, "Вхід підтверджено. Лайки оновлено.");
            self.library_pending = true;
            self.send(w, json!({"op":"library","seq":2,"refresh":true,"revision":self.account_rev}));
        }
        if let Some(ch) = change {
            if err || v["verified"] != true || self.ratings.liked.contains(id) != ch.wanted {
                self.note(
                    w,
                    if w.get_reconnect() {
                        "Перевір вхід у Google в налаштуваннях."
                    } else {
                        "Не вдалося підтвердити лайк. Онови «Сподобалося»."
                    },
                );
            } else {
                if ch.wanted && !w.get_private_session() && self.current().id==id {self.events.like();}
                let label = if ch.wanted {
                    "Додано до вподобаних у YouTube Music"
                } else {
                    "Лайк у YouTube Music знято"
                };
                self.note(w, &format!("{} · {}", label, ch.track.title));
                if self.page.kind == "likes"
                    || (self.page.kind == "playlist"
                        && matches!(self.page.id.as_str(), "LM" | "VLLM"))
                {
                    w.set_picking(-1);
                    self.list.retain(|t| t.id != id);
                    if ch.wanted {
                        self.list.insert(0, ch.track);
                    }
                    self.render(w);
                }
            }
        } else if err && w.get_reconnect() {
            self.note(w, "Перевір вхід у Google в налаштуваннях.");
        } else if err {
            self.note(w, "Лайки не оновлено. Перевір мережу.");
        }
        self.render_ratings(w);
    }

    fn schedule_check(&mut self) {
        if let Some(&delay)=[6u64,30,120].get(self.ratings.retries as usize) {
            self.ratings.retry_at=Some(Instant::now()+Duration::from_secs(delay));
        }
    }
    pub(super) fn expire_ratings(&mut self, w: &App) {
        // Retry only a read. Never repeat a rating, login or logout action.
        if w.get_logged_in() && self.net.is_some() && self.ratings.loading.is_none() {
            if w.get_reconnect() && self.ratings.retry_at.is_none(){self.schedule_check();}
            if self.ratings.retry_at.is_some_and(|t|t<=Instant::now()){
                self.ratings.retry_at=None;
                self.ratings.retries+=1;
                self.ratings.loading=Some(Instant::now());
                self.send(w,json!({"op":"ratings","revision":self.ratings.generation,"refresh":true}));
            }
        }
        let n = self.ratings.pending.len();
        self.ratings
            .pending
            .retain(|_, v| v.when.elapsed() < Duration::from_secs(60));
        let timeout = self
            .ratings
            .loading
            .is_some_and(|t| t.elapsed() > Duration::from_secs(30));
        if timeout || n != self.ratings.pending.len() {
            if timeout {
                self.ratings.loading = None;
                if !self.ratings.synced {self.schedule_check();}
            }
            if n != self.ratings.pending.len() {
                self.note(w, "YouTube Music не відповів. Перевір «Сподобалося».");
            }
            self.render_ratings(w);
        }
    }
}

#[cfg(feature = "lab")]
impl Player {
    pub(super) fn test_ratings(&mut self, w: &App) {
        let first = self.list[0].clone();
        let n = self.list.len();
        let rev = self.ratings.generation;
        self.act(w, "rate-item", 0);
        let seq = self.ratings.next;
        assert!(self.ratings.pending.contains_key(&first.id));
        self.act(w, "rate-item", 0);
        assert_eq!(seq, self.ratings.next);
        self.message(w,json!({"op":"rating","revision":rev+1,"id":first.id,"seq":seq,"verified":true,"ids":[]}));
        assert_eq!(self.list.len(), n);
        self.message(
            w,
            json!({"op":"rating","revision":rev,"id":first.id,"seq":seq,"verified":true,"ids":[]}),
        );
        assert_eq!(self.list.len(), n - 1);
        self.cfg.current = Some(first.clone());
        self.render_ratings(w);
        assert!(!w.get_liked());
        self.act(w, "like", 0);
        assert!(w.get_rating_busy());
        let seq = self.ratings.next;
        self.cfg.current = Some(Item {
            kind: "song".into(),
            id: "example0123".into(),
            ..Default::default()
        });
        self.message(w,json!({"op":"rating","revision":rev,"id":first.id,"seq":seq,"verified":true,"ids":[first.id]}));
        assert!(!w.get_rating_busy() && !w.get_liked() && self.list.len() == n);
        self.cfg.current = Some(first.clone());
        self.render_ratings(w);
        assert!(w.get_liked());
        self.act(w, "like", 0);
        self.message(w,json!({"op":"error","task":"rating","id":first.id,"seq":self.ratings.next,"revision":rev}));
        assert!(w.get_liked() && !w.get_rating_busy());
        eprintln!("simulated rating add/remove, switch, duplicate, session change and error OK");
    }
}
