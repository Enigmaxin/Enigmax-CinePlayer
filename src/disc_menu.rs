//! Optional 2D Blu-ray navigation. No Java VM is created by the metadata probe.
use crate::{mpv::Mpv, player::State, windows::Library};
use std::{
    ffi::{CString, c_char, c_int, c_void},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default)]
pub struct Info {
    pub menu: bool,
    pub java: bool,
    pub stereo: bool,
    pub java_ready: bool,
    pub count: u32,
}
#[derive(Default)]
pub struct Session {
    pub worker: bool,
    pub dvd_session: bool,
    pub media: crate::formats::Media,
    pub conversion: Option<crate::formats::Conversion>,
    pub native: bool,
    pub validated: bool,
    pub inspected: Option<(String, Info)>,
    pub decision: Option<String>,
    pub requested: Option<String>,
}

/// A folder, its BDMV subfolder and index.bdmv refer to the same disc root.
pub fn source(path: &Path) -> PathBuf {
    if path
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("ifo"))
        && let Some(parent) = path.parent()
        && parent.file_name().is_some_and(|x| {
            x.eq_ignore_ascii_case("VIDEO_TS") || x.eq_ignore_ascii_case("AUDIO_TS")
        })
    {
        return parent.into();
    }
    if path.is_dir() {
        for sub in ["PRIVATE/AVCHD", "AVCHD"] {
            let root = path.join(sub);
            if root.join("BDMV/index.bdmv").is_file() {
                return root;
            }
        }
    }
    let bdmv = if path
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("index.bdmv"))
    {
        path.parent()
    } else if path.is_dir() {
        Some(path)
    } else {
        None
    };
    if let Some(bdmv) = bdmv.filter(|p| {
        p.file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("BDMV"))
    }) && let Some(parent) = bdmv.parent()
    {
        return parent.into();
    }
    path.into()
}
#[repr(C)]
struct Title {
    name: *const c_char,
    interactive: u8,
    accessible: u8,
    hidden: u8,
    java: u8,
    id: u32,
}
// Prefix of BLURAY_DISC_INFO in the shipped libbluray ABI 4 (1.5.x).
#[repr(C)]
struct Disc {
    detected: u8,
    name: *const c_char,
    volume: *const c_char,
    id: [u8; 20],
    no_menu: u8,
    first_supported: u8,
    top_supported: u8,
    count: u32,
    titles: *const *const Title,
    first: *const Title,
    top: *const Title,
    hdmv: u32,
    java_titles: u32,
    unsupported: u32,
    java: u8,
    java_supported: u8,
    jvm: u8,
    java_handled: u8,
    organization: [u8; 9],
    disc: [u8; 33],
    format: u8,
    rate: u8,
    stereo: u8,
    preferred_stereo: u8,
}

/// Caller owns a live libbluray 1.5 handle; titles has num_titles+2 entries.
unsafe fn metadata(d: &Disc) -> Info {
    // libbluray hides first_play/top_menu when Java is not configured in the
    // probing process. Its authored title descriptors still exist in titles.
    // Detect that metadata without constructing a VM or changing process env.
    let authored_java = !d.titles.is_null()
        && d.count <= 65535
        && [0, d.count as usize + 1]
            .iter()
            .any(|i| unsafe { (*d.titles.add(*i)).as_ref().is_some_and(|t| t.java != 0) });
    Info {
        menu: d.no_menu == 0
            && (!d.top.is_null()
                || authored_java
                || unsafe {
                    d.first
                        .as_ref()
                        .is_some_and(|t| t.interactive != 0 || t.java != 0)
                }),
        count: d.count,
        java: d.java != 0,
        stereo: d.stereo != 0,
        java_ready: d.jvm != 0 && d.java_handled != 0,
    }
}

