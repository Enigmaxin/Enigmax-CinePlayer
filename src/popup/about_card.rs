use super::{Canvas, Entry, Rect};
use crate::controls::ICE;

pub(super) fn rows(text: &str, width: i32, font: i32) -> Result<Vec<Entry>, String> {
    let ruler = Canvas::with_font(1, 1, font)?;
    let mut rows = Vec::new();
    for (field, line) in text.lines().filter(|l| !l.is_empty()).enumerate() {
        let mut rest = line;
        let space = width - 56;
        while !rest.is_empty() {
            let mut end = rest.len();
            if ruler.text_width(rest) > space {
                let mut word = 0;
                for (i, ch) in rest.char_indices() {
                    if ch.is_whitespace() {
                        word = i;
                    }
                    if i > 0 && ruler.text_width(&rest[..i + ch.len_utf8()]) > space {
                        end = if word > i / 2 { word } else { i };
                        break;
                    }
                }
            }
            let mut row = Entry::action(field as u32, rest[..end].to_owned());
            row.enabled = false;
            row.emphasized = rest.len() == line.len();
            rows.push(row);
            rest = &rest[end..];
        }
    }
    if rows.is_empty() {
        return Err("Acerca de".into());
    }
    Ok(rows)
}

pub(super) fn paint(c: &mut Canvas, item: &Entry, width: i32, y: i32, h: i32) {
    let field = item.id;
    let r = Rect {
        x: 12,
        y,
        w: width - 24,
        h,
    };
    let label = Rect {
        x: 30,
        y,
        w: width - 56,
        h,
    };
    match field {
        0 => {
            c.rounded(r, 7, [89, 55, 26, 255]);
            if item.emphasized {
                for i in 0..6 {
                    c.color_rect(
                        Rect {
                            x: 18 + i,
                            y: y + h / 2 - 6 + i,
                            w: 1,
                            h: 12 - i * 2,
                        },
                        ICE,
                    );
                }
            }
            let v = cineplayer_core::APP_VERSION;
            let chip = c.text_width(v) + 24;
            if let Some(name) = item.label.strip_suffix(v)
                && width > c.text_width(name) + chip + 68
            {
                c.ice_text(label, name);
                let pill = Rect {
                    x: width - 20 - chip,
                    y: y + 2,
                    w: chip,
                    h: h - 4,
                };
                c.rounded(pill, h / 3, [132, 84, 38, 255]);
                c.centered(pill, v);
            } else {
                c.ice_text(label, &item.label);
            }
        }
        3 | 7 => {
            c.rounded(r, 5, [56, 35, 19, 255]);
            c.ice_text(label, &item.label);
        }
        4 | 5 => {
            c.color_rect(
                Rect {
                    x: 18,
                    y: y + 2,
                    w: 2,
                    h: h - 4,
                },
                ICE,
            );
            c.secondary_text(label.x, y, label.w, h, &item.label);
        }
        2 => c.secondary_text(label.x, y, label.w, h, &item.label),
        _ => c.text_clipped(label.x, y, label.w, h, &item.label),
    }
}

#[test]
fn every_translation_survives_reflow_and_gdi_rasterization() {
    for lang in 0..crate::i18n::LANGUAGES.len() {
        let dir = tempfile::tempdir().unwrap();
        crate::i18n::save(dir.path(), lang).unwrap();
        let text = crate::about_text("mpv v0.41.0", "ffmpeg 8.1");
        for (width, font) in [(144, 15), (319, 22), (400, 15), (641, 18), (1000, 40)] {
            let rows = rows(&text, width, font).unwrap();
            let mut c = Canvas::with_font(width, 60, font).unwrap();
            for (id, line) in text.lines().filter(|l| !l.is_empty()).enumerate() {
                let mut actual = String::new();
                for row in rows.iter().filter(|e| e.id == id as u32) {
                    assert!(c.text_width(&row.label) <= width - 56, "{}", row.label);
                    actual.push_str(&row.label);
                    paint(&mut c, row, width, 0, 60);
                    assert!(c.pixels().iter().any(|b| *b != 0));
                }
                assert_eq!(actual, line);
            }
            assert_eq!(rows.last().unwrap().id, 7);
        }
    }
}
