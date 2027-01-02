//! Human-readable track metadata; missing information stays explicitly unknown.
use serde_json::Value;
fn clean(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .take(160)
        .collect::<String>()
        .trim()
        .to_owned()
}
fn field(row: &Value, key: &str) -> String {
    row[key].as_str().map(clean).unwrap_or_default()
}
pub fn language(code: &str) -> String {
    let lower = code.trim().to_lowercase().replace('_', "-");
    let name = match lower.as_str() {
        "es-es" => "Español (España)",
        "es-mx" => "Español (México)",
        "es-419" => "Español (Latinoamérica)",
        "spa" | "esp" | "es" => "Español",
        "eng" | "en" => "Inglés",
        "fra" | "fre" | "fr" => "Francés",
        "deu" | "ger" | "de" => "Alemán",
        "ita" | "it" => "Italiano",
        "por" | "pt" => "Portugués",
        "jpn" | "ja" => "Japonés",
        "zho" | "chi" | "zh" => "Chino",
        "kor" | "ko" => "Coreano",
        "rus" | "ru" => "Ruso",
        "ara" | "ar" => "Árabe",
        "cat" | "ca" => "Catalán",
        "eus" | "baq" | "eu" => "Euskera",
        "glg" | "gl" => "Gallego",
        "nld" | "dut" | "nl" => "Neerlandés",
        "pol" | "pl" => "Polaco",
        "swe" | "sv" => "Sueco",
        "dan" | "da" => "Danés",
        "fin" | "fi" => "Finés",
        "nor" | "no" => "Noruego",
        "ces" | "cze" | "cs" => "Checo",
        "hun" | "hu" => "Húngaro",
        "tur" | "tr" => "Turco",
        "und" | "" => "Idioma sin especificar",
        _ => return clean(code),
    };
    name.into()
}
pub fn short_language(row: &Value) -> String {
    let raw = [
        &row["lang"],
        &row["language"],
        &row["metadata"]["language"],
        &row["tags"]["language"],
    ]
    .into_iter()
    .filter_map(Value::as_str)
    .find(|s| !s.trim().is_empty())
    .unwrap_or("");
    let code = raw
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    match code.as_str() {
        "spa" | "esp" => "ES",
        "eng" => "EN",
        "fre" | "fra" => "FR",
        "ger" | "deu" => "DE",
        "por" => "PT",
        "ita" => "IT",
        "jpn" => "JA",
        "eus" | "baq" => "EU",
        "cat" => "CA",
        "glg" => "GL",
        "chi" | "zho" => "ZH",
        "kor" => "KO",
        "rus" => "RU",
        "und" => "",
        x if (2..=3).contains(&x.len()) && x.bytes().all(|b| b.is_ascii_alphabetic()) => {
            return x.to_ascii_uppercase();
        }
        _ => "",
    }
    .to_string()
}
pub fn label(row: &Value, track: &str) -> String {
    label_with(row, track, str::to_owned)
}
pub fn label_with(row: &Value, track: &str, translate: impl Fn(&str) -> String) -> String {
    let mut lang = field(row, "lang");
    if lang.is_empty() {
        lang = field(row, "language");
    }
    for parent in ["metadata", "tags"] {
        if lang.is_empty() {
            lang = field(&row[parent], "language");
        }
    }
    let title = field(row, "title");
    let language = translate(&language(&lang));
    let heading = if title.is_empty()
        || title.eq_ignore_ascii_case(&language)
        || title.eq_ignore_ascii_case(&lang)
    {
        format!("{language} · {} {track}", translate("Pista"))
    } else {
        let compact = if title.chars().count() > 32 {
            let tail: Vec<_> = title.chars().rev().take(14).collect();
            format!(
                "{}…{}",
                title.chars().take(15).collect::<String>(),
                tail.iter().rev().collect::<String>()
            )
        } else {
            title.clone()
        };
        if lang.is_empty() || lang == "und" {
            format!("{track} · {compact}")
        } else {
            format!("{language} · {track} · {compact}")
        }
    };
    let raw = field(row, "codec");
    let profile = field(row, "codec-profile");
    let codec = match raw.to_lowercase().as_str() {
        "subrip" | "srt" => "SRT".into(),
        "ass" => "ASS".into(),
        "ssa" => "SSA".into(),
        "hdmv_pgs_subtitle" | "pgs" => "PGS".into(),
        "dvd_subtitle" | "dvdsub" => "VobSub".into(),
        "webvtt" => "WebVTT".into(),
        "mov_text" => "TX3G".into(),
        "text" => translate("Texto"),
        "ac3" => "Dolby Digital (AC-3)".into(),
        "eac3" => "Dolby Digital Plus (E-AC-3)".into(),
        "truehd" => "Dolby TrueHD".into(),
        "dts" if profile.to_ascii_uppercase().starts_with("DTS") => profile,
        "dts" if !profile.is_empty() => format!("DTS · {profile}"),
        "" => {
            let description = field(row, "codec-desc");
            if description.is_empty() {
                translate("Códec sin especificar")
            } else {
                description
            }
        }
        _ => raw.to_uppercase(),
    };
    let channels = if row["type"] == "audio" {
        row["demux-channel-count"]
            .as_u64()
            .or_else(|| row["audio-channels"].as_u64())
            .filter(|n| *n > 0 && *n <= 64)
            .map(|n| {
                if n == 1 {
                    " · Mono".to_string()
                } else {
                    format!(" · {n} {}", translate("canales"))
                }
            })
            .or_else(|| {
                row["audio-channels"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(|s| format!(" · {}", clean(s)))
            })
            .unwrap_or_default()
    } else {
        String::new()
    };
    let flags = [
        ("forced", "Forzados"),
        ("commentary", "Comentarios"),
        (
            "hearing-impaired",
            "Para personas con discapacidad auditiva",
        ),
        ("visual-impaired", "Audiodescripción"),
    ]
    .into_iter()
    .filter(|(k, _)| row[*k] == true)
    .map(|(_, label)| translate(label))
    .filter(|flag| !title.to_lowercase().contains(&flag.to_lowercase()))
    .collect::<Vec<_>>();
    format!(
        "{heading}\n{codec}{channels}{}",
        if flags.is_empty() {
            String::new()
        } else {
            format!(" · {}", flags.join(" · "))
        }
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn long_titles_remain_distinct_and_mono_is_not_plural() {
        let row = serde_json::json!({"type":"audio","codec":"aac","demux-channel-count":1,"title":format!("{} Versión final","冒険".repeat(45))});
        let first = label(&row, "257");
        assert!(
            first.starts_with("257 · ")
                && first.contains("Versión final")
                && first.ends_with("AAC · Mono")
        );
        assert_ne!(first, label(&row, "258"));
    }
    #[test]
    fn short_codes_and_duplicate_metadata() {
        let v = serde_json::json!({"lang":"spa","title":"Español","codec":"ass","forced":true});
        assert_eq!(short_language(&v), "ES");
        assert_eq!(label(&v, "2"), "Español · Pista 2\nASS · Forzados");
        assert_eq!(
            short_language(&serde_json::json!({"tags":{"language":"en-US"}})),
            "EN"
        );
        assert_eq!(short_language(&serde_json::json!({"lang":"und"})), "");
    }
    #[test]
    fn language_codec_and_channels_come_from_each_track() {
        let a = serde_json::json!({"type":"audio","lang":"spa","title":"Doblaje","codec":"dts","codec-profile":"DTS-HD MA","demux-channel-count":6});
        assert_eq!(
            label(&a, "2"),
            "Español · 2 · Doblaje\nDTS-HD MA · 6 canales"
        );
        let sub = serde_json::json!({"type":"sub","lang":"eng","codec":"hdmv_pgs_subtitle"});
        assert_eq!(label(&sub, "1"), "Inglés · Pista 1\nPGS");
    }
    #[test]
    fn missing_metadata_is_not_guessed_from_the_title() {
        let a = serde_json::json!({"type":"audio","title":"Atmos Spanish","codec":"truehd"});
        assert_eq!(label(&a, "1"), "1 · Atmos Spanish\nDolby TrueHD");
        assert_eq!(
            label(&serde_json::json!({}), "1"),
            "Idioma sin especificar · Pista 1\nCódec sin especificar"
        );
        assert_eq!(language("es_ES"), "Español (España)");
        assert_eq!(language("custom"), "custom");
    }
}