pub fn inspect(runtime: &Path, path: &str) -> Result<Info, String> {
    inspect_impl(runtime, path, false)
}
pub fn inspect_navigation(runtime: &Path, path: &str) -> Result<Info, String> {
    inspect_impl(runtime, path, true)
}
fn inspect_impl(runtime: &Path, path: &str, check_java: bool) -> Result<Info, String> {
    let path = CString::new(path).map_err(|_| "Ruta con NUL")?;
    let java = CString::new(
        (if check_java {
            runtime.join("java")
        } else {
            runtime.join("java/bin/java.exe")
        })
        .to_str()
        .ok_or("Ruta Unicode inválida")?,
    )
    .map_err(|_| "Ruta con NUL")?;
    let lib = Library::load(&runtime.join("libbluray-4.dll"))?;
    type Init = unsafe extern "C" fn() -> *mut c_void;
    type Open = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int;
    type Get = unsafe extern "C" fn(*mut c_void) -> *const Disc;
    type Close = unsafe extern "C" fn(*mut c_void);
    unsafe {
        let version: unsafe extern "C" fn(*mut c_int, *mut c_int, *mut c_int) =
            std::mem::transmute(lib.symbol(c"bd_get_version")?);
        let (mut major, mut minor, mut patch) = (0, 0, 0);
        version(&mut major, &mut minor, &mut patch);
        if (major, minor) != (1, 5) {
            return Err("Versión de libbluray incompatible con la inspección de menús".into());
        }
        let init: Init = std::mem::transmute(lib.symbol(c"bd_init")?);
        let open: Open = std::mem::transmute(lib.symbol(c"bd_open_disc")?);
        let get: Get = std::mem::transmute(lib.symbol(c"bd_get_disc_info")?);
        let close: Close = std::mem::transmute(lib.symbol(c"bd_close")?);
        let setting: unsafe extern "C" fn(*mut c_void, u32, *const c_char) -> c_int =
            std::mem::transmute(lib.symbol(c"bd_set_player_setting_str")?);
        let handle = init();
        if handle.is_null() {
            return Err("No se pudo inspeccionar el disco".into());
        }
        // Per-handle override, never a global environment change. For metadata
        // only, point at the JRE executable (a file, not a JRE directory):
        // libbluray must not load/unload a JVM just to identify the disc. Its
        // authored descriptors remain readable without Java. Navigation alone
        // verifies the private JRE, inside the process that owns the session.
        if setting(handle, 0x202, java.as_ptr()) == 0 {
            close(handle);
            return Err("No se pudo configurar la inspección de menús".into());
        }
        // All borrowed pointers below are read before bd_close; none escape.
        let result = if open(handle, path.as_ptr(), std::ptr::null()) != 0 {
            get(handle)
                .as_ref()
                .filter(|d| d.detected != 0)
                .map(|d| metadata(d))
                .unwrap_or_default()
        } else {
            Info::default()
        };
        close(handle);
        Ok(result)
    }
}

pub fn runtime_ready(dir: &Path) -> Result<(), String> {
    for file in [
        "runtime/java/bin/server/jvm.dll",
        "runtime/bdj/libbluray-j2se-1.5.0.jar",
        "runtime/bdj/libbluray-awt-j2se-1.5.0.jar",
    ] {
        if !dir.join(file).is_file() {
            return Err(
                "Falta el entorno privado de menús BD-J. Extrae el paquete completo.".into(),
            );
        }
    }
    Ok(())
}

/// libbluray's Windows loader searches the application/system directories.
/// Preload the redistributable DLLs from the vendor JRE by absolute path so
/// a clean Windows installation needs no global Visual C++ installation.
pub fn native_dependencies(dir: &Path) -> Result<Vec<Library>, String> {
    ["vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll"]
        .iter()
        .map(|name| Library::load(&dir.join("runtime/java/bin").join(name)))
        .collect()
}

