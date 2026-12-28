//! The desktop transfer worker accepts library files only. Remote catalogue IDs,
//! URLs and ephemeral streaming-cache entries never become copy sources.
use super::*;
use std::path::Path;

fn audio_path(path: &str) -> bool {
    let p = Path::new(path);
    p.is_absolute()
        && !p.components().any(|c| {
            c.as_os_str()
                .eq_ignore_ascii_case(std::ffi::OsStr::new("AudioCache"))
        })
        && p.extension().and_then(|s| s.to_str()).is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "mp3" | "opus" | "flac" | "ogg" | "wav" | "m4a" | "aac"
            )
        })
}

fn plan(rows: &[Item], mut resolve: impl FnMut(&Item) -> Option<String>) -> (usize, Vec<String>) {
    let mut seen = HashSet::new();
    let mut files = Vec::new();
    let mut total = 0;
    for t in rows.iter().filter(|t| t.track()) {
        total += 1;
        if let Some(path) = resolve(t) {
            if audio_path(&path) && seen.insert(path.clone()) {
                files.push(path);
            }
        }
    }
    (total, files)
}

impl Player {
    pub(super) fn local_audio(&self, t: &Item) -> Option<String> {
        if !self.cfg.local_enabled || !t.track() {
            return None;
        }
        // Only library entries or a file explicitly assigned by the listener.
        let path = self.path(t)?;
        if t.kind == "file"
            && !self.index.get(&norm(&t.title)).is_some_and(|indices| {
                indices
                    .iter()
                    .filter_map(|&i| self.files.get(i))
                    .any(|f| f.id == path)
            })
            && !self.files.iter().any(|f| f.id == path)
        {
            return None;
        }
        audio_path(&path).then_some(path)
    }

    pub(super) fn save_selection(&mut self, w: &App, rows: &[Item]) {
        let (total, files) = plan(rows, |t| self.local_audio(t));
        let uk = w.global::<Words>().get_code() == "uk";
        let n = files.len();
        if n == 0 {
            let mut seen = HashSet::new();
            let online: Vec<Value> = rows
                .iter()
                .filter(|t| mp3_export::is_downloadable_track(t) && seen.insert(t.id.clone()))
                .take(100)
                .map(|t| {
                    json!({
                        "id": t.id,
                        "title": t.title,
                        "artist": t.artist,
                        "album": t.album,
                        "artist_id": t.artist_id,
                        "source": t.source,
                        "duration": t.duration,
                        "art": t.art,
                        "url": t.url,
                    })
                })
                .collect();
            if !online.is_empty() {
                w.invoke_show_transfers();
                w.set_tool_status(
                    if uk {
                        format!("Збереження офлайн · {} трек(ів)…", online.len())
                    } else {
                        format!("Saving offline · {} track(s)…", online.len())
                    }
                    .into(),
                );
                self.send(w, json!({"op": "pin_offline", "items": online}));
                return;
            }
        }
        let text = if n == 0 {
            if uk {
                "Немає доступних треків для збереження офлайн."
            } else {
                "No available tracks to save offline."
            }
            .to_string()
        } else if uk {
            format!("Вибрано треків — {total}   ·   Знайдено файлів — {n}   ·   Downloads/Offline")
        } else {
            format!("Tracks selected — {total}   ·   Files found — {n}   ·   Downloads/Offline")
        };
        w.invoke_show_transfers();
        w.set_tool_status(text.into());
        // Match the per-job limit in services.py without silently losing the tail.
        for batch in files.chunks(500) {
            if !services::copy_audio(self, w, batch) {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn audio_selection_counts_missing_rows_and_deduplicates_sources() {
        let root = std::env::temp_dir();
        let local = root.join("Song.FLAC").to_string_lossy().to_string();
        let song = Item {
            kind: "song".into(),
            ..Item::default()
        };
        let other = Item {
            kind: "album".into(),
            ..Item::default()
        };
        let input = [
            song.clone(),
            song.clone(),
            other,
            Item {
                kind: "song".into(),
                id: "missing".into(),
                ..Default::default()
            },
        ];
        assert_eq!(
            plan(&input, |t| t.id.is_empty().then(|| local.clone())),
            (3, vec![local])
        );
        assert!(!audio_path("https://example.invalid/a.mp3"));
        assert!(!audio_path("clip.wav"));
        assert!(!audio_path(
            &root.join("AudioCache/a.m4a").to_string_lossy()
        ));
        assert!(!audio_path(&root.join("not-a-track.txt").to_string_lossy()));
    }
}
