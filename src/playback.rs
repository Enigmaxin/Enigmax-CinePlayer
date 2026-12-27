//! Stable per-media track choices, including disabled and external subtitles.
use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq)]
pub enum Selection {
    Off,
    Track {
        id: u64,
        source: Option<i64>,
        index: Option<i64>,
        language: String,
        name: String,
        codec: String,
        external: Option<String>,
    },
}
fn text(v: &Value, key: &str, max: usize) -> String {
    v[key]
        .as_str()
        .filter(|s| s.len() <= max)
        .unwrap_or_default()
        .into()
}
pub fn local_path(s: &str) -> bool {
    !s.is_empty() && s.len() <= 32768 && !s.contains("://") && !s.contains('\0')
}
fn path_key(s: &str) -> String {
    s.replace('\\', "/").to_lowercase()
}

// Keep first-seen order so reloading a file doesn't renumber its streams.
// For old histories the selected path might not even be in the first 32.
fn subtitle_paths<'a>(
    paths: impl Iterator<Item = &'a str>,
    selected: Option<&Selection>,
) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut out: Vec<_> = paths
        .filter(|p| local_path(p) && seen.insert(path_key(p)))
        .take(32)
        .map(str::to_owned)
        .collect();
    if let Some(Selection::Track {
        external: Some(path),
        ..
    }) = selected
        && !seen.contains(&path_key(path))
    {
        if out.len() == 32 {
            out.pop();
        }
        out.push(path.clone());
    }
    out
}
impl Selection {
    fn track(v: &Value) -> Option<Self> {
        let id = v["id"].as_u64().filter(|id| (1..=1_000_000).contains(id))?;
        let external = v["external-filename"]
            .as_str()
            .filter(|s| local_path(s) && v["type"] != "audio")
            .map(str::to_owned);
        Some(Self::Track {
            id,
            source: v["src-id"].as_i64(),
            index: v["ff-index"].as_i64(),
            language: text(v, "lang", 128),
            name: text(v, "title", 1024),
            codec: text(v, "codec", 128),
            external,
        })
    }
    fn decode(v: &Value) -> Option<Self> {
        if v.as_str() == Some("no") {
            Some(Self::Off)
        } else {
            Self::track(v)
        }
    }
    fn encode(&self) -> Value {
        match self {
            Self::Off => json!("no"),
            Self::Track {
                id,
                source,
                index,
                language,
                name,
                codec,
                external,
            } => {
                json!({"id":id,"src-id":source,"ff-index":index,"lang":language,"title":name,"codec":codec,"external-filename":external})
            }
        }
    }
    fn capture(list: &[Value], kind: &str, id: &str) -> Option<Self> {
        if id == "no" {
            return Some(Self::Off);
        }
        let id = id.parse::<u64>().ok()?;
        let mut selected = list
            .iter()
            .find(|r| r["type"] == kind && r["id"].as_u64() == Some(id))
            .and_then(Self::track)?;
        if let Self::Track {
            source: source @ Some(_),
            external: None,
            ..
        } = &mut selected
            && list
                .iter()
                .filter(|r| r["type"] == kind && r["src-id"].as_i64() == *source)
                .nth(1)
                .is_some()
        {
            *source = None;
        }
        Some(selected)
    }
    pub fn resolve(&self, list: &[Value], kind: &str) -> Option<String> {
        let Self::Track {
            id,
            source,
            index,
            language,
            name,
            codec,
            external,
        } = self
        else {
            return Some("no".into());
        };
        // A placeholder can become unique when another stream is dropped.
        // A matching id must never override a known language conflict.
        let external_key = external.as_deref().map(path_key);
        let unique_source = source.is_some_and(|n| {
            list.iter()
                .filter(|r| {
                    r["type"] == kind
                        && r["src-id"].as_i64() == Some(n)
                        && (kind != "sub"
                            || r["external-filename"]
                                .as_str()
                                .filter(|s| local_path(s))
                                .map(path_key)
                                == external_key)
                })
                .take(2)
                .count()
                == 1
        });
        let mut ranked = Vec::new();
        for r in list.iter().filter(|r| r["type"] == kind) {
            let Some(Self::Track {
                id: other,
                source: os,
                index: oi,
                language: ol,
                name: on,
                codec: oc,
                external: oe,
            }) = Self::track(r)
            else {
                continue;
            };
            if oe.as_deref().map(path_key) != external_key {
                continue;
            }
            let stable = unique_source && source == &os;
            if (!language.is_empty() && !ol.is_empty() && !language.eq_ignore_ascii_case(&ol))
                || (external.is_none() && !name.is_empty() && !on.is_empty() && name != &on)
                || (!stable && !codec.is_empty() && !oc.is_empty() && codec != &oc)
            {
                continue;
            }
            let score = i32::from(external.is_some()) * 20_000
                + i32::from(stable) * 10_000
                + i32::from(index.is_some() && index == &oi) * 5_000
                + i32::from(!language.is_empty() && language.eq_ignore_ascii_case(&ol)) * 500
                + i32::from(!name.is_empty() && name == &on) * 1_000
                + i32::from(!codec.is_empty() && codec == &oc) * 100
                + i32::from(id == &other) * 10;
            if score > 0 {
                ranked.push((score, other));
            }
        }
        ranked.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        ranked.first().map(|(_, id)| id.to_string())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Tracks {
    pub title: i32,
    pub audio: Option<Selection>,
    pub subtitle: Option<Selection>,
    pub external_subs: Vec<String>,
}
impl Tracks {
    pub fn capture(title: i32, list: &Value, audio: &str, subtitle: &str) -> Option<Self> {
        let list = list.as_array()?;
        if list.is_empty() || list.len() > 256 {
            return None;
        }
        let audio = Selection::capture(list, "audio", audio);
        let subtitle = Selection::capture(list, "sub", subtitle);
        if audio.is_none() && list.iter().any(|r| r["type"] == "audio") {
            return None;
        }
        let external_subs = subtitle_paths(
            list.iter()
                .filter(|r| r["type"] == "sub" && r["external"] == true)
                .filter_map(|r| r["external-filename"].as_str()),
            subtitle.as_ref(),
        );
        Some(Self {
            title,
            audio,
            subtitle,
            external_subs,
        })
    }
    pub fn encode(&self) -> Value {
        json!({"title":self.title,"audio":self.audio.as_ref().map(Selection::encode),"subtitle":self.subtitle.as_ref().map(Selection::encode),"external_subs":self.external_subs})
    }
    pub fn decode(v: &Value) -> Option<Self> {
        let title = v["title"].as_i64().filter(|n| (-1..=99999).contains(n))? as i32;
        let subtitle = Selection::decode(&v["subtitle"]);
        let external_subs = subtitle_paths(
            v["external_subs"]
                .as_array()?
                .iter()
                .take(256)
                .filter_map(Value::as_str),
            subtitle.as_ref(),
        );
        Some(Self {
            title,
            audio: Selection::decode(&v["audio"]),
            subtitle,
            external_subs,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formerly_shared_source_cannot_steal_another_language() {
        for kind in ["audio", "sub"] {
            let mut rows = json!([{"id":1,"type":kind,"lang":"eng","src-id":0},{"id":2,"type":kind,"lang":"spa","src-id":0}]);
            let t = Tracks::capture(-1, &rows, "2", "2").unwrap();
            let t = Tracks::decode(&t.encode()).unwrap();
            let selected = if kind == "audio" { t.audio } else { t.subtitle }.unwrap();
            let legacy = Selection::track(&rows[1]).unwrap();
            rows[1]["src-id"] = json!(1);
            for choice in [selected, legacy] {
                assert_eq!(
                    choice.resolve(rows.as_array().unwrap(), kind).as_deref(),
                    Some("2")
                );
            }
        }
    }

    #[test]
    fn external_streams_share_one_path_and_recover_the_selected_stream() {
        let rows = json!([{"type":"sub","id":1,"external":true,"external-filename":"C:\\Mix.mks","src-id":1,"ff-index":0},
            {"type":"sub","id":2,"external":true,"external-filename":"c:/mix.mks","src-id":2,"ff-index":1}]);
        let t = Tracks::capture(-1, &rows, "no", "2").unwrap();
        assert_eq!(t.external_subs.len(), 1);
        let mut saved = t.encode();
        saved["external_subs"] = json!(["C:\\Mix.mks", "C:\\Mix.mks"]);
        let t = Tracks::decode(&saved).unwrap();
        assert_eq!(t.external_subs.len(), 1);
        let mut next = rows;
        next[1]["id"] = json!(7);
        assert_eq!(
            t.subtitle
                .unwrap()
                .resolve(next.as_array().unwrap(), "sub")
                .as_deref(),
            Some("7")
        );
    }

    #[test]
    fn external_limit_keeps_the_selected_file_even_in_old_histories() {
        let rows=Value::Array((1..=40).map(|id|json!({"type":"sub","id":id,"external":true,"external-filename":format!("D:/{id}.srt")})).collect());
        for id in 1..=40 {
            let t = Tracks::capture(-1, &rows, "no", &id.to_string()).unwrap();
            let mut old = t.encode();
            old["external_subs"] =
                json!((1..=32).map(|k| format!("D:/{k}.srt")).collect::<Vec<_>>());
            for restored in [t, Tracks::decode(&old).unwrap()] {
                assert_eq!(restored.external_subs.len(), 32);
                assert!(restored.external_subs.contains(&format!("D:/{id}.srt")));
            }
        }
    }

    #[test]
    fn duplicated_source_ids_do_not_switch_language_when_indexes_change() {
        for kind in ["audio", "sub"] {
            let old = json!({"id":1,"type":kind,"lang":"spa","src-id":0,"ff-index":2});
            let new = json!([{"id":1,"type":kind,"lang":"eng","src-id":0,"ff-index":2},{"id":3,"type":kind,"lang":"spa","src-id":0,"ff-index":5}]);
            assert_eq!(
                Selection::track(&old)
                    .unwrap()
                    .resolve(new.as_array().unwrap(), kind)
                    .as_deref(),
                Some("3")
            );
        }
    }
    #[test]
    fn choices_survive_reordered_ids_and_disabled_subtitles() {
        let old = json!([{"type":"audio","id":1,"src-id":4352,"lang":"eng","codec":"dts"},{"type":"audio","id":2,"src-id":4353,"lang":"spa","codec":"dts"}]);
        let t = Tracks::capture(17, &old, "2", "no").unwrap();
        let new = json!([{"type":"audio","id":2,"src-id":4352,"lang":"eng","codec":"dts"},{"type":"audio","id":4,"src-id":4353,"lang":"spa","codec":"dts"}]);
        assert_eq!(
            t.audio
                .as_ref()
                .unwrap()
                .resolve(new.as_array().unwrap(), "audio")
                .as_deref(),
            Some("4")
        );
        assert_eq!(
            t.subtitle
                .as_ref()
                .unwrap()
                .resolve(new.as_array().unwrap(), "sub")
                .as_deref(),
            Some("no")
        );
        assert_eq!(Tracks::decode(&t.encode()), Some(t));
    }
    #[test]
    fn external_selection_is_not_confused_with_an_embedded_track() {
        let old = json!([{"type":"sub","id":2,"external":true,"external-filename":"C:\\Subtitles\\Spanish.srt"}]);
        let t = Tracks::capture(-1, &old, "no", "2").unwrap();
        let new = json!([{"type":"sub","id":2},{"type":"sub","id":7,"external":true,"external-filename":"c:/subtitles/spanish.srt"}]);
        assert_eq!(
            t.subtitle
                .unwrap()
                .resolve(new.as_array().unwrap(), "sub")
                .as_deref(),
            Some("7")
        );
        assert!(!local_path("https://example.org/a.srt"));
    }
}