/// A navigation session owns its VM. Opening another file starts a clean process,
/// so Java is not retained for subsequent MKV/3D playback.
pub enum Destination {
    Menu,
    DvdMenu,
    File,
    Movie,
}
pub fn launch(m: &Mpv, s: &mut State, path: &str, destination: Destination) -> Result<(), String> {
    use std::{
        os::windows::process::CommandExt,
        process::{Command, Stdio},
    };
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("Ruta de aplicación desconocida")?;
    let mut command = Command::new(&exe);
    if s.ux.private {
        command.env("ENIGMAX_PRIVATE", "1");
    } else {
        command.env_remove("ENIGMAX_PRIVATE");
    }
    let menu = matches!(destination, Destination::Menu);
    for key in [
        "TEMP",
        "TMP",
        "JAVA_HOME",
        "LIBBLURAY_CP",
        "LIBBLURAY_PERSISTENT_ROOT",
        "LIBBLURAY_CACHE_ROOT",
    ] {
        let saved = format!("ENIGMAX_BDJ_PARENT_{key}");
        if menu {
            command.env(&saved, std::env::var_os(key).unwrap_or_default());
        } else if let Some(value) = std::env::var_os(&saved) {
            if value.is_empty() {
                command.env_remove(key);
            } else {
                command.env(key, value);
            }
            command.env_remove(saved);
        }
    }
    if menu {
        runtime_ready(dir)?;
        // Keep BD-J temporary/persistent data private and off the media volume.
        let temporary = dir.join("config/bdj/tmp");
        std::fs::create_dir_all(&temporary).map_err(|e| e.to_string())?;
        command.arg("--disc-menu-session");
        command.env("TEMP", &temporary).env("TMP", &temporary);
        command
            .env("JAVA_HOME", dir.join("runtime/java"))
            .env(
                "LIBBLURAY_CP",
                dir.join("runtime/bdj/libbluray-j2se-1.5.0.jar"),
            )
            .env(
                "LIBBLURAY_PERSISTENT_ROOT",
                dir.join("config/bdj/persistent"),
            )
            .env("LIBBLURAY_CACHE_ROOT", dir.join("config/bdj/cache"));
    } else if matches!(destination, Destination::DvdMenu) {
        command.arg("--dvd-menu-session");
    } else if matches!(destination, Destination::Movie) {
        command.arg("--disc-direct-session");
    }
    // Arguments are passed directly, never through a shell.
    command
        .arg(path)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x08000000);
    command.env(
        "ENIGMAX_DISC_FULLSCREEN",
        if m.get("fullscreen").as_deref() == Some("yes") {
            "yes"
        } else {
            "no"
        },
    );
    s.capture_position(m);
    s.flush_history();
    command
        .spawn()
        .map_err(|e| format!("No se pudo abrir la sesión del disco: {e}"))?;
    s.closing = true;
    m.reset_seeks();
    m.command_async(&["quit"], 0)
}

pub fn choose(m: &Mpv, s: &mut State, path: &str, info: Info) -> Result<bool, String> {
    if !info.menu || info.stereo {
        s.disc.decision = Some(path.into());
        return Ok(false);
    }
    choose_menu(m, s, path, info, false)
}
pub fn choose_menu(
    m: &Mpv,
    s: &mut State,
    path: &str,
    info: Info,
    dvd: bool,
) -> Result<bool, String> {
    let detail = if dvd {
        "DVD-Video"
    } else if info.java {
        "Menú BD-J"
    } else {
        "Menú Blu-ray"
    };
    let choice = crate::windows::choose(
        m,
        "¿Cómo quieres abrir el disco?",
        &format!(
            "{} · {}{}",
            crate::i18n::tr(detail),
            Path::new(path)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy(),
            if info.count > 0 && info.count <= 65535 {
                format!(" · {} {}", info.count, crate::i18n::tr("Títulos"))
            } else {
                String::new()
            }
        ),
        &[
            (7401, "Abrir menú original"),
            (7402, "Reproducir película directamente"),
        ],
    )?;
    if choice == 7401 {
        launch(
            m,
            s,
            path,
            if dvd {
                Destination::DvdMenu
            } else {
                Destination::Menu
            },
        )?;
        return Ok(true);
    }
    if choice == 7402 {
        s.disc.decision = Some(path.into());
        return Ok(false);
    }
    Ok(true)
}

pub fn menu_active(m: &Mpv) -> bool {
    m.get("disc-menu-active").as_deref() == Some("yes")
}

pub fn add_menu(root: &crate::windows::Menu, s: &State) -> Result<(), String> {
    if s.disc.worker {
        root.item(7411, "Menú del disco", false)?;
    }
    Ok(())
}

pub fn navigate(m: &Mpv, s: &mut State, id: u32) -> Result<(), String> {
    if !s.disc.worker {
        return Ok(());
    }
    match id {
        7403 => m.command_async(&["discnav", "menu"], 0),
        7404 => m.command_async(
            &[
                "discnav",
                if s.disc.dvd_session {
                    "title-menu"
                } else {
                    "popup"
                },
            ],
            0,
        ),
        7412 if s.disc.native && menu_active(m) => m.command_async(&["discnav", "prev"], 0),
        7406..=7410 if s.disc.native && menu_active(m) => {
            let nav = ["up", "down", "left", "right", "select"][(id - 7406) as usize];
            m.command_async(&["discnav", nav], 0)
        }
        7405 => {
            let path = s.disc.requested.clone().unwrap_or_else(|| s.source.clone());
            launch(m, s, &path, Destination::Movie)
        }
        _ => Ok(()),
    }
}

