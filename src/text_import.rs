//! Bounded, session-only adapters for plain TTML and short text subtitles.
use std::{
    io::{Read, Write},
    path::Path,
};
#[derive(Default)]
pub struct Imports(Vec<(String, tempfile::TempPath)>);
impl Imports {
    pub fn original<'a>(&'a self, path: &'a str) -> &'a str {
        self.0
            .iter()
            .find(|(_, tmp)| **tmp == *Path::new(path))
            .map_or(path, |(original, _)| original)
    }
    pub fn restore_names(&self, list: &mut serde_json::Value) {
        if self.0.is_empty() {
            return;
        }
        if let Some(rows) = list.as_array_mut() {
            for row in rows {
                if let Some(v) = row.get_mut("external-filename")
                    && let Some(s) = v.as_str()
                {
                    let src = self.original(s);
                    if src != s {
                        *v = src.into();
                    }
                }
            }
        }
    }
    pub fn prepare(&mut self, path: &str, fps: Option<f64>) -> Result<String, String> {
        let p = Path::new(path);
        let ext = p
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !matches!(ext.as_str(), "ttml" | "dfxp" | "sub" | "mpl2") {
            return Ok(path.into());
        }
        let xml = ext == "ttml" || ext == "dfxp";
        let limit = 4_194_304;
        let mut data = Vec::new();
        let mut file = std::fs::File::open(p).map_err(|e| e.to_string())?;
        if !xml {
            // Recognize text before reading further. Binary VobSub stays native.
            Read::by_ref(&mut file)
                .take(8192)
                .read_to_end(&mut data)
                .map_err(|e| e.to_string())?;
            let prefix = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&data);
            if !matches!(prefix.trim_ascii_start().first(), Some(b'{' | b'[')) {
                return Ok(path.into());
            }
        }
        file.take(limit + 1 - data.len() as u64)
            .read_to_end(&mut data)
            .map_err(|e| e.to_string())?;
        let error = format!("{} · {}", crate::i18n::tr("Subtítulos"), ext);
        if data.len() > limit as usize {
            return if xml { Err(error) } else { Ok(path.into()) };
        }
        let Ok(text) = std::str::from_utf8(&data) else {
            if xml {
                return Err(error);
            }
            return Ok(path.into());
        };
        let text = text.trim_start_matches('\u{feff}');
        let body = if xml {
            ttml(text).ok_or(error)?
        } else if let Some(text) = short(text, fps) {
            text
        } else {
            return Ok(path.into());
        };
        // Re-import always reads the source. Keep earlier files alive while
        // mpv can still refer to the corresponding tracks.
        if let Some((_, f)) = self.0.iter().rev().find(|(k, _)| k == path)
            && std::fs::read(f).is_ok_and(|data| data == body.as_bytes())
        {
            return Ok(f.to_string_lossy().into_owned());
        }
        let mut file = tempfile::Builder::new()
            .prefix("CinePlayer-")
            .suffix(".srt")
            .tempfile()
            .map_err(|e| e.to_string())?;
        file.write_all(body.as_bytes()).map_err(|e| e.to_string())?;
        let tmp = file.into_temp_path();
        let name = tmp.to_string_lossy().into_owned();
        self.0.push((path.into(), tmp));
        Ok(name)
    }
}
// Only created on explicit request. The worker never owns an mpv pointer.
pub(crate) struct Watch {
    pub path: String,
    pub sid: String,
    samples: std::sync::mpsc::Receiver<Option<u64>>,
    _stop: std::sync::mpsc::Sender<()>,
    applied: Option<u64>,
    first_sample: bool,
    candidate: Option<u64>,
}
impl Watch {
    pub fn start(path: String, sid: String) -> Result<Self, String> {
        use std::{hash::Hasher, sync::mpsc, time::Duration};
        let (send, samples) = mpsc::sync_channel(1);
        let (stop, exit) = mpsc::channel();
        let filename = path.clone();
        std::thread::Builder::new()
            .name("subtitle-watch".into())
            .spawn(move || {
                let mut buffer = vec![0u8; 65536];
                // Large network SRTs: confirm edits twice, then periodically recheck
                // the content even if the editor preserves length and timestamp.
                let mut cached = None;
                let mut stable = 0;
                let mut sample = || -> Option<u64> {
                    let mut file = std::fs::File::open(&filename).ok()?;
                    let metadata = file.metadata().ok()?;
                    if !metadata.is_file() {
                        return None;
                    }
                    let size = metadata.len();
                    if size == 0 {
                        return None;
                    }
                    let stamp = metadata.modified().ok();
                    if size > 1024 * 1024
                        && stamp.is_some()
                        && let Some((len, time, digest)) = cached
                        && (len, time) == (size, stamp)
                        && (1..30).contains(&stable)
                    {
                        stable += 1;
                        return Some(digest);
                    }
                    let mut hash = std::collections::hash_map::DefaultHasher::new();
                    let mut left = size;
                    while left > 0 {
                        if !matches!(exit.try_recv(), Err(mpsc::TryRecvError::Empty)) {
                            return None;
                        }
                        let n = left.min(buffer.len() as u64) as usize;
                        file.read_exact(&mut buffer[..n]).ok()?;
                        hash.write(&buffer[..n]);
                        left -= n as u64;
                    }
                    let after = file.metadata().ok()?;
                    if (after.len(), after.modified().ok()) != (size, stamp) {
                        cached = None;
                        stable = 0;
                        return None;
                    }
                    let digest = hash.finish();
                    let entry = (size, stamp, digest);
                    stable = usize::from(cached == Some(entry));
                    cached = Some(entry);
                    Some(digest)
                };
                loop {
                    if send.send(sample()).is_err() {
                        break;
                    }
                    if !matches!(
                        exit.recv_timeout(Duration::from_secs(1)),
                        Err(mpsc::RecvTimeoutError::Timeout)
                    ) {
                        break;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            path,
            sid,
            samples,
            _stop: stop,
            applied: None,
            first_sample: true,
            candidate: None,
        })
    }
    pub fn poll(&mut self, m: &crate::mpv::Mpv) -> bool {
        let value = match self.samples.try_recv() {
            Ok(v) => v,
            Err(std::sync::mpsc::TryRecvError::Empty) => return true,
            Err(_) => return false,
        };
        if !self.matches(m) {
            return false;
        }
        // Only a valid first read is a baseline. If the editor was replacing
        // the file at activation, reload the first stable replacement.
        let baseline = std::mem::take(&mut self.first_sample);
        if let Some(v) = value
            && (baseline
                || (self.applied != value
                    && self.candidate == value
                    && m.command(&["sub-reload", &self.sid]).is_ok()))
        {
            self.applied = Some(v);
        }
        self.candidate = value;
        true
    }
    pub fn matches(&self, m: &crate::mpv::Mpv) -> bool {
        m.get("sid").as_deref() == Some(&self.sid)
            && m.get("current-tracks/sub/external-filename").as_deref() == Some(&self.path)
    }
}
fn timestamp(s: &str) -> Option<f64> {
    let s = s.trim();
    if let Some(ms) = s.strip_suffix("ms") {
        return Some(ms.parse::<f64>().ok()? / 1000.);
    }
    if let Some(sec) = s.strip_suffix('s') {
        return sec.parse().ok();
    }
    if let Some(min) = s.strip_suffix('m') {
        return Some(min.parse::<f64>().ok()? * 60.);
    }
    if let Some(hours) = s.strip_suffix('h') {
        return Some(hours.parse::<f64>().ok()? * 3600.);
    }
    let mut pieces = s.split(':');
    let h = pieces.next()?.parse::<u32>().ok()?;
    let m = pieces.next()?.parse::<u32>().ok()?;
    let sec = pieces.next()?.parse::<f64>().ok()?;
    (pieces.next().is_none() && m < 60 && (0.0..60.).contains(&sec))
        .then_some(h as f64 * 3600. + m as f64 * 60. + sec)
}
fn cue(out: &mut String, n: usize, a: f64, b: f64, text: &str) -> Option<()> {
    if !(0.0..360000.).contains(&a)
        || !(0.0..360000.).contains(&b)
        || b <= a
        || text.trim().is_empty()
    {
        return None;
    }
    if (a * 1000.).round() >= (b * 1000.).round() {
        return Some(());
    }
    let clock = |s: f64| {
        let v = (s * 1000.).round() as u64;
        format!(
            "{:02}:{:02}:{:02},{:03}",
            v / 3600000,
            v / 60000 % 60,
            v / 1000 % 60,
            v % 1000
        )
    };
    out.push_str(&format!(
        "{n}\n{} --> {}\n{}\n\n",
        clock(a),
        clock(b),
        text.trim()
    ));
    Some(())
}
fn interval(node: roxmltree::Node<'_, '_>, parent: (f64, f64)) -> Option<(f64, f64)> {
    if node.attribute("timeContainer") == Some("seq") {
        return None;
    }
    let time = |name, default| -> Option<f64> {
        let Some(raw) = node.attribute(name) else {
            return Some(default);
        };
        timestamp(raw).filter(|t| t.is_finite() && *t >= 0.)
    };
    let start = parent.0 + time("begin", 0.)?;
    let end = parent.0 + time("end", f64::INFINITY)?;
    let duration = time("dur", f64::INFINITY)?;
    Some((start, parent.1.min(end).min(start + duration)))
}
fn ttml(s: &str) -> Option<String> {
    let doc = roxmltree::Document::parse_with_options(
        s,
        roxmltree::ParsingOptions {
            nodes_limit: 100000,
            ..Default::default()
        },
    )
    .ok()?;
    if !doc.root_element().has_tag_name("tt") {
        return None;
    }
    let mut out = String::new();
    let mut n = 0;
    let mut work = 0usize;
    for p in doc.descendants().filter(|v| v.has_tag_name("p")) {
        if !p
            .descendants()
            .any(|node| node.is_text() && node.text().is_some_and(|s| !s.trim().is_empty()))
        {
            continue;
        }
        let mut ancestors: Vec<_> = p.ancestors().skip(1).filter(|a| a.is_element()).collect();
        if ancestors.len() > 64 || ancestors.iter().any(|a| a.has_tag_name("p")) {
            return None;
        }
        let mut bounds = (0., f64::INFINITY);
        while let Some(node) = ancestors.pop() {
            bounds = interval(node, bounds)?;
        }
        let bounds = interval(p, bounds)?;
        if bounds.0 >= bounds.1 {
            continue;
        }
        let mut parts = Vec::new();
        let mut edges = vec![bounds.0];
        // Traverse iteratively, clipping each child to its parent's active time.
        let mut stack = vec![(p, bounds)];
        for node in p.descendants().skip(1) {
            let parent_node = node.parent()?;
            while stack.last()?.0 != parent_node {
                stack.pop()?;
            }
            if stack.len() > 64 {
                return None;
            }
            let parent = stack.last()?.1;
            let (a, b) = if node.is_element() {
                interval(node, parent)?
            } else {
                parent
            };
            if node.is_element() {
                stack.push((node, (a, b)));
            }
            if a >= b {
                continue;
            }
            let body = if node.has_tag_name("br") {
                "\n".to_string()
            } else if node.is_text() {
                node.text()?
                    .replace(['\n', '\r'], " ")
                    .replace('<', "<\u{2060}")
                    .replace('{', "{\u{2060}")
            } else {
                continue;
            };
            // A paragraph without its own end may contain only timed spans.
            if !b.is_finite() {
                if body.trim().is_empty() {
                    continue;
                }
                return None;
            }
            parts.push((a, b, body));
            edges.extend([a, b]);
        }
        edges.sort_unstable_by(f64::total_cmp);
        edges.dedup();
        work = work.checked_add(parts.len().checked_mul(edges.len())?)?;
        if work > 4_000_000 {
            return None;
        }
        for range in edges.windows(2) {
            let mut line = String::new();
            for (a, b, body) in &parts {
                if *a <= range[0] && *b > range[0] {
                    if body == "\n" && line.ends_with('\n') {
                        line.push('\u{2060}');
                    }
                    line.push_str(body);
                }
            }
            if line.trim().is_empty() {
                continue;
            }
            n += 1;
            cue(&mut out, n, range[0], range[1], &line)?;
            if out.len() > 16 * 1024 * 1024 {
                return None;
            }
        }
    }
    (!out.is_empty()).then_some(out)
}
fn short(s: &str, fps: Option<f64>) -> Option<String> {
    let s = s.trim_start();
    let mut out = String::new();
    let (a, b, mut rate) = if s.starts_with('[') {
        ('[', ']', 10.)
    } else {
        ('{', '}', fps.unwrap_or(0.))
    };
    for (i, line) in s
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .enumerate()
    {
        if i >= 100_000 || out.len() > 16 * 1024 * 1024 {
            return None;
        }
        let (start, rest) = line.strip_prefix(a)?.split_once(b)?;
        let (end, text) = rest.strip_prefix(a)?.split_once(b)?;
        // Avoid flattening native formatting on movie-length tracks.
        if s.len() > 8192 && (a == '[' || text.contains('{') || text.contains('<')) {
            return None;
        }
        if a == '{' && i == 0 && start == end && matches!(start, "0" | "1") {
            rate = text.parse().ok()?;
            continue;
        }
        if !(1.0..=240.).contains(&rate) {
            return None;
        }
        cue(
            &mut out,
            i + 1,
            start.parse::<f64>().ok()? / rate,
            end.parse::<f64>().ok()? / rate,
            &text.replace('|', "\n"),
        )?;
    }
    (!out.is_empty()).then_some(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipped_nested_spans_empty_lines_and_literal_markup() {
        let text=ttml("<tt><body begin='2s'><p> </p><p begin='1s' dur='3s' end='9s'>A<span begin='1s' end='2s'>B</span></p></body></tt>").unwrap();
        assert_eq!(
            text,
            "1\n00:00:03,000 --> 00:00:04,000\nA\n\n2\n00:00:04,000 --> 00:00:05,000\nAB\n\n3\n00:00:05,000 --> 00:00:06,000\nA\n\n"
        );
        assert!(
            ttml("<tt><p end='2s'>&lt;i&gt;A&lt;/i&gt;<br/><br/>B</p></tt>")
                .unwrap()
                .contains("<\u{2060}i>A<\u{2060}/i>\n\u{2060}\nB")
        );
        assert!(ttml("<tt><p begin='2s' end='4s' dur='NaNs'>A</p></tt>").is_none());
    }
    #[test]
    fn span_times_bound_untimed_paragraphs() {
        let xml = "<tt><body begin='0.5h'><p>\n<span begin='0.5m' dur='2s'>One</span>\n<span begin='1m' dur='2s'>Two</span>\n</p></body></tt>";
        let result = ttml(xml).unwrap();
        assert!(result.contains("00:30:30,000 --> 00:30:32,000\nOne"));
        assert!(result.contains("00:31:00,000 --> 00:31:02,000\nTwo"));
        assert!(ttml("<tt><p>Unbounded</p></tt>").is_none());
    }
    #[test]
    fn microdvd_whitespace_bom_and_length_preserve_movie_fps() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("movie.sub");
        let name = path.to_str().unwrap();
        let mut imports = Imports::default();
        let mut body = String::from("\u{feff}\r\n{60}{90}Hola\r\n\r\n");
        for i in 0..2000 {
            body.push_str(&format!("{{{}}}{{{}}}Texto\n", 100 + i * 30, 129 + i * 30));
        }
        std::fs::write(&path, body).unwrap();
        let result = imports.prepare(name, Some(30.)).unwrap();
        let text = std::fs::read_to_string(result).unwrap();
        assert!(text.contains("00:00:02,000 --> 00:00:03,000"));
        assert_eq!(text.matches(" --> ").count(), 2001);
        std::fs::write(&path, [0, 0, 1, 186]).unwrap();
        assert_eq!(imports.prepare(name, Some(30.)).unwrap(), name);
    }
    #[test]
    fn reimport_sees_edits_and_frame_rate_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("file.sub");
        let name = path.to_str().unwrap();
        std::fs::write(&path, "{240}{480}First").unwrap();
        let mut imports = Imports::default();
        let a = imports.prepare(name, Some(24.)).unwrap();
        assert_eq!(imports.prepare(name, Some(24.)).unwrap(), a);
        let b = imports.prepare(name, Some(30.)).unwrap();
        assert!(
            std::fs::read_to_string(&b)
                .unwrap()
                .contains("00:00:08,000")
        );
        std::fs::write(&path, "{240}{480}Other").unwrap();
        let c = imports.prepare(name, Some(30.)).unwrap();
        assert!(std::fs::read_to_string(&c).unwrap().contains("Other"));
        assert!(std::fs::read_to_string(&a).unwrap().contains("First"));
        drop(imports);
        assert!(!Path::new(&a).exists() && !Path::new(&b).exists() && !Path::new(&c).exists());
    }
    #[test]
    fn plain_text_and_malformed() {
        let xml = r#"<tt xmlns="http://www.w3.org/ns/ttml"><body><p begin="00:00:01.100" dur="1500ms">A &amp; B<br/>C</p></body></tt>"#;
        assert_eq!(
            ttml(xml).unwrap(),
            "1\n00:00:01,100 --> 00:00:02,600\nA & B\nC\n\n"
        );
        assert!(ttml("<!DOCTYPE tt><tt/>").is_none());
        assert!(ttml("<tt><p begin='NaNs' end='2s'>X</p></tt>").is_none());
        assert!(
            short("{1}{1}25\n{2}{35}Hola", None)
                .unwrap()
                .contains("00:00:00,080")
        );
        assert!(short("[0][14]Hola", None).unwrap().contains("00:00:01,400"));
    }
}
