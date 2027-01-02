//! Container-specific routing. Probes run in the existing validation worker.
use crate::mvc::MvcLibrary;
use std::{
    ffi::{CString, c_char, c_int, c_void},
    path::Path,
};
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Media {
    #[default]
    Ordinary,
    Dvd,
    AudioDvd,
    Sacd,
    Avs3,
    Cd(u8, u8),
    Ssif(i32),
    Spatial(u8, u8),
    Mjpeg,
}
impl Media {
    pub fn dvd(self) -> bool {
        matches!(self, Self::Dvd | Self::AudioDvd)
    }
    pub fn options(self) -> String {
        match self {
            Self::Spatial(l, r) => {
                let graph = format!(
                    "[vid1]split[l][r];[l]select='eq(view,{l})'[a];[r]select='eq(view,{r})'[b];[a][b]hstack=shortest=1[vo]"
                );
                format!(
                    "hwdec=no,vd-lavc-o=view_ids=-1,lavfi-complex=%{}%{graph}",
                    graph.len()
                )
            }
            Self::Ssif(v) => format!("vid={v}"),
            Self::Avs3 => "demuxer=lavf,demuxer-lavf-format=avs3".into(),
            Self::Sacd => "demuxer=lavf,demuxer-lavf-format=sacd,gapless-audio=no".into(),
            Self::Cd(_, track) => {
                format!("cdda-span-a={track},cdda-span-b={track},gapless-audio=no")
            }
            Self::Mjpeg => "demuxer=lavf,demuxer-lavf-format=mjpeg".into(),
            _ => String::new(),
        }
    }
}
fn named(path: &Path, name: &str) -> bool {
    path.file_name()
        .is_some_and(|x| x.eq_ignore_ascii_case(name))
}
pub fn playlist(path: &Path) -> Result<Option<(&Path, i32)>, String> {
    if !path
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("mpls"))
    {
        return Ok(None);
    }
    let list = path.parent().filter(|p| named(p, "PLAYLIST"));
    let bdmv = list.and_then(Path::parent).filter(|p| named(p, "BDMV"));
    if let Some(root) = bdmv.and_then(Path::parent)
        && let Some(n) = path.file_stem().and_then(|n| n.to_str())
        && n.len() == 5
        && n.bytes().all(|v| v.is_ascii_digit())
        && let Ok(id) = n.parse()
    {
        return Ok(Some((root, id)));
    }
    Err("MPLS · BDMV/PLAYLIST/00000.mpls".into())
}
fn cd_track(path: &Path) -> Option<Media> {
    let std::path::Component::Prefix(prefix) = path.components().next()? else {
        return None;
    };
    let std::path::Prefix::Disk(drive) = prefix.kind() else {
        return None;
    };
    if path.parent()?.parent().is_some() || !path.has_root() {
        return None;
    }
    let stem = path.file_stem()?.to_str()?.to_ascii_lowercase();
    let digits = stem.strip_prefix("track")?;
    if digits.len() != 2 || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let track = digits.parse::<u8>().ok()?;
    (track > 0).then_some(Media::Cd(drive, track))
}
fn sacd_image(path: &Path) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    [510 * 2048, 510 * 2064 + 12].iter().any(|offset| {
        let mut b = [0; 8];
        f.seek(SeekFrom::Start(*offset)).is_ok()
            && f.read_exact(&mut b).is_ok()
            && &b == b"SACDMTOC"
    })
}