fn quick_entries(m: &Mpv) -> Vec<crate::popup::Entry> {
    entries_for(m, menu_active(m))
}
pub(crate) fn entries_for(m: &Mpv, active: bool) -> Vec<crate::popup::Entry> {
    let mut rows = remote_entries(active);
    if m.get("path").as_deref() == Some("dvd://menu")
        && let Some(e) = rows.iter_mut().find(|e| e.id == 7404)
    {
        e.label = crate::i18n::tr("Títulos").into_owned();
    }
    rows
}

pub(crate) fn remote_entries(active: bool) -> Vec<crate::popup::Entry> {
    use crate::popup::Entry;
    let action = |id, label: &str| Entry::action(id, crate::i18n::tr(label).into_owned());
    let pad = |id, label: &str, buttons, symbols| {
        let mut row = action(id, label);
        row.enabled = active;
        row.controls = Some(if active { buttons } else { [None; 3] });
        row.control_labels = Some(symbols);
        row
    };
    vec![
        pad(7430, "Arriba", [None, Some(7406), None], ["", "↑", ""]),
        pad(
            7431,
            "Navegar",
            [Some(7408), Some(7410), Some(7409)],
            ["←", "OK", "→"],
        ),
        {
            // Top menu remains reachable while playing a title outside a menu.
            let mut bottom = pad(
                7432,
                "Abajo",
                [Some(7412), Some(7407), Some(7403)],
                ["Atrás", "↓", "Menú"],
            );
            if !active {
                bottom.enabled = true;
                bottom.controls = Some([None, None, Some(7403)]);
            }
            bottom
        },
        action(7404, "Menú emergente del disco"),
        action(7405, "Reproducir película directamente"),
    ]
}

