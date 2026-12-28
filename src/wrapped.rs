use super::*;
use crate::recap::{self, Report, Share};
use slint::SharedString;

fn strings(values: Vec<String>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(
        values
            .into_iter()
            .map(SharedString::from)
            .collect::<Vec<_>>(),
    ))
}
fn present(s: &str) -> String {
    if s.is_empty() {
        "—".into()
    } else {
        s.into()
    }
}
fn lead(r: &Report, i: usize) -> String {
    r.lists[i]
        .first()
        .map(|x| x.0.clone())
        .unwrap_or_else(|| "—".into())
}
pub(super) fn draw(w: &App, r: &Report, tab: usize) {
    let uk = w.get_uk_recap();
    let s = &r.summary;
    w.set_recap_span(r.span.as_str().into());
    w.set_recap_code(serde_json::to_string(s).unwrap_or_default().into());
    w.set_recap_heat(ModelRc::new(VecModel::from(r.heat.clone())));
    w.set_recap_dates(strings(r.dates.clone()));
    w.set_recap_stories(strings(vec![
        s.plays.to_string(),
        lead(r, 1),
        lead(r, 0),
        s.days.to_string(),
        present(&r.peak),
    ]));
    w.set_recap_details(strings(vec![
        if r.delta.is_empty() {
            r.span.clone()
        } else if uk {
            format!("{} за попередній період", r.delta)
        } else {
            format!("{} vs previous period", r.delta)
        },
        format!(
            "{}  ·  {}",
            if uk {
                "Виконавців"
            } else {
                "Artists"
            },
            s.artists
        ),
        format!(
            "{}  ·  {}",
            if uk {
                "Різних треків"
            } else {
                "Unique tracks"
            },
            r.unique
        ),
        format!(
            "{}  ·  {}",
            if uk {
                "Днів поспіль"
            } else {
                "Day streak"
            },
            r.streak
        ),
        r.span.clone(),
    ]));
    let rows = if tab < 6 {
        let list = &r.lists[tab];
        let max = list.first().map_or(1, |x| x.1);
        list.iter()
            .map(|(label, n)| RecapRow {
                title: label.as_str().into(),
                value: n.to_string().into(),
                fraction: *n as f32 / max as f32,
            })
            .collect::<Vec<_>>()
    } else {
        let names = if uk {
            [
                "Час слухання",
                "Найдовша сесія",
                "Рекорд дня",
                "Перша композиція",
                "Зміна лідера",
                "Пік активності",
            ]
        } else {
            [
                "Listening time",
                "Longest session",
                "Best day",
                "First track",
                "Leading artist shift",
                "Peak hour",
            ]
        };
        let measured = |s| {
            if r.measured {
                recap::duration(s)
            } else {
                "—".into()
            }
        };
        names
            .into_iter()
            .zip([
                measured(r.seconds),
                measured(r.longest),
                present(&r.record),
                present(&r.first),
                present(&r.trend),
                present(&r.peak),
            ])
            .map(|(name, value)| RecapRow {
                title: name.into(),
                value: value.into(),
                fraction: 0.,
            })
            .collect()
    };
    w.set_recap_rows(ModelRc::new(VecModel::from(rows)));
}

