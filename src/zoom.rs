//! Session-only zoom. Never crop a packed frame across its eye boundary.
use crate::{
    mpv::Mpv,
    player::{self, State},
    popup::{self, Entry},
    windows::Menu,
};
use cineplayer_core::stereo::{Delivery, Layout, Output};

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub enum Zoom {
    #[default]
    Original,
    Fill([f64; 2]),
    Manual(u32),
}
impl Zoom {
    pub fn active(self) -> bool {
        self != Self::Original
    }
}
pub fn menu(m: &Mpv, image: &Menu, s: &State) -> Result<(), String> {
    image.submenu("Zoom", options(m, s)?)
}
fn options(m: &Mpv, s: &State) -> Result<Menu, String> {
    let z = Menu::new()?;
    z.item(26, "Original", !s.zoom.active())?;
    let fill = matches!(s.zoom, Zoom::Fill(_));
    if fill {
        z.item(27, &format!("Llenar pantalla: {} %", percent(m, s)), true)?;
    } else {
        z.item(27, "Llenar pantalla", false)?;
    }
    let label = match s.zoom {
        Zoom::Manual(p) => format!("Zoom manual: {p} %"),
        _ => "Zoom manual".into(),
    };
    z.item(28, &label, matches!(s.zoom, Zoom::Manual(_)))?;
    z.separator();
    z.item(29, "Restablecer", false)?;
    Ok(z)
}
fn entries(p: u32, max: u32) -> Vec<Entry> {
    let i = p - 100;
    let mut label = Entry::action(18001, format!("{}: {p} %", crate::i18n::tr("Zoom")));
    label.controls = Some([
        (i > 0).then_some(18099 + i),
        (p < max).then_some(18101 + i),
        Some(18100),
    ]);
    vec![label, popup::slider_row(18002, 18100, max - 100, i)]
}

// Sample sparse rows and columns of the decoded image once on explicit Fill. Require
// matching, sharply bounded black bars. Ignore fades, dark scenes and noise.
fn bars(w: usize, h: usize, stride: usize, data: &[u8], layout: Layout) -> [f64; 2] {
    let eyes = if layout.packed() { 2 } else { 1 };
    let ew = if layout.horizontal() { w / eyes } else { w };
    let eh = if layout.horizontal() { h } else { h / eyes };
    if ew < 96 || eh < 96 {
        return [1.; 2];
    }
    let measure = |horizontal: bool| {
        let (length, cross) = if horizontal { (ew, eh) } else { (eh, ew) };
        let edge = |eye: usize, end: bool| {
            let origin = if layout.horizontal() {
                eye * ew * 4
            } else {
                eye * eh * stride
            };
            let mut first = None;
            for i in 0..length / 4 {
                let axis = if end { length - 1 - i } else { i };
                let lit = (1..64)
                    .filter(|col| {
                        let sample = col * cross / 64;
                        let at = origin
                            + if horizontal {
                                sample * stride + axis * 4
                            } else {
                                axis * stride + sample * 4
                            };
                        data[at..at + 3].iter().any(|v| *v > 16)
                    })
                    .count();
                if lit > 2 {
                    first.get_or_insert(i);
                }
                if let Some(start) = first {
                    if lit >= 14 {
                        return start;
                    }
                    if i - start > 4 {
                        return 0;
                    }
                }
            }
            0
        };
        let (mut low, mut high) = (length, 0);
        for eye in 0..eyes {
            for end in [false, true] {
                let d = edge(eye, end);
                low = low.min(d);
                high = high.max(d);
            }
        }
        if low < length / 50 || high - low > 4.max(length / 200) {
            1.
        } else {
            length as f64 / (length - 2 * low) as f64
        }
    };
    [measure(true), measure(false)]
}