pub fn quick_menu(m: &Mpv, s: &mut State) -> Result<(), String> {
    if !s.disc.worker || !s.disc.native || s.closing {
        return Ok(());
    }
    let id = crate::popup::show_live_anchored(
        m,
        &crate::i18n::tr("Menú del disco"),
        quick_entries(m),
        cineplayer_core::control_layout::Button::DiscMenu,
        &mut |id| {
            // Return to the disc before changing title/menu or launching a new
            // process. Arrow commands keep this bounded panel and decoder alive.
            if matches!(id, 7403..=7405) {
                return Ok(Vec::new());
            }
            navigate(m, s, id)?;
            Ok(quick_entries(m))
        },
    )?;
    if matches!(id, 7403..=7405) {
        navigate(m, s, id)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remote_has_one_target_per_action_and_keeps_top_menu_available() {
        for active in [true, false] {
            let entries = remote_entries(active);
            let mut ids = Vec::new();
            for entry in &entries {
                if let Some(keys) = entry.controls {
                    ids.extend(keys.into_iter().flatten())
                } else if entry.enabled {
                    ids.push(entry.id);
                }
            }
            ids.sort_unstable();
            assert_eq!(
                ids,
                if active {
                    vec![7403, 7404, 7405, 7406, 7407, 7408, 7409, 7410, 7412]
                } else {
                    vec![7403, 7404, 7405]
                }
            );
            assert_eq!(entries[2].control_labels, Some(["Atrás", "↓", "Menú"]));
        }
    }

    #[test]
    fn quick_access_is_absent_and_safe_outside_native_disc_navigation() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let temp = tempfile::tempdir().unwrap();
        let m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        for (k, v) in [("vo", "null"), ("ao", "null"), ("idle", "yes")] {
            m.option(k, v).unwrap();
        }
        m.init().unwrap();
        let mut s = State::new(temp.path(), true);
        let menu = crate::windows::Menu::new().unwrap();
        add_menu(&menu, &s).unwrap();
        assert!(menu.entries().unwrap().is_empty());
        quick_menu(&m, &mut s).unwrap();
        let entries = quick_entries(&m);
        // quick_menu gates the entire panel. During native title playback
        // only the top menu is accessible in the navigation grid.
        let grid: Vec<_> = entries
            .iter()
            .filter_map(|row| row.controls.map(|buttons| (row.enabled, buttons)))
            .collect();
        assert_eq!(
            grid,
            [
                (false, [None; 3]),
                (false, [None; 3]),
                (true, [None, None, Some(7403)])
            ]
        );
        s.disc.worker = true;
        let menu = crate::windows::Menu::new().unwrap();
        add_menu(&menu, &s).unwrap();
        assert_eq!(menu.entries().unwrap()[0].id, 7411);
        // A worker still validating/loading the disc cannot open a panel yet.
        quick_menu(&m, &mut s).unwrap();
    }

    #[test]
    #[ignore = "Read-only real-disc UI integration; requires ENIGMAX_TEST_MENU_DISC"]
    fn visual_disc_remote_switches_profiles_and_routes_buttons() {
        use std::time::{Duration, Instant};
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let temp = tempfile::tempdir().unwrap();
        let _java_dependencies = if std::env::var_os("ENIGMAX_TEST_MENU_JAVA").is_some() {
            native_dependencies(root).unwrap()
        } else {
            Vec::new()
        };
        let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        crate::configure(&m, true, root).unwrap();
        for (k, v) in [
            ("geometry", "960x540"),
            ("ao", "null"),
            ("disc-menu", "yes"),
            ("pause", "no"),
        ] {
            m.option(k, v).unwrap();
        }
        m.init().unwrap();
        m.register_mvc(Box::new(crate::mvc::Registry::new(
            &root.join("runtime/cine_mvc.dll"),
        )))
        .unwrap();
        let mut s = State::new(temp.path(), true);
        s.disc.worker = true;
        s.disc.validated = true;
        m.set("user-data/enigmax-disc-session", "yes").unwrap();
        crate::player::load(
            &m,
            &mut s,
            &std::env::var("ENIGMAX_TEST_MENU_DISC").unwrap(),
            None,
        )
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            if m.wait(0.02).id == 8 {
                s.pending_load = false;
            }
            if menu_active(&m) && m.get("video-params/w").is_some() {
                break;
            }
            assert!(Instant::now() < deadline, "No disc menu appeared");
        }
        assert!(s.disc.native);
        let mut controls = crate::controls::Controls::default();
        controls.ready();
        controls.sync(&m, &s).unwrap();
        m.command(&[
            "load-script",
            root.join("verificacion/tests/stereo_popup.lua")
                .to_str()
                .unwrap(),
        ])
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while m.user_data("user-data/enigmax-popup-qa-ready").as_deref() != Some("yes") {
            m.wait(0.02);
            assert!(Instant::now() < deadline);
        }
        let path = m.get("path");
        let vf = m.get("vf");
        let generation = s.generation;
        let dest = std::path::PathBuf::from(std::env::var_os("ENIGMAX_VISUAL_DIR").unwrap());
        for xr in [true, false] {
            // The top menu can replace the title asynchronously on the same disc.
            let deadline = Instant::now() + Duration::from_secs(30);
            while !menu_active(&m) {
                m.wait(0.05);
                assert!(
                    Instant::now() < deadline,
                    "Top menu did not become active again"
                );
            }
            s.ux.xr = xr;
            s.ux.configure(&m).unwrap();
            let cfg = serde_json::json!({"sequence":[7409,7408,7407,7406,7412,7403],"capture":dest.join(format!("remote-{xr}.png")),"capture_once":true,"delay":0.18});
            m.set("user-data/enigmax-popup-test", &cfg.to_string())
                .unwrap();
            let mut actions = vec![];
            let result = crate::popup::show_live_anchored(
                &m,
                "Blu-ray",
                quick_entries(&m),
                cineplayer_core::control_layout::Button::DiscMenu,
                &mut |id| {
                    actions.push(id);
                    if id == 7403 {
                        return Ok(Vec::new());
                    }
                    navigate(&m, &mut s, id)?;
                    Ok(quick_entries(&m))
                },
            )
            .unwrap();
            assert_eq!(
                result,
                7403,
                "xr={xr}, actions={actions:?}, active={}, error={:?}",
                menu_active(&m),
                m.user_data("user-data/enigmax-popup-test-error")
            );
            assert_eq!(actions, vec![7409, 7408, 7407, 7406, 7412, 7403]);
            navigate(&m, &mut s, result).unwrap();
            assert_eq!(path, m.get("path"));
            assert_eq!(vf, m.get("vf"));
            assert_eq!(generation, s.generation);
        }
    }
    #[test]
    #[ignore = "Requires ENIGMAX_TEST_MENU_DISC"]
    fn quick_access_navigates_closes_and_keeps_the_native_transport() {
        use cineplayer_core::control_layout::{Button, Layout};
        use std::time::{Duration, Instant};
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let temp = tempfile::tempdir().unwrap();
        let _java_dependencies = if std::env::var_os("ENIGMAX_TEST_MENU_JAVA").is_some() {
            native_dependencies(root).unwrap()
        } else {
            Vec::new()
        };
        let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        crate::configure(&m, true, root).unwrap();
        for (k, v) in [
            ("geometry", "960x540"),
            ("ao", "null"),
            ("disc-menu", "yes"),
            ("pause", "no"),
        ] {
            m.option(k, v).unwrap();
        }
        m.init().unwrap();
        m.register_mvc(Box::new(crate::mvc::Registry::new(
            &root.join("runtime/cine_mvc.dll"),
        )))
        .unwrap();
        let mut s = State::new(temp.path(), true);
        s.disc.worker = true;
        s.disc.validated = true;
        m.set("user-data/enigmax-disc-session", "yes").unwrap();
        crate::player::load(
            &m,
            &mut s,
            &std::env::var("ENIGMAX_TEST_MENU_DISC").unwrap(),
            None,
        )
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            if m.wait(0.02).id == 8 {
                s.pending_load = false;
            }
            if menu_active(&m) && m.get("video-params/w").is_some() {
                break;
            }
            assert!(Instant::now() < deadline, "No disc menu appeared");
        }
        assert!(s.disc.native);
        let mut controls = crate::controls::Controls::default();
        controls.ready();
        controls.sync(&m, &s).unwrap();
        m.command(&[
            "load-script",
            root.join("verificacion/tests/stereo_popup.lua")
                .to_str()
                .unwrap(),
        ])
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while m.user_data("user-data/enigmax-popup-qa-ready").as_deref() != Some("yes") {
            m.wait(0.02);
            assert!(Instant::now() < deadline);
        }
        let path = m.get("path");
        let vf = m.get("vf");
        let generation = s.generation;
        let before = (
            m.get("time-pos"),
            m.get("frame-drop-count"),
            m.get("decoder-frame-drop-count"),
        );
        let repeats = std::env::var("ENIGMAX_TEST_MENU_REPEAT")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(1)
            .clamp(1, 20);
        for _ in 0..repeats {
            for sequence in [
                serde_json::json!([7406, 7408, 7409, 7407, "@escape"]),
                serde_json::json!(["@outside"]),
            ] {
                let mut cfg = serde_json::json!({"sequence":sequence});
                if let Ok(path) = std::env::var("ENIGMAX_TEST_MENU_CAPTURE") {
                    cfg["capture"] = path.into();
                    cfg["capture_once"] = true.into();
                }
                m.set("user-data/enigmax-popup-test", &cfg.to_string())
                    .unwrap();
                quick_menu(&m, &mut s).unwrap();
                assert_eq!(m.get("path"), path);
                assert_eq!(m.get("vf"), vf);
                assert_eq!(s.generation, generation);
                assert_eq!(
                    m.user_data("user-data/enigmax-popup-state").as_deref(),
                    Some("")
                );
            }
        }
        let w = m.get("osd-width").unwrap().parse().unwrap();
        let h = m.get("osd-height").unwrap().parse().unwrap();
        let l = Layout::with_disc(w, h, true).unwrap();
        let r = l
            .regions
            .iter()
            .find(|(b, _)| *b == Button::DiscMenu)
            .unwrap()
            .1;
        let body = format!(
            "{w}|{h}|{}|{}|0|0|50|0|0",
            r.x + r.w / 2,
            h - l.panel + r.y + r.h / 2
        );
        m.set(
            "user-data/enigmax-popup-test",
            &serde_json::json!({"close_button":body}).to_string(),
        )
        .unwrap();
        quick_menu(&m, &mut s).unwrap();
        assert_eq!(m.get("path"), path);
        assert!(!s.closing);
        println!(
            "Panel cycles={repeats}; clock/drops/decoder before={before:?} after={:?}",
            (
                m.get("time-pos"),
                m.get("frame-drop-count"),
                m.get("decoder-frame-drop-count")
            )
        );
        println!(
            "Native disc: arrows, persistent panel, Escape, outside click, opener toggle and unchanged transport verified"
        );
        m.command(&["quit"]).unwrap();
    }

    #[test]
    fn ffi_prefix_matches_pinned_windows_x64_headers() {
        assert_eq!(std::mem::size_of::<Title>(), 16);
        assert_eq!(std::mem::offset_of!(Title, id), 12);
        assert_eq!(std::mem::offset_of!(Disc, no_menu), 44);
        assert_eq!(std::mem::offset_of!(Disc, first), 64);
        assert_eq!(std::mem::offset_of!(Disc, java), 92);
        assert_eq!(std::mem::offset_of!(Disc, stereo), 140);
    }

    #[test]
    fn authored_bdj_menu_is_detected_without_a_loaded_java_runtime() {
        let title = Title {
            name: std::ptr::null(),
            interactive: 1,
            accessible: 0,
            hidden: 0,
            java: 1,
            id: 0,
        };
        let titles = [&title as *const Title, std::ptr::null()];
        // Every field is an integer or raw pointer, for which zero is valid.
        let mut disc: Disc = unsafe { std::mem::zeroed() };
        disc.detected = 1;
        disc.java = 1;
        disc.titles = titles.as_ptr();
        let info = unsafe { metadata(&disc) };
        assert!(info.menu && info.java && !info.java_ready);
        disc.no_menu = 1;
        assert!(!unsafe { metadata(&disc) }.menu);
    }

    #[test]
    fn stereo_and_menu_less_discs_keep_the_direct_playback_route() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dir = tempfile::tempdir().unwrap();
        let m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        let mut s = State::new(dir.path(), true);
        for info in [
            Info {
                menu: true,
                java: true,
                stereo: true,
                java_ready: false,
                count: 0,
            },
            Info::default(),
        ] {
            assert!(!choose(&m, &mut s, "disc.iso", info).unwrap());
            assert_eq!(s.disc.decision.as_deref(), Some("disc.iso"));
        }
    }

    #[test]
    fn bdmv_folder_and_index_share_the_disc_identity() {
        let dir = tempfile::tempdir().unwrap();
        let bdmv = dir.path().join("BDMV");
        std::fs::create_dir(&bdmv).unwrap();
        let index = bdmv.join("index.bdmv");
        std::fs::write(&index, []).unwrap();
        assert_eq!(source(&index), dir.path());
        assert_eq!(source(&bdmv), dir.path());
        assert_eq!(source(dir.path()), dir.path());
        assert_eq!(
            source(&dir.path().join("movie.iso")),
            dir.path().join("movie.iso")
        );
    }

    #[test]
    fn native_navigation_never_saves_menu_time_or_reinterprets_stereo() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dir = tempfile::tempdir().unwrap();
        let mut s = State::new(dir.path(), false);
        s.disc.native = true;
        s.prefs.layout = cineplayer_core::stereo::Layout::FullSbs;
        s.checkpoint("30", "100");
        s.flush_history();
        assert!(!dir.path().join("config/resume.json").exists());
        let m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        assert_eq!(s.input_layout(&m), cineplayer_core::stereo::Layout::Mono);
        s.disc.decision = Some("test.iso".into());
        s.new_open();
        assert!(s.disc.decision.is_none());
    }

    #[test]
    #[ignore = "Reads ENIGMAX_TEST_MENU_DISC; private Java environment must be set by the test runner"]
    fn native_navigation_keeps_disc_vm_in_charge_of_tracks_and_resume() {
        use std::time::{Duration, Instant};
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dir = tempfile::tempdir().unwrap();
        let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        crate::configure(&m, true, root).unwrap();
        m.option("geometry", "640x360").unwrap();
        m.option("ao", "null").unwrap();
        m.option("disc-menu", "yes").unwrap();
        // configure(probe=true) otherwise starts paused for screenshot tests;
        // HDMV first-play clips must run before their menu can be reached.
        m.option("pause", "no").unwrap();
        m.init().unwrap();
        assert_eq!(m.get("pause").as_deref(), Some("no"));
        m.register_mvc(Box::new(crate::mvc::Registry::new(
            &root.join("runtime/cine_mvc.dll"),
        )))
        .unwrap();
        let mut s = State::new(dir.path(), false);
        s.disc.worker = true;
        let path = std::env::var("ENIGMAX_TEST_MENU_DISC").unwrap();
        crate::player::load(&m, &mut s, &path, None).unwrap();
        let start = Instant::now();
        let mut ready = false;
        while start.elapsed() < Duration::from_secs(45) {
            let id = m.wait(0.02).id;
            if id == 8 {
                s.pending_load = false;
            }
            crate::player::poll_loading(&m, &mut s).unwrap();
            if !s.pending_load {
                crate::playback_features::screen_and_tracks(&m, &mut s, id == 8).unwrap();
                crate::player::ask_resume(&m, &mut s).unwrap();
                crate::player::ask_view(&m, &mut s).unwrap();
                crate::player::subtitle_event(&m, &mut s).unwrap();
                crate::player::apply(&m, &mut s).unwrap();
            }
            if menu_active(&m) && m.get("video-params/w").is_some() {
                ready = true;
                break;
            }
        }
        assert!(ready, "No interactive disc menu within 45 seconds");
        assert_eq!(m.get("path").as_deref(), Some("bd://menu"));
        assert!(s.raw.is_none() && s.titles.is_empty());
        assert!(s.resume.is_none() && !s.has_saved_tracks());
        s.capture_position(&m);
        s.flush_history();
        assert!(!dir.path().join("config/resume.json").exists());
        assert!(!crate::player::fallback_disc(&m, &mut s).unwrap());
        for action in ["down", "up", "select"] {
            m.command(&["discnav", action]).unwrap();
            let till = Instant::now() + Duration::from_millis(300);
            while Instant::now() < till {
                let _ = m.wait(0.02);
            }
        }
        assert_eq!(m.get("path").as_deref(), Some("bd://menu"));
        m.command(&["quit"]).unwrap();
        println!(
            "Native navigation ready in {:.3}s; clean owned shutdown",
            start.elapsed().as_secs_f64()
        );
    }

    #[test]
    #[ignore = "Read-only authored-menu probe; requires ENIGMAX_TEST_MENU_DISC pointing to a BD-J disc"]
    fn parent_probe_finds_bdj_menu_without_private_java_environment() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let path = std::env::var("ENIGMAX_TEST_MENU_DISC").unwrap();
        let info = inspect(&root.join("runtime"), &path).unwrap();
        println!("Authored menu metadata: {info:?}");
        assert!(info.menu && info.java && !info.stereo);
    }

    #[test]
    #[ignore = "Process-wide handle accounting; run alone with ENIGMAX_TEST_MENU_DISC"]
    fn repeated_metadata_probes_release_disc_handles_without_starting_java() {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentProcess() -> *mut c_void;
            fn GetProcessHandleCount(process: isize, count: *mut u32) -> i32;
            fn GetModuleHandleW(name: *const u16) -> *mut c_void;
        }
        let count = || {
            let mut n = 0;
            assert_ne!(
                unsafe { GetProcessHandleCount(GetCurrentProcess() as isize, &mut n) },
                0
            );
            n
        };
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("runtime");
        // Keep the production engine initialized and idle before accounting
        // for its native dependencies; mpv_create alone is not a ready host.
        let mut host =
            Mpv::new(&Path::new(env!("CARGO_MANIFEST_DIR")).join("libmpv-2.dll")).unwrap();
        for (k, v) in [
            ("config", "no"),
            ("load-scripts", "no"),
            ("vo", "null"),
            ("ao", "null"),
            ("idle", "yes"),
        ] {
            host.option(k, v).unwrap();
        }
        host.init().unwrap();
        // Windows libraries can initialize registry watchers asynchronously.
        // Separate that startup activity from media resource accounting.
        let warm = std::time::Instant::now();
        let mut stable = warm;
        let mut previous = count();
        while warm.elapsed().as_secs() < 20 && stable.elapsed().as_secs() < 2 {
            let _ = host.wait(0.1);
            let current = count();
            if current != previous {
                previous = current;
                stable = std::time::Instant::now();
            }
        }
        let _pinned = Library::load(&root.join("libbluray-4.dll")).unwrap();
        let path = std::env::var("ENIGMAX_TEST_MENU_DISC").unwrap();
        for _ in 0..5 {
            assert!(inspect(&root, &path).unwrap().menu);
        }
        let before = count();
        for _ in 0..50 {
            assert!(inspect(&root, &path).unwrap().menu);
        }
        let after = count();
        let module = "jvm.dll\0".encode_utf16().collect::<Vec<_>>();
        assert!(
            unsafe { GetModuleHandleW(module.as_ptr()) }.is_null(),
            "Metadata probe retained a JVM module"
        );
        assert!(
            after <= before + 2,
            "Disc handles accumulated: {before} -> {after}"
        );
        println!("50 metadata probes: Windows handles {before} -> {after}; no JVM loaded");
    }
}