impl Player {
    pub(super) fn recap_action(&mut self, w: &App, op: &str, i: usize) {
        if op == "open" {
            w.set_recap_open(true);
            w.set_recap_slide(0);
            w.set_recap_tab(0);
        }
        if op == "period" {
            w.set_recap_period(i.min(4) as i32);
            w.set_recap_slide(0);
        }
        if op == "tab" {
            w.set_recap_tab(i.min(7) as i32);
        }
        let r = recap::report(
            &self.studio.log,
            w.get_recap_period(),
            chrono::Local::now().date_naive(),
        );
        let uk = w.get_uk_recap();
        w.set_recap_status("".into());
        if op == "compare" {
            let mine = &r.summary;
            let msg = match serde_json::from_str::<Share>(&w.get_recap_friend()) {
                Ok(f) if f.period == mine.period && f.through == mine.through => {
                    let (a, b, c) = if uk {
                        ("Запуски", "Дні", "Виконавці")
                    } else {
                        ("Plays", "Days", "Artists")
                    };
                    let mut base = format!(
                        "{a}  {} / {}     ·     {b}  {} / {}     ·     {c}  {} / {}",
                        mine.plays, f.plays, mine.days, f.days, mine.artists, f.artists
                    );
                    if !mine.top_artists.is_empty() && !f.top_artists.is_empty() {
                        let friend_set: std::collections::HashSet<String> = f
                            .top_artists
                            .iter()
                            .map(|s| s.trim().to_lowercase())
                            .filter(|s| !s.is_empty())
                            .collect();
                        let shared: Vec<&str> = mine
                            .top_artists
                            .iter()
                            .filter(|s| friend_set.contains(&s.trim().to_lowercase()))
                            .map(String::as_str)
                            .take(3)
                            .collect();
                        if !shared.is_empty() {
                            base.push_str(&format!(
                                "     ·     {}: {}",
                                if uk { "Спільні" } else { "Shared" },
                                shared.join(", ")
                            ));
                        }
                    }
                    base
                }
                _ => if uk {
                    "Встав код за той самий період і дату"
                } else {
                    "Paste a code for the same period and date"
                }
                .to_string(),
            };
            w.set_recap_status(msg.into());
            return;
        }
        if op == "export" {
            let path = studio::dir().join("Wrapped");
            let weak = w.as_weak();
            std::thread::spawn(move || {
                let ok = export(&r, &path, uk).is_ok();
                let _ = weak.upgrade_in_event_loop(move |w| {
                    w.set_recap_status(
                        match (ok, uk) {
                            (true, true) => "PNG збережено · Studio / Wrapped",
                            (true, false) => "Saved PNG · Studio / Wrapped",
                            (false, true) => "Не вдалося зберегти PNG",
                            _ => "PNG export failed",
                        }
                        .into(),
                    )
                });
                if ok {
                    let _ = std::process::Command::new(crate::platform::OPEN)
                        .arg(path)
                        .spawn();
                }
            });
            return;
        }
        draw(w, &r, w.get_recap_tab().max(0) as usize);
    }
}
fn esc(s: &str) -> String {
    let mut x = s.chars().take(25).collect::<String>();
    if s.chars().count() > 25 {
        x.push('…')
    }
    x.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
pub(super) fn export(r: &Report, path: &std::path::Path, uk: bool) -> Result<(), String> {
    use resvg::{tiny_skia, usvg};
    let mut opt = usvg::Options::default();
    let (family, font) = if cfg!(windows) {
        ("Segoe UI", "C:/Windows/Fonts/segoeuib.ttf")
    } else {
        (
            "DejaVu Sans",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        )
    };
    opt.fontdb_mut()
        .load_font_data(std::fs::read(font).map_err(|e| e.to_string())?);
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1080" height="1350">
 <defs><linearGradient id="a" x2="0.9" y2="1"><stop stop-color="#493072"/><stop offset="1" stop-color="#100e23"/></linearGradient>
 <linearGradient id="b"><stop stop-color="#ffb892"/><stop offset=".48" stop-color="#ffd7ef"/><stop offset="1" stop-color="#998bff"/></linearGradient></defs>
 <rect width="1080" height="1350" fill="url(#a)"/><g font-family="{family}" font-weight="700" fill="#fff6f2">
 <text x="76" y="117" font-size="46">NkShawa   /   WRAPPED</text><text x="76" y="186" font-size="32" fill="#dfcffa">{}</text>"##,
        r.span
    );
    for i in 0..32 {
        svg += &format!(
            r##"<ellipse cx="{}" cy="430" rx="{}" ry="240" transform="rotate({} 715 430)" stroke="url(#b)" fill="none" stroke-width="5"/>"##,
            615 + 8 * i,
            105 + i * 3,
            i * 3
        );
    }
    let plays = if uk { "запусків" } else { "plays" };
    svg += &format!(
        r##"<text x="70" y="482" font-size="{}">{}</text><text x="80" y="560" font-size="50">{plays}</text>"##,
        if r.summary.plays < 10000 { 156 } else { 108 },
        r.summary.plays
    );
    for (i, (title, val)) in [
        (if uk { "ВИКОНАВЕЦЬ" } else { "ARTIST" }, lead(r, 1)),
        (if uk { "КОМПОЗИЦІЯ" } else { "TRACK" }, lead(r, 0)),
        (
            if uk {
                "ДНІВ З МУЗИКОЮ"
            } else {
                "ACTIVE DAYS"
            },
            r.summary.days.to_string(),
        ),
    ]
    .iter()
    .enumerate()
    {
        let y = 760 + 172 * i;
        svg += &format!(
            r##"<path d="M76 {}H1004" stroke="#a398bd"/><text x="76" y="{y}" font-size="26" fill="#ffc5a7">{title}</text><text x="76" y="{}" font-size="{}">{}</text>"##,
            y - 49,
            y + 75,
            if val.chars().count() > 18 { 42 } else { 54 },
            esc(val)
        );
    }
    svg += "</g></svg>";
    let tree = usvg::Tree::from_str(&svg, &opt).map_err(|e| e.to_string())?;
    let mut pix = tiny_skia::Pixmap::new(1080, 1350).ok_or("pixmap")?;
    resvg::render(&tree, tiny_skia::Transform::identity(), &mut pix.as_mut());
    std::fs::create_dir_all(path).map_err(|e| e.to_string())?;
    image::save_buffer(
        path.join(format!(
            "Wrapped-{}.png",
            chrono::Local::now().format("%Y%m%d-%H%M%S-%3f")
        )),
        pix.data(),
        1080,
        1350,
        image::ColorType::Rgba8,
    )
    .map_err(|e| e.to_string())
}
