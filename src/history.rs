//! Bounded resume records; media identity includes path, length and modification time.
use std::{collections::BTreeMap, path::Path, time::UNIX_EPOCH};
#[derive(Clone, Debug, PartialEq)]
pub struct Position {
    pub seconds: f64,
    pub duration: f64,
    pub title: i32,
}
#[derive(Default)]
pub struct History {
    position_bytes: usize,
    cleared_bytes: usize,
    cleared: BTreeMap<String, u64>,
    track_bytes: usize,
    entries: BTreeMap<String, (Position, u64)>,
    tracks: BTreeMap<String, (crate::playback::Tracks, u64)>,
}
impl History {
    pub fn identity(path: &Path) -> Option<String> {
        let full = path.canonicalize().ok()?;
        let meta = full.metadata().ok()?;
        let modified = meta
            .modified()
            .ok()?
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_nanos();
        Some(format!(
            "{}|{}|{modified}",
            full.to_str()?.to_lowercase(),
            meta.len()
        ))
    }
    pub fn read(path: &Path) -> Self {
        if path.metadata().is_ok_and(|m| m.len() > 1_048_576) {
            return Self::default();
        }
        let Ok(bytes) = std::fs::read(path) else {
            return Self::default();
        };
        let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
            return Self::default();
        };
        let mut history = Self::default();
        if value["format"] != 1 {
            return history;
        }
        if let Some(entries) = value["entries"].as_array() {
            for row in entries.iter().take(500) {
                if let (Some(key), Some(seconds), Some(duration), Some(title), Some(updated)) = (
                    row["key"].as_str(),
                    row["seconds"].as_f64(),
                    row["duration"].as_f64(),
                    row["title"].as_i64(),
                    row["updated"].as_u64(),
                ) && key.len() <= 8192
                    && (-1..=99999).contains(&title)
                {
                    history.remember(
                        key.to_owned(),
                        Position {
                            seconds,
                            duration,
                            title: title as i32,
                        },
                        updated,
                    );
                }
            }
        }
        if let Some(rows) = value["cleared"].as_array() {
            for row in rows.iter().take(500) {
                if let (Some(key), Some(stamp)) = (row["key"].as_str(), row["updated"].as_u64())
                    && key.len() <= 8192
                {
                    history.clear_position(key.to_owned(), stamp);
                }
            }
        }
        if let Some(entries) = value["tracks"].as_array() {
            for row in entries.iter().take(500) {
                if let (Some(key), Some(tracks), Some(updated)) = (
                    row["key"].as_str(),
                    crate::playback::Tracks::decode(&row["choice"]),
                    row["updated"].as_u64(),
                ) && key.len() <= 8192
                {
                    history.remember_tracks(key.into(), tracks, updated);
                }
            }
        }
        history
    }
    pub fn get(&self, key: &str) -> Option<Position> {
        self.entries.get(key).map(|e| e.0.clone())
    }
    pub fn get_tracks(&self, key: &str) -> Option<crate::playback::Tracks> {
        self.tracks.get(key).map(|r| r.0.clone())
    }
    pub fn remember_tracks(&mut self, key: String, tracks: crate::playback::Tracks, updated: u64) {
        if self.tracks.get(&key).is_some_and(|(_, old)| *old > updated) {
            return;
        }
        let size = Self::track_size(&key, &tracks);
        if key.len() > 8192 || size > 400_000 {
            return;
        }
        if let Some((old, _)) = self.tracks.remove(&key) {
            self.track_bytes -= Self::track_size(&key, &old);
        }
        self.tracks.insert(key, (tracks, updated));
        self.track_bytes += size;
        while self.tracks.len() > 500 || self.track_bytes > 400_000 {
            let Some(key) = self
                .tracks
                .iter()
                .min_by_key(|(_, v)| v.1)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            if let Some((old, _)) = self.tracks.remove(&key) {
                self.track_bytes -= Self::track_size(&key, &old);
            }
        }
    }
    // Count each escaped row once on insertion, not every prior row on every read.
    fn track_size(key: &str, tracks: &crate::playback::Tracks) -> usize {
        serde_json::to_string(key).unwrap().len() + tracks.encode().to_string().len() + 100
    }
    fn position_size(key: &str) -> usize {
        serde_json::to_string(key).unwrap().len() + 180
    }
    fn remove_clear(&mut self, key: &str) {
        if self.cleared.remove(key).is_some() {
            self.cleared_bytes -= Self::position_size(key);
        }
    }

    // Keep a bounded deletion timestamp, independent of the 500 live bookmarks.
    // An older window may still have a checkpoint waiting to be flushed.
    fn clear_position(&mut self, key: String, updated: u64) {
        if self.entries.get(&key).is_some_and(|(_, t)| *t >= updated)
            || self.cleared.get(&key).is_some_and(|t| *t >= updated)
        {
            return;
        }
        if self.entries.remove(&key).is_some() {
            self.position_bytes -= Self::position_size(&key);
        }
        if !self.cleared.contains_key(&key) {
            self.cleared_bytes += Self::position_size(&key);
        }
        self.cleared.insert(key, updated);
        while self.cleared.len() > 500 || self.cleared_bytes > 160_000 {
            let Some(oldest) = self
                .cleared
                .iter()
                .min_by_key(|(_, t)| **t)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            self.remove_clear(&oldest);
        }
    }
    pub fn remember(&mut self, key: String, position: Position, updated: u64) {
        if self
            .entries
            .get(&key)
            .is_some_and(|(_, old)| *old >= updated)
            || self.cleared.get(&key).is_some_and(|t| *t >= updated)
            || key.len() > 8192
            || !(-1..=99999).contains(&position.title)
            || !position.seconds.is_finite()
            || !position.duration.is_finite()
            || position.duration <= 0.0
        {
            return;
        }
        if position.seconds < 10.0 || position.seconds >= position.duration - 10.0 {
            self.clear_position(key, updated);
            return;
        }
        self.remove_clear(&key);
        if !self.entries.contains_key(&key) {
            self.position_bytes += Self::position_size(&key);
        }
        self.entries.insert(key, (position, updated));
        while self.entries.len() > 500 || self.position_bytes > 400_000 {
            let Some(key) = self
                .entries
                .iter()
                .min_by_key(|(_, v)| v.1)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            self.entries.remove(&key);
            self.position_bytes -= Self::position_size(&key);
        }
    }
    pub fn encode(&self) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "format":1,
            "entries":self.entries.iter().map(|(key,(p,updated))| serde_json::json!({"key":key,"seconds":p.seconds,"duration":p.duration,"title":p.title,"updated":updated})).collect::<Vec<_>>(),
            "cleared":self.cleared.iter().map(|(key,updated)|serde_json::json!({"key":key,"updated":updated})).collect::<Vec<_>>(),
            "tracks":self.tracks.iter().map(|(key,(choice,updated))|serde_json::json!({"key":key,"choice":choice.encode(),"updated":updated})).collect::<Vec<_>>()
        })).expect("validated finite resume positions")
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delayed_checkpoint_after_completion_or_reset_cannot_revive_a_bookmark() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("resume.json");
        let p = |seconds| Position {
            seconds,
            duration: 1000.,
            title: -1,
        };
        for seconds in [350., 999., 0.] {
            let mut h = History::default();
            h.remember("film".into(), p(120.), 90);
            h.remember("film".into(), p(seconds), 100);
            std::fs::write(&file, h.encode()).unwrap();
            let mut h = History::read(&file);
            for stamp in [99, 100] {
                h.remember("film".into(), p(43.), stamp);
                assert_eq!(h.get("film"), (seconds == 350.).then(|| p(350.)));
            }
            h.remember("film".into(), p(50.), 101);
            assert_eq!(h.get("film"), Some(p(50.)));
        }
    }

    #[test]
    fn history_size_budget_survives_replacement_deletion_and_eviction() {
        let mut h = History::default();
        for i in 0..1100 {
            let key = format!("{}-{}", i % 560, "🎥".repeat(90));
            let pos = Position {
                title: -1,
                duration: 200.,
                seconds: if i % 3 == 0 { 0. } else { 60. },
            };
            h.remember(key.clone(), pos, i);
            let mut tracks = crate::playback::Tracks {
                title: 0,
                audio: None,
                subtitle: None,
                external_subs: vec!["a".repeat((i % 5 * 600) as usize)],
            };
            h.remember_tracks(key.clone(), tracks.clone(), i);
            tracks.external_subs.clear();
            h.remember_tracks(key, tracks, i);
        }
        assert_eq!(
            h.position_bytes,
            h.entries
                .keys()
                .map(|k| History::position_size(k))
                .sum::<usize>()
        );
        assert_eq!(
            h.track_bytes,
            h.tracks
                .iter()
                .map(|(k, (t, _))| History::track_size(k, t))
                .sum::<usize>()
        );
        assert!(h.position_bytes <= 400_000 && h.track_bytes <= 400_000);
        assert!(h.cleared_bytes <= 160_000 && h.cleared.len() <= 500);
        assert!(h.encode().len() <= 1_048_576);
    }
    #[test]
    fn reordered_history_rows_preserve_newer_position_on_late_clear() {
        let mut h = History::default();
        for (updated, seconds) in [(25, 95.), (13, 60.), (12, 1.)] {
            h.remember(
                "film".into(),
                Position {
                    seconds,
                    duration: 200.,
                    title: 1,
                },
                updated,
            );
            assert_eq!(h.get("film").unwrap().seconds, 95.);
        }
        h.remember(
            "film".into(),
            Position {
                seconds: 199.,
                duration: 200.,
                title: 1,
            },
            26,
        );
        assert!(h.get("film").is_none());
    }
    #[test]
    fn large_history_reload_retains_escaped_names_positions_and_tracks() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("resume.json");
        let tracks = crate::playback::Tracks::capture(
            -1,
            &serde_json::json!([{"id":1,"type":"audio","lang":"spa","title":"Español · 5.1"}]),
            "1",
            "no",
        )
        .unwrap();
        let key = |i| format!(r"F:\Películas\🎞\日\{i}.mkv");
        let entries=(0..500).map(|i|serde_json::json!({"key":key(i),"seconds":20+i,"duration":600,"title":-1,"updated":i})).collect::<Vec<_>>();
        let choices = (0..500)
            .map(|i| serde_json::json!({"key":key(i),"choice":tracks.encode(),"updated":i}))
            .collect::<Vec<_>>();
        std::fs::write(
            &path,
            serde_json::to_vec(&serde_json::json!({"format":1,"entries":entries,"tracks":choices}))
                .unwrap(),
        )
        .unwrap();
        let started = std::time::Instant::now();
        let mut h = History::read(&path);
        println!("500+500 load_us={}", started.elapsed().as_micros());
        for i in 0..500 {
            assert_eq!(h.get(&key(i)).unwrap().seconds, (20 + i) as f64);
            assert_eq!(h.get_tracks(&key(i)).as_ref(), Some(&tracks));
        }
        for i in 0..500 {
            h.remember_tracks(key(i), tracks.clone(), 600 + i);
        }
        assert!(h.encode().len() < 1048576);
    }
    #[test]
    fn selections_survive_completed_position_and_stale_writes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("resume.json");
        let t = crate::playback::Tracks::capture(
            17,
            &serde_json::json!([{"type":"audio","id":2,"lang":"spa"}]),
            "2",
            "no",
        )
        .unwrap();
        let mut h = History::default();
        h.remember_tracks("movie".into(), t.clone(), 20);
        let mut stale = t.clone();
        stale.title = 1;
        h.remember_tracks("movie".into(), stale, 10);
        h.remember(
            "movie".into(),
            Position {
                seconds: 119.0,
                duration: 120.0,
                title: 17,
            },
            30,
        );
        std::fs::write(&path, h.encode()).unwrap();
        let h = History::read(&path);
        assert!(h.get("movie").is_none());
        assert_eq!(h.get_tracks("movie"), Some(t));
    }
    #[test]
    fn history_evicts_oldest_and_respects_its_read_size_limit() {
        let mut h = History::default();
        let p = Position {
            seconds: 30.0,
            duration: 120.0,
            title: -1,
        };
        for i in 0..600 {
            h.remember(i.to_string(), p.clone(), i);
        }
        assert_eq!(h.entries.len(), 500);
        assert!(h.get("0").is_none());
        assert!(h.get("599").is_some());
        for i in 600..800 {
            h.remember(format!("{i}{}", "x".repeat(8000)), p.clone(), i);
        }
        assert!(h.encode().len() < 1_048_576);
    }
    #[test]
    fn resume_roundtrip_completion_invalid_and_replaced_media() {
        let dir = tempfile::tempdir().unwrap();
        let media = dir.path().join("movie.mkv");
        std::fs::write(&media, b"original").unwrap();
        let key = History::identity(&media).unwrap();
        let mut h = History::default();
        let p = Position {
            seconds: 42.0,
            duration: 120.0,
            title: 17,
        };
        h.remember(key.clone(), p.clone(), 1);
        h.remember(
            "bad".into(),
            Position {
                seconds: f64::NAN,
                ..p.clone()
            },
            2,
        );
        assert!(h.get("bad").is_none());
        let file = dir.path().join("history.json");
        std::fs::write(&file, h.encode()).unwrap();
        assert_eq!(History::read(&file).get(&key), Some(p.clone()));
        std::fs::write(&media, b"different movie").unwrap();
        assert_ne!(History::identity(&media).unwrap(), key);
        h.remember(
            key.clone(),
            Position {
                seconds: 115.0,
                ..p
            },
            3,
        );
        assert!(h.get(&key).is_none());
        std::fs::write(&file, b"broken JSON").unwrap();
        assert!(History::read(&file).entries.is_empty());
    }
}