pub fn inspect(path: &Path, library: &MvcLibrary) -> Result<Media, String> {
    let ext = path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or_default();
    let probe = |symbol: &std::ffi::CStr| -> Result<i32, String> {
        let name = CString::new(path.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
        type Probe = unsafe extern "C" fn(*const c_char) -> c_int;
        // The bridge is pinned by the registry throughout this synchronous call.
        let f = unsafe { std::mem::transmute::<*mut c_void, Probe>(library.symbol(symbol)?) };
        Ok(unsafe { f(name.as_ptr()) })
    };
    if ext.eq_ignore_ascii_case("cda") {
        return cd_track(path).ok_or_else(|| "CD-DA · Track01.cda".into());
    }
    if ext.eq_ignore_ascii_case("avs3") {
        // AVS2 and AVS3 overlap in start codes and profile bytes. mpv feeds
        // libavformat an anonymous stream, losing the extension tie-breaker.
        use std::io::Read;
        let mut header = [0; 5];
        if std::fs::File::open(path)
            .and_then(|mut f| f.read_exact(&mut header))
            .is_ok()
            && matches!(header, [0, 0, 1, 0xb0, 0x20 | 0x22])
        {
            return Ok(Media::Avs3);
        }
    }
    if ext.eq_ignore_ascii_case("ssif") {
        let vid = probe(c"ec_ssif_base")?;
        if vid > 0 {
            return Ok(Media::Ssif(vid));
        }
    } else if ext.eq_ignore_ascii_case("mov") || ext.eq_ignore_ascii_case("mp4") {
        let pair = probe(c"ec_spatial_views")?;
        if pair & 0x10000 != 0 {
            return Ok(Media::Spatial((pair >> 8) as u8, pair as u8));
        }
    } else if ext.eq_ignore_ascii_case("mjpeg") || ext.eq_ignore_ascii_case("mjpg") {
        use std::io::Read;
        if let Ok(file) = std::fs::File::open(path) {
            let mut buffer = Vec::new();
            if file.take(2 * 1024 * 1024).read_to_end(&mut buffer).is_ok()
                && buffer.starts_with(&[255, 216, 255])
                && buffer.windows(5).any(|s| s == [255, 217, 255, 216, 255])
            {
                return Ok(Media::Mjpeg);
            }
        }
    } else if ext.eq_ignore_ascii_case("iso") {
        return Ok(match probe(c"ec_dvd_zone")? {
            1 => Media::Dvd,
            2 => Media::AudioDvd,
            _ if sacd_image(path) => Media::Sacd,
            _ => Media::Ordinary,
        });
    } else if path.is_dir() {
        if path.join("VIDEO_TS.IFO").is_file() || path.join("VIDEO_TS/VIDEO_TS.IFO").is_file() {
            return Ok(Media::Dvd);
        }
        if path.join("AUDIO_TS.IFO").is_file() || path.join("AUDIO_TS/AUDIO_TS.IFO").is_file() {
            return Ok(Media::AudioDvd);
        }
    }
    Ok(Media::Ordinary)
}
use cineplayer_core::stereo::Layout;
pub const INPUTS: [&str; 9] = [
    "Frame Sequential · L/R",
    "Interlaced · L/R",
    "Interleaved · L/R",
    "3D · Video 1 + Video 2",
    "3D · L + R…",
    "VR180 · SBS",
    "360° · 2D",
    "360° · OU",
    "Checkerboard · L/R",
];
pub struct Conversion {
    pub id: u32,
    pub layout: Layout,
    pub graph: String,
    pub external: Option<String>,
}
pub fn conversion(
    m: &crate::mpv::Mpv,
    id: u32,
    external: Option<String>,
) -> Result<Conversion, String> {
    let tracks = m
        .get("track-list")
        .and_then(|v| serde_json::from_str::<Vec<serde_json::Value>>(&v).ok())
        .unwrap_or_default();
    let mut videos = tracks
        .iter()
        .filter(|v| v["type"] == "video" && v["albumart"] != true && v["external"] != true);
    let first = videos.next().ok_or("3D · Video 1")?;
    let left = first["id"].as_u64().ok_or("3D · Video 1")?;
    let w = first["demux-w"].as_u64().unwrap_or(0);
    let h = first["demux-h"].as_u64().unwrap_or(0);
    if !(2..=16384).contains(&w) || !(2..=16384).contains(&h) || w * h > 67108864 {
        return Err("3D · W × H".into());
    }
    let (layout, filter) = match id {
        1007 => (Layout::FullSbs, "stereo3d=al:sbsl".into()),
        1008 => (Layout::HalfOu, "stereo3d=irl:abl".into()),
        1009 => (Layout::HalfSbs, "stereo3d=icl:sbsl".into()),
        1010 | 1011 => {
            let right = if id == 1010 {
                let second = videos.next().ok_or("3D · Video 2")?;
                if first["demux-w"] != second["demux-w"] || first["demux-h"] != second["demux-h"] {
                    return Err("3D · W × H · L ≠ R".into());
                }
                second["id"].as_u64().ok_or("3D · Video 2")?
            } else {
                tracks
                    .iter()
                    .filter(|v| v["type"] == "video" && v["external"] != true)
                    .filter_map(|v| v["id"].as_u64())
                    .max()
                    .unwrap_or(1)
                    .saturating_add(1)
            };
            (
                Layout::FullSbs,
                format!(
                    "scale={w}:{h}[left];[vid{right}]scale={w}:{h}[right];[left][right]hstack=shortest=1"
                ),
            )
        }
        1012..=1014 => {
            // Front-facing rectilinear preview, never enable a projection for normal video.
            let (input, packing, layout) = match id {
                1012 => ("hequirect", "sbs", Layout::FullSbs),
                1013 => ("e", "2d", Layout::Mono),
                _ => ("e", "tb", Layout::FullOu),
            };
            let width = (w / 2).clamp(320, 1920) & !1;
            let height = (width * 9 / 16) & !1;
            (
                layout,
                format!(
                    "v360=input={input}:output=flat:in_stereo={packing}:out_stereo={packing}:w={width}:h={height}:h_fov=90:v_fov=58.72"
                ),
            )
        }
        1015 if w % 2 == 0 => {
            // Repack alternating pixels on odd rows. Use a full chroma grid
            // so that no eye is assigned the other eye's chroma column.
            let x = "2*mod(X,W/2)+mod(Y+floor(X/(W/2)),2)";
            (
                Layout::HalfSbs,
                format!(
                    "format=pix_fmts=yuv444p|yuv444p10le|yuv444p12le,geq=lum='lum({x},Y)':cb='cb({x},Y)':cr='cr({x},Y)':i=nearest"
                ),
            )
        }
        _ => return Err("3D".into()),
    };
    Ok(Conversion {
        id,
        layout,
        graph: format!("[vid{left}]{filter}[vo]"),
        external,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_playlist() {
        assert_eq!(
            playlist(Path::new("x/bdmv/Playlist/01060.MPLS")).unwrap(),
            Some((Path::new("x"), 1060))
        );
        for name in [
            "loose.mpls",
            "x/BDMV/PLAYLIST/+1234.mpls",
            "x/BDMV/PLAYLIST/100000.mpls",
        ] {
            assert!(playlist(Path::new(name)).is_err())
        }
    }
}

#[cfg(test)]
mod disc_audio_tests {
    use super::*;
    #[test]
    fn restrict_cd_to_tracks_in_drive_root() {
        assert_eq!(
            cd_track(Path::new(r"E:\TRACK09.cda")),
            Some(Media::Cd(b'E', 9))
        );
        for p in [
            r"D:\Track00.cda",
            r"D:\Track100.cda",
            r"D:\folder\Track01.cda",
            r"D:Track01.cda",
            r"\\server\share\Track02.cda",
        ] {
            assert_eq!(cd_track(Path::new(p)), None);
        }
    }
    #[test]
    fn identify_sector_layouts_and_reject_short_signatures() {
        use std::io::{Seek, SeekFrom, Write};
        for offset in [510 * 2048, 510 * 2064 + 12] {
            let mut f = tempfile::NamedTempFile::new().unwrap();
            f.seek(SeekFrom::Start(offset)).unwrap();
            f.write_all(b"SACDMTO").unwrap();
            assert!(!sacd_image(f.path()));
            f.write_all(b"C").unwrap();
            assert!(sacd_image(f.path()));
        }
    }
}