// Request the current decoded frame, before the VO applies zoom, subtitles or
// repacking. This downloads one frame on demand, without changing decoding.
fn detect(m: &Mpv, s: &State) -> Result<[f64; 2], String> {
    let layout = if m.get("vf").is_some_and(|v| v.contains("stereo3d")) {
        Layout::Mono
    } else {
        s.effective(m)
    };
    let saved = m.get("screenshot-sw").ok_or("screenshot-sw")?;
    if saved != "yes" {
        m.set("screenshot-sw", "yes")?;
    }
    let result = m.with_frame("video", |w, h, stride, data| {
        bars(w, h, stride, data, layout)
    });
    if saved != "yes" {
        m.set("screenshot-sw", &saved)?;
    }
    Ok(result.unwrap_or([1.; 2]))
}
fn num(m: &Mpv, key: &str) -> Option<f64> {
    m.get(key)?
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v > 0.)
}
#[derive(Clone, Copy, Debug)]
struct Geometry {
    ratio: f64,
    packed: bool,
    frame: bool,
    eye_fit: f64,
}
fn geometry(m: &Mpv, s: &State) -> Option<Geometry> {
    let layout = s.effective(m);
    let packed = layout.packed() && s.prefs.output == Output::Original;
    let frame = packed && s.prefs.delivery == Delivery::FramePack;
    let aspect = num(m, "video-aspect-override")
        .or_else(|| num(m, "video-dec-params/aspect"))
        .or_else(|| Some(num(m, "video-params/w")? / num(m, "video-params/h")?))?;
    let screen = num(m, "osd-width")? / num(m, "osd-height")?;
    let eye_fit = if frame {
        let (_, _, a) = layout
            .eye(
                num(m, "video-params/w")? as u32,
                num(m, "video-params/h")? as u32,
            )
            .ok()?;
        s.prefs.aspect.unwrap_or(a) / (16. / 9.)
    } else {
        1.
    };
    Some(Geometry {
        ratio: if frame { 1. } else { aspect / screen },
        packed,
        frame,
        eye_fit,
    })
}
fn factor(z: Zoom, g: Geometry) -> f64 {
    match z {
        Zoom::Original => 1.,
        Zoom::Manual(p) => f64::from(p.clamp(100, 1600)) / 100.,
        Zoom::Fill([bx, by]) => {
            let r = if g.frame { g.eye_fit } else { g.ratio };
            (bx * (1. / r).max(1.)).max(by * r.max(1.)).min(16.)
        }
    }
}
fn set_number(m: &Mpv, key: &str, v: f64) -> Result<(), String> {
    if m.get(key)
        .and_then(|s| s.parse::<f64>().ok())
        .is_none_or(|old| (old - v).abs() > 1e-6)
    {
        m.set(key, &format!("{v:.9}"))?;
    }
    Ok(())
}
pub fn reset_output(m: &Mpv) -> Result<(), String> {
    for key in [
        "video-pan-x",
        "video-pan-y",
        "video-align-x",
        "video-align-y",
        "panscan",
    ] {
        set_number(m, key, 0.)?;
    }
    drag_enabled(m, false)?;
    if m.get("keepaspect").as_deref() == Some("no") {
        m.set("keepaspect", "yes")?;
    }
    if m.get("stretch-image-subs-to-screen").as_deref() == Some("yes") {
        m.set("stretch-image-subs-to-screen", "no")?;
    }
    if m.get("sub-ass-force-margins").as_deref() == Some("yes") {
        m.set("sub-ass-force-margins", "no")?;
    }
    set_number(m, "video-zoom", 0.)?;
    set_number(m, "video-scale-x", 1.)?;
    set_number(m, "video-scale-y", 1.)?;
    if m.get("glsl-shader-opts")
        .is_some_and(|v| v.contains("cine_zoom_"))
    {
        m.set("glsl-shader-opts", "")?;
    }
    Ok(())
}
fn percent(m: &Mpv, s: &State) -> u32 {
    geometry(m, s).map_or(100, |g| {
        (factor(s.zoom, g) * 100.).round().clamp(100., 1600.) as u32
    })
}
fn drag_enabled(m: &Mpv, yes: bool) -> Result<(), String> {
    let key = "user-data/enigmax-zoom-drag";
    let v = if yes { "yes" } else { "no" };
    if m.user_data(key).as_deref() != Some(v) {
        m.set(key, v)?;
    }
    Ok(())
}
fn scales(z: f64, g: Geometry) -> [f64; 2] {
    [z / (1. / g.ratio).max(1.), z / g.ratio.max(1.)]
}
fn bounded(pan: [f64; 2], sc: [f64; 2]) -> [f64; 2] {
    std::array::from_fn(|i| {
        let limit = 0.5 * (1. - 1. / sc[i].max(1.));
        pan[i].clamp(-limit, limit)
    })
}
pub fn refresh(m: &Mpv, s: &State) -> Result<(), String> {
    if !s.zoom.active() {
        return Ok(());
    }
    let Some(g) = geometry(m, s) else {
        return Ok(());
    };
    let z = factor(s.zoom, g);
    let sc = scales(z, g);
    let [px, py] = bounded(s.zoom_pan, sc);
    drag_enabled(m, sc[0] > 1.00001 || sc[1] > 1.00001)?;
    let flat = !g.packed && m.get("blend-subtitles").as_deref() != Some("video");
    let fill = matches!(s.zoom, Zoom::Fill(_)) && !g.frame;
    let keep = if fill && !flat { "no" } else { "yes" };
    if m.get("keepaspect").as_deref() != Some(keep) {
        m.set("keepaspect", keep)?;
    }
    set_number(m, "panscan", if fill && flat { 1. } else { 0. })?;
    set_number(m, "video-pan-x", if flat { px } else { 0. })?;
    set_number(m, "video-pan-y", if flat { py } else { 0. })?;
    let margins = if flat { "yes" } else { "no" };
    for key in ["stretch-image-subs-to-screen", "sub-ass-force-margins"] {
        if m.get(key).as_deref() != Some(margins) {
            m.set(key, margins)?;
        }
    }
    if flat {
        set_number(m, "video-scale-x", 1.)?;
        set_number(m, "video-scale-y", 1.)?;
        let extra = if fill {
            (z / g.ratio.max(1. / g.ratio)).max(1.)
        } else {
            z
        };
        return set_number(m, "video-zoom", extra.log2());
    }
    // Only expand the outer viewport into unused margins. All remaining
    // magnification happens inside each eye, leaving the central seam fixed.
    let x = z.min((1. / g.ratio).max(1.));
    let y = z.min(g.ratio.max(1.));
    set_number(m, "video-zoom", 0.)?;
    set_number(m, "video-scale-x", if fill { 1. } else { x })?;
    set_number(m, "video-scale-y", if fill { 1. } else { y })?;
    shader_view(m, sc, [px, py])
}
fn shader_view(m: &Mpv, sc: [f64; 2], [px, py]: [f64; 2]) -> Result<(), String> {
    let opts = format!(
        "cine_zoom_x={:.9},cine_zoom_y={:.9},cine_pan_x={px:.9},cine_pan_y={py:.9}",
        sc[0].max(1.),
        sc[1].max(1.)
    );
    if m.get("glsl-shader-opts").as_deref() != Some(&opts) {
        m.set("glsl-shader-opts", &opts)?;
    }
    Ok(())
}
pub(crate) fn set(m: &Mpv, s: &mut State, next: Zoom) -> Result<(), String> {
    let old = s.zoom;
    let old_pan = s.zoom_pan;
    if matches!(next, Zoom::Manual(_)) {
        if let Some(g) = geometry(m, s) {
            s.zoom_pan = bounded(s.zoom_pan, scales(factor(next, g), g));
        }
    } else {
        s.zoom_pan = [0.; 2];
    }
    s.zoom = next;
    let result = (|| {
        if next == old && matches!(next, Zoom::Manual(_)) {
            return Ok(());
        }
        if next.active() != old.active() && s.effective(m).packed() {
            s.applied = None;
            player::apply(m, s)?;
        }
        if next.active() {
            refresh(m, s)
        } else {
            reset_output(m)
        }
    })();
    if result.is_err() {
        s.zoom = old;
        s.zoom_pan = old_pan;
        s.applied = None;
        let _ = reset_output(m);
        let _ = player::apply(m, s);
    }
    result
}
// mpv blends subtitles between MAINPRESUB and MAIN on the legacy GPU path.
pub fn before_subtitles(source: String, layout: Layout) -> String {
    let cells = if layout.horizontal() {
        "2.0,1.0"
    } else {
        "1.0,2.0"
    };
    format!(
        "//!DESC Enigmax zoom before subtitles\n//!HOOK MAINPRESUB\n//!BIND HOOKED\nvec4 hook(){{vec2 cells=vec2({cells});vec2 p=HOOKED_pos*cells;vec2 uv=(fract(p)-0.5)/vec2(cine_zoom_x,cine_zoom_y)+0.5-vec2(cine_pan_x,cine_pan_y);return HOOKED_tex((floor(p)+uv)/cells);}}\n{source}"
    )
}
pub fn bind(m: &Mpv) -> Result<(), String> {
    for (action, keys) in [
        ("in", "Alt++ Alt+KP_ADD ZOOMIN KP9 Ctrl+WHEEL_UP W e"),
        ("out", "Alt+- Alt+KP_SUBTRACT ZOOMOUT KP1 Ctrl+WHEEL_DOWN w"),
        ("reset", "Alt+BS KP5"),
        ("center", "Ctrl+KP5 Ctrl+KP_BEGIN"),
        ("drag -0.025 0", "Alt+LEFT Ctrl+KP4 Ctrl+KP_LEFT"),
        ("drag 0.025 0", "Alt+RIGHT Ctrl+KP6 Ctrl+KP_RIGHT"),
        ("drag 0 -0.025", "Alt+UP Ctrl+KP8 Ctrl+KP_UP"),
        ("drag 0 0.025", "Alt+DOWN Ctrl+KP2 Ctrl+KP_DOWN"),
        ("drag -0.025 0.025", "Ctrl+KP1 Ctrl+KP_END"),
        ("drag 0.025 0.025", "Ctrl+KP3 Ctrl+KP_PGDWN"),
        ("drag -0.025 -0.025", "Ctrl+KP7 Ctrl+KP_HOME"),
        ("drag 0.025 -0.025", "Ctrl+KP9 Ctrl+KP_PGUP"),
    ] {
        let command = format!("script-message-to {} zoom {action}", m.name());
        for key in keys.split_whitespace() {
            m.command(&["keybind", key, &command])?;
        }
    }
    for key in ["KP2", "KP4", "KP6", "KP8", "Ctrl+MBTN_LEFT"] {
        m.command(&["keybind", key, "ignore"])?;
    }
    Ok(())
}
pub fn input(m: &Mpv, s: &mut State, args: &[String]) -> Result<(), String> {
    if s.pending_load || s.disc.native || m.get("video-params/w").is_none() {
        return Ok(());
    }
    match args.get(1).map(String::as_str) {
        Some("reset") => set(m, s, Zoom::Original),
        Some(action @ ("in" | "out")) => {
            let p = percent(m, s);
            if action == "in" && p >= 200 {
                return Ok(());
            }
            let v = if action == "in" {
                (p + 5).min(200)
            } else {
                p.saturating_sub(5)
            };
            set(
                m,
                s,
                if v <= 100 {
                    Zoom::Original
                } else {
                    Zoom::Manual(v)
                },
            )?;
            m.command(&["show-text", &format!("Zoom {} %", v.max(100)), "800"])
        }
        Some(op @ ("center" | "drag")) if s.zoom.active() => {
            let Some(g) = geometry(m, s) else {
                return Ok(());
            };
            let sc = scales(factor(s.zoom, g), g);
            let old = s.zoom_pan;
            let mut next = [0.; 2];
            if op == "drag" {
                let base = bounded(old, sc);
                for i in 0..2 {
                    let Some(delta) = args
                        .get(i + 2)
                        .and_then(|v| v.parse::<f64>().ok())
                        .filter(|v| v.abs() <= 2.)
                    else {
                        return Ok(());
                    };
                    next[i] = base[i] + delta / sc[i];
                }
            }
            s.zoom_pan = bounded(next, sc);
            if s.zoom_pan == old {
                return Ok(());
            }
            let result = if g.packed || m.get("blend-subtitles").as_deref() == Some("video") {
                shader_view(m, sc, s.zoom_pan)
            } else {
                set_number(m, "video-pan-x", s.zoom_pan[0])
                    .and_then(|_| set_number(m, "video-pan-y", s.zoom_pan[1]))
            };
            if let Err(e) = result {
                s.zoom_pan = old;
                let _ = refresh(m, s);
                return Err(e);
            }
            Ok(())
        }
        _ => Ok(()),
    }
}
pub fn action(m: &Mpv, s: &mut State, mut id: u32) -> Result<(), String> {
    if s.pending_load || s.disc.native || m.get("video-params/w").is_none() {
        return Ok(());
    }
    loop {
        match id {
            27 => {
                let b = detect(m, s)?;
                return set(m, s, Zoom::Fill(b));
            }
            28 => {
                let p = percent(m, s);
                let max = p.max(200);
                let source = m.get("path");
                let result =
                    popup::show_live_panel(m, "Zoom manual", entries(p, max), &mut |id| {
                        if m.get("path") != source {
                            return Ok(vec![]);
                        }
                        if !(18100..=18000 + max).contains(&id) {
                            return Ok(vec![]);
                        }
                        let p = id - 18000;
                        set(
                            m,
                            s,
                            if p == 100 {
                                Zoom::Original
                            } else {
                                Zoom::Manual(p)
                            },
                        )?;
                        Ok(entries(p, max))
                    })?;
                if result != popup::BACK || m.get("path") != source {
                    return Ok(());
                }
                id = options(m, s)?.show_titled(m, "Zoom")?;
            }
            26 | 29 => return set(m, s, Zoom::Original),
            _ => return Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detect_bars_conservatively_per_eye() {
        for layout in [Layout::Mono, Layout::FullSbs, Layout::HalfOu] {
            let w = 384;
            let h = 216;
            let mut data = vec![0; w * h * 4];
            assert_eq!(bars(w, h, w * 4, &data, layout), [1., 1.]);
            let eh = if layout == Layout::HalfOu { 108 } else { 216 };
            for y in 0..h {
                if (eh / 6..eh * 5 / 6).contains(&(y % eh)) {
                    data[y * w * 4..(y + 1) * w * 4].fill(165);
                }
            }
            assert_eq!(bars(w, h, w * 4, &data, layout), [1., 1.5]);
            data[..w * 4].fill(165);
            assert_eq!(bars(w, h, w * 4, &data, layout), [1., 1.]);
        }
    }
    #[test]
    fn pan_limits_and_wide_fill() {
        for n in 1..=160 {
            let z = f64::from(n) / 10.;
            let [x, y] = bounded([2., -2.], [z, 1.]);
            assert_eq!(y, 0.);
            assert!(x >= 0. && x + 0.5 / z.max(1.) <= 0.50000001);
        }
        let g = Geometry {
            ratio: 2.,
            packed: true,
            frame: false,
            eye_fit: 1.,
        };
        let z = factor(Zoom::Fill([1., 4. / 3.]), g);
        assert!((z - 8. / 3.).abs() < 1e-6);
        assert_eq!(factor(Zoom::Manual(266), g), 2.66);
    }
    #[test]
    fn fill_covers_window_and_manual_never_compounds() {
        for (r, b, z) in [
            (2.39 * 9. / 16., 1., 2.39 * 9. / 16.),
            (1., 1.35, 1.35),
            (0.75, 1., 4. / 3.),
            (2., 1.25, 2.5),
        ] {
            let g = Geometry {
                ratio: r,
                frame: false,
                packed: false,
                eye_fit: 1.,
            };
            assert!((factor(Zoom::Fill([1., b]), g) - z).abs() < 0.0001);
            assert_eq!(factor(Zoom::Manual(200), g), 2.);
            assert_eq!(factor(Zoom::Original, g), 1.);
        }
    }
}
