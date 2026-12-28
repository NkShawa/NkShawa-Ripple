use super::*;
use crate::platform::CommandExt;
use std::{io::Write, process::Stdio};

pub(super) fn request(req: Value) -> Option<Value> {
    let root = bridge::home();
    let mut p = crate::profiles::worker(root.join(crate::platform::PYTHON))
        .current_dir(root)
        .creation_flags(0x08000000)
        .args(["-I", "-B", "-X", "utf8", "-c", include_str!("discover.py")])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    writeln!(p.stdin.take()?, "{}", req).ok()?;
    let output = p.wait_with_output().ok()?;
    serde_json::from_slice(&output.stdout).ok()
}

pub(super) fn playlist(url: &str) -> Option<String> {
    let rest = url.trim().strip_prefix("https://")?;
    let (host, query) = rest.split_once("/playlist?")?;
    if !matches!(
        host,
        "music.youtube.com" | "www.youtube.com" | "youtube.com"
    ) {
        return None;
    }
    let id = query.split('&').find_map(|s| s.strip_prefix("list="))?;
    (id.len() >= 10
        && id.len() <= 160
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c)))
    .then(|| id.into())
}
fn strings(v: Vec<String>) -> ModelRc<slint::SharedString> {
    ModelRc::new(VecModel::from(
        v.into_iter().map(Into::into).collect::<Vec<_>>(),
    ))
}
impl Player {
    pub(super) fn suggest(&self, w: &App) {
        let text=w.get_query();
        let query=crate::quick::Query::new(&text);
        let mut seen = HashSet::new();
        let mut hits=Vec::new();
        let history=self.cfg.queries.iter().filter(|_|!w.get_private_session());
        let titles=self.list.iter().chain(&self.cfg.recent).chain(&self.cfg.saved)
            .flat_map(|t|[&t.artist,&t.title]).take(if text.trim().is_empty(){0}else{2500});
        for candidate in history.chain(titles){
            let key=norm(candidate);
            if key.is_empty() || !seen.insert(key) {continue}
            if let Some(rank)=query.score(candidate){
                hits.push((rank,candidate));
                if hits.len()==5 && hits.iter().all(|(n,_)|*n==0){break}
            }
        }
        hits.sort_by_key(|(rank,_)|*rank);
        let out=hits.into_iter().take(5).map(|(_,v)|v.clone()).collect();
        w.set_hints(strings(out));
    }
    pub(super) fn lookup(&self, w: &App, kind: &str, id: &str) {
        let seq = self.req;
        let post = self.post.clone();
        let req = json!({"kind":kind,"id":id,"account":w.get_account_name().as_str()});
        std::thread::spawn(move || {
            let data = request(req).unwrap_or_default();
            let _ = post.send(json!({"op":"discover-result","seq":seq,"data":data}));
        });
    }
    pub(super) fn looked_up(&mut self, w: &App, v: &mut Value) {
        let data = &mut v["data"];
        w.set_busy(false);
        if data["signin"]==true {
            w.set_reconnect(true);self.note(w,&language::text(w,"Sign in again"));
            if matches!(self.page.kind.as_str(),"smart"|"forgotten"){self.smart_rows(w,&self.page.clone(),&[],&[]);}
            return
        }
        if self.page.kind=="calendar"{
            if let Ok(events)=serde_json::from_value::<Vec<(String,String)>>(data["events"].take()){
                let (places,titles)=events.into_iter().unzip();
                w.set_event_places(strings(places));w.set_events(strings(titles));
                w.set_summary(language::text(w,"No upcoming concerts listed").into());
            }else{w.set_summary(language::text(w,"Concert service unavailable. Try again later.").into());}
            return
        }
        if !data.is_object() {
            self.note(w, &language::text(w, "Unable to load this selection"));
            return;
        }
        if data["removed"] == true {
            self.change(w, self.page.clone(), false, true);
            return;
        }
        if data["failed"] == true {
            self.note(w, &language::text(w, "History changed. Refresh and retry."));
            return;
        }
        let mut rows: Vec<Item> = serde_json::from_value(data["rows"].take()).unwrap_or_default();
        if matches!(self.page.kind.as_str(),"smart"|"forgotten"){
            let excluded:Vec<String>=serde_json::from_value(data["recent"].take()).unwrap_or_default();
            self.smart_rows(w,&self.page.clone(),&rows,&excluded);return
        }
        self.history_keys = serde_json::from_value(data["keys"].take()).unwrap_or_default();
        if self.page.kind == "history" {
            let dates: Vec<String> =
                serde_json::from_value(data["dates"].take()).unwrap_or_default();
            let mut unique = Vec::new();
            for date in &dates {
                if !unique.contains(date) {
                    unique.push(date.clone())
                }
            }
            w.set_dates(strings(unique));
            self.history_cache = rows
                .iter()
                .cloned()
                .zip(self.history_keys.clone())
                .zip(dates)
                .map(|((t, key), date)| (t, key, date))
                .collect();
            w.set_date_index(-1);

            w.set_day_labels(strings(
                self.history_cache.iter().map(|v| v.2.clone()).collect(),
            ));
        }
        if self.page.kind=="album" {
            self.album_summary(w,&rows,data);
        } else { w.set_summary(strval(data,"info").into()); }
        if rows.is_empty() {
            self.note(w, &language::text(w, "No results for this selection"));
        }
        self.request_album_art(w,&rows);
        self.enhance(&mut rows);
        self.list = rows;
        self.render(w);
        self.animate(w);
    }
    pub(super) fn album_summary(&self,w:&App,rows:&[Item],data:&Value){
        let mut fields=Vec::new();
        if let Some(first)=rows.first() {
            if !first.artist.is_empty(){fields.push(first.artist.clone());}
            let duration=rows.iter().map(|t|t.duration).sum();
            if duration>0 {fields.push(clock(duration));}
        }
        if !strval(data,"info").is_empty(){fields.push(strval(data,"info").to_string());}
        if !strval(data,"title").is_empty(){w.set_heading(strval(data,"title").into());}
        w.set_summary(fields.join("   ·   ").into());
    }
    pub(super) fn request_album_art(&mut self,w:&App,rows:&[Item]){
        for t in rows
            .iter()
            .filter(|t| !t.url.is_empty() && !t.art.is_empty())
            .take(60)
        {
            if !bridge::base().join("Covers").join(&t.art).is_file() {
                self.send(w, json!({"op":"cover","id":t.art,"url":t.url}));
            }
        }
    }
    pub(super) fn publish_rules(&self,w:&App){
        w.set_saved_rules(strings(if w.get_private_session(){vec![]}else{self.cfg.rules.clone()}));
    }
    pub(super) fn lens_action(&mut self, w: &App, k: &str, i: usize) {
        match k {
            "translate"=>{
                let lang=w.global::<Words>().get_code();
                let target=language::translation_language(lang.as_str());
                self.studio.translate(w,target,self.post.clone());
                return
            }
            "remove-rule"=>{
                if !w.get_private_session() && i<self.cfg.rules.len(){
                    let removed=self.cfg.rules.remove(i);
                    if self.cfg.rule==removed {self.cfg.rule.clear();w.set_rule("".into());}
                    self.publish_rules(w);self.save();
                }
                return
            }
            "bilingual" => return self.studio.translations(w, i == 1),
            "suggest" => return self.suggest(w),
            "clear" => {
                self.cfg.queries.clear();
                self.save();
                return self.suggest(w);
            }
            "day" => {
                w.set_forget(-1);
                let date = w.get_dates().row_data(i);
                w.set_date_index(if date.is_some() { i as i32 } else { -1 });
                let mut labels = Vec::new();
                self.list.clear();
                self.history_keys.clear();
                for (row, key, day) in &self.history_cache {
                    if date.as_ref().is_none_or(|s| s.as_str() == day) {
                        self.list.push(row.clone());
                        self.history_keys.push(key.clone());
                        labels.push(day.clone());
                    }
                }
                w.set_day_labels(strings(labels));
                w.set_scroll_id(w.get_scroll_id().wrapping_add(1));
                w.set_restore_y(0.);
                self.render(w);
                self.animate(w);
                return;
            }
            "drop" => {
                let index = w.get_drag_index();
                if index < 0 || !self.list.get(index as usize).is_some_and(Item::track) {
                    return;
                }
                w.set_picking(index);
                if i < self.cfg.playlists.len() {
                    self.act(w, "append", i);
                } else if i >= self.cfg.playlists.len() {
                    self.cloud_action(w, "append", i - self.cfg.playlists.len());
                }
                w.set_picking(-1);
                return;
            }
            "forget" => {
                if !w.get_busy() && self.page.kind == "history" && !cfg!(feature = "lab") {
                    if let Some(key) = self.history_keys.get(i).filter(|s| !s.is_empty()) {
                        self.busy_at = Instant::now();
                        w.set_busy(true);
                        self.lookup(w, "forget", key)
                    }
                }
                return;
            }
            "order" => {
                self.cfg.order.retain(|v| v != &i);
                self.cfg.order.insert(0, i);
                self.cfg.layout.show(w,&self.cfg.order);
                self.save();
                if self.page.page == 1 {
                    self.order_home();
                    self.render(w);
                }
                return;
            }
            "sort" => {
                match i {
                    0 => {
                        self.change(w, self.page.clone(), false, true);
                        return;
                    }
                    1 => self.list.sort_by_cached_key(|t| norm(&t.title)),
                    2 => self.list.sort_by_cached_key(|t| norm(&t.artist)),
                    3 => {
                        let counts = self.studio.counts();
                        self.list.sort_by_key(|t| {
                            std::cmp::Reverse(
                                counts
                                    .get(&(t.artist.clone(), t.title.clone()))
                                    .copied()
                                    .unwrap_or_default(),
                            )
                        })
                    }
                    _ => self.list.sort_by_key(|t| std::cmp::Reverse(t.duration)),
                }
                self.render(w);
                self.animate(w);
                return;
            }
            "profile" => {
                if i > 2 || cfg!(feature = "lab") {
                    return;
                }
                let base = std::env::var_os("NS_PROFILE_BASE")
                    .or_else(|| std::env::var_os("LOCALAPPDATA"))
                    .unwrap();
                let dir = if i == 0 {
                    std::path::PathBuf::from(&base)
                } else {
                    std::path::PathBuf::from(&base).join(format!("NkShawa/Profiles/{i}"))
                };
                if std::fs::create_dir_all(&dir).is_ok()
                    && Command::new(std::env::current_exe().unwrap())
                        .env("NS_PROFILE_BASE", base)
                        .env("LOCALAPPDATA", dir)
                        .env("NS_SLOT", i.to_string())
                        .spawn()
                        .is_ok()
                {
                    let _ = slint::quit_event_loop();
                } else {
                    self.note(w, "Profile unavailable");
                }
                return;
            }
            _ => (),
        }
        let input = w.get_lens_input().trim().to_string();
        let (id, name) = match k {
            "dated" => (String::new(), "Date added"),
            "genre" => (input, "Tagged artists"),
            "chart" => (
                if input.is_empty() {
                    "ZZ".into()
                } else {
                    input.to_uppercase()
                },
                "Charts",
            ),
            "moods" => (String::new(), "Moods & genres"),
            "releases" => (String::new(), "New releases"),
            "mixes" => (String::new(), "Personal mixes"),
            "following" => (String::new(), "From subscriptions"),
            "discography" => (self.page.id.clone(), "Discography"),
            "clips" => (self.page.id.clone(), "Videos"),
            "guest" => (self.page.name.clone(), "Appearances"),
            "calendar" => (self.page.name.clone(), "Concert calendar"),
            "concerts" => (self.page.name.clone(), "Live performances"),
            "editions" => (self.page.id.clone(), "Other editions"),
            "taste" => {
                let Some(id) = playlist(&input) else {
                    self.note(w, &language::text(w, "Paste a playlist link"));
                    return;
                };
                (id, "Taste Match")
            }
            "forgotten" => (String::new(), "Rediscover"),
            "smart" => {
                if !w.get_private_session() {
                    if !input.is_empty(){
                        self.cfg.rules.retain(|v|v!=&input);
                        self.cfg.rules.insert(0,input.clone());self.cfg.rules.truncate(24);
                        self.publish_rules(w);
                    }
                    self.cfg.rule = input.clone();
                    w.set_rule(input.as_str().into());
                    self.save();
                }
                (input, "Smart playlist")
            }
            _ => return,
        };
        self.change(
            w,
            View {
                page: 4,
                tab: w.get_tab(),
                id,
                kind: k.into(),
                name: language::text(w, name).to_string(),
                ..Default::default()
            },
            true,
            false,
        )
    }
    pub(super) fn order_home(&mut self) {
        let order = &self.cfg.order;
        self.list.sort_by_key(|t| {
            let key = match t.kind.as_str() {
                "song" => 0,
                "playlist" => 1,
                "album" => 2,
                "artist" => 3,
                _ => 4,
            };
            order.iter().position(|x| *x == key).unwrap_or(5 + key)
        });
    }
    pub(super) fn smart_rows(&mut self, w: &App, v: &View,online:&[Item],excluded:&[String]) {
        let counts = self.studio.counts();
        let mut seen = HashSet::new();
        let recent = &self.cfg.recent;
        let mut rows = self
            .cfg
            .saved
            .iter()
            .chain(online).chain(recent)
            .chain(self.cfg.playlists.iter().flat_map(|p| &p.1))
            .filter(|t| {
                t.track()
                    && (self.cfg.local_enabled || t.kind != "file")
                    && seen.insert(t.id.clone())
            })
            .filter(|t| {
                if v.kind == "forgotten" {
                    return !excluded.contains(&t.id) && self.cfg.saved.iter().chain(online).any(|x| x.id == t.id)
                        && !recent.iter().take(20).any(|r| r.id == t.id);
                }
                let text = norm(&format!("{} {} {}", t.artist, t.title, t.album));
                v.id.split_whitespace().all(|s| {
                    let n = s.get(1..).and_then(|x| x.parse::<u32>().ok());
                    match (s.as_bytes()[0], n) {
                        (b'>', Some(n)) => t.duration > n,
                        (b'<', Some(n)) => t.duration > 0 && t.duration < n,
                        (b'#', Some(n)) => {
                            counts
                                .get(&(t.artist.clone(), t.title.clone()))
                                .copied()
                                .unwrap_or_default()
                                >= n
                        }
                        _ => text.contains(&norm(s)),
                    }
                })
            })
            .cloned()
            .collect::<Vec<_>>();
        rows.shuffle(&mut rand::rng());
        for t in rows.iter().filter(|t|!t.url.is_empty()&&!t.art.is_empty()).take(50){
            if !bridge::base().join("Covers").join(&t.art).is_file(){self.send(w,json!({"op":"cover","id":t.art,"url":t.url}));}
        }
        self.list = rows;
        self.render(w);
        if self.list.is_empty() {
            self.note(w, &language::text(w, "No results for this selection"));
        }
    }
}
