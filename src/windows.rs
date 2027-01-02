use std::{
    cell::RefCell,
    ffi::{CStr, c_void},
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    ptr,
    time::{Duration, Instant},
};
type Handle = *mut c_void;
unsafe extern "C" {
    fn cine_menu_begin(menu: Handle, host: Handle, owner: Handle, back: *const u16);
    fn cine_menu_end();
}
// commctrl.h surrounds both task-dialog structures with pshpack1.h.
#[repr(C, packed)]
struct TaskButton {
    id: i32,
    text: *const u16,
}
#[repr(C, packed)]
struct TaskConfig {
    size: u32,
    parent: Handle,
    instance: Handle,
    flags: u32,
    common: u32,
    title: *const u16,
    icon: Handle,
    instruction: *const u16,
    content: *const u16,
    count: u32,
    buttons: *const TaskButton,
    default_button: i32,
    radio_count: u32,
    radios: *const TaskButton,
    default_radio: i32,
    verification: *const u16,
    expanded: *const u16,
    expanded_control: *const u16,
    collapsed_control: *const u16,
    footer_icon: Handle,
    footer: *const u16,
    callback: Handle,
    callback_data: isize,
    width: u32,
}
#[link(name = "comctl32")]
unsafe extern "system" {
    fn TaskDialogIndirect(
        config: *const TaskConfig,
        button: *mut i32,
        radio: *mut i32,
        verification: *mut i32,
    ) -> i32;
}
/// Accessible, DPI-scaled command links with large click targets. No polling loop.
pub fn choose(
    m: &crate::mpv::Mpv,
    heading: &str,
    content: &str,
    choices: &[(i32, &str)],
) -> Result<u32, String> {
    if crate::popup::stereo(m) || crate::popup::xr_active(m) {
        let mut entries = choices
            .iter()
            .map(|(id, label)| crate::popup::Entry::action(*id as u32, (*label).into()))
            .collect::<Vec<_>>();
        if !content.is_empty() {
            entries.insert(
                0,
                crate::popup::Entry {
                    id: 0,
                    literal: false,
                    label: content.chars().take(240).collect(),
                    enabled: false,
                    emphasized: false,
                    controls: None,
                    control_labels: None,
                    swatch: None,
                    slider: None,
                    checked: false,
                    children: vec![],
                },
            );
        }
        return crate::popup::show(m, heading, entries);
    }
    let parent = m
        .get("window-id")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);
    let _ = m.command(&["script-message-to", "enigmax_controls", "popup", "yes"]);
    let result = task_dialog(
        parent as Handle,
        "Enigmax CinePlayer",
        heading,
        content,
        choices,
        choices.first().map_or(0, |v| v.0),
        true,
    );
    let _ = m.command(&["script-message-to", "enigmax_controls", "popup", "no"]);
    result.map(|selected| if selected == 2 { 0 } else { selected as u32 })
}

fn task_dialog(
    parent: Handle,
    title: &str,
    heading: &str,
    content: &str,
    choices: &[(i32, &str)],
    default_button: i32,
    command_links: bool,
) -> Result<i32, String> {
    let texts = choices
        .iter()
        .map(|(_, text)| wide(&crate::i18n::tr(text)))
        .collect::<Vec<_>>();
    let buttons = choices
        .iter()
        .zip(&texts)
        .map(|((id, _), text)| TaskButton {
            id: *id,
            text: text.as_ptr(),
        })
        .collect::<Vec<_>>();
    let title = wide(&crate::i18n::tr(title));
    let heading = wide(&crate::i18n::tr(heading));
    let content = wide(&crate::i18n::tr(content));
    let config = TaskConfig {
        size: std::mem::size_of::<TaskConfig>() as u32,
        parent,
        instance: ptr::null_mut(),
        flags: 0x8 | if command_links { 0x10 | 0x1000 } else { 0 },
        common: 0,
        title: title.as_ptr(),
        icon: ptr::null_mut(),
        instruction: heading.as_ptr(),
        content: content.as_ptr(),
        count: buttons.len() as u32,
        buttons: buttons.as_ptr(),
        default_button,
        radio_count: 0,
        radios: ptr::null(),
        default_radio: 0,
        verification: ptr::null(),
        expanded: ptr::null(),
        expanded_control: ptr::null(),
        collapsed_control: ptr::null(),
        footer_icon: ptr::null_mut(),
        footer: ptr::null(),
        callback: ptr::null_mut(),
        callback_data: 0,
        width: 320,
    };
    let mut selected = 0;
    // Standard Windows modal ownership; all strings and buttons outlive the call.
    let status =
        unsafe { TaskDialogIndirect(&config, &mut selected, ptr::null_mut(), ptr::null_mut()) };
    if status < 0 {
        Err(format!(
            "No se pudo abrir el selector visual: HRESULT {status:#x}"
        ))
    } else {
        Ok(selected)
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryExW(path: *const u16, file: Handle, flags: u32) -> Handle;
    fn GetProcAddress(module: Handle, name: *const i8) -> *mut c_void;
    fn FreeLibrary(module: Handle) -> i32;
    fn SetLastError(error: u32);
    fn GetModuleHandleW(name: *const u16) -> Handle;
    fn MoveFileExW(source: *const u16, destination: *const u16, flags: u32) -> i32;
    fn AddDllDirectory(path: *const u16) -> Handle;
    fn RemoveDllDirectory(cookie: Handle) -> i32;
}
#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(owner: Handle, text: *const u16, title: *const u16, flags: u32) -> i32;
    fn CreatePopupMenu() -> Handle;
    fn AppendMenuW(menu: Handle, flags: u32, id: usize, text: *const u16) -> i32;
    fn DestroyMenu(menu: Handle) -> i32;
    fn GetMenuItemCount(menu: Handle) -> i32;
    fn GetMenuStringW(menu: Handle, id: u32, text: *mut u16, count: i32, flags: u32) -> i32;
    fn GetMenuItemID(menu: Handle, position: i32) -> u32;
    fn GetMenuState(menu: Handle, id: u32, flags: u32) -> u32;
    fn GetSubMenu(menu: Handle, position: i32) -> Handle;
    fn GetCursorPos(point: *mut Point) -> i32;
    fn TrackPopupMenu(
        menu: Handle,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        owner: Handle,
        rect: *const c_void,
    ) -> i32;
    fn SetForegroundWindow(window: Handle) -> i32;
    fn GetForegroundWindow() -> Handle;
    fn GetWindowThreadProcessId(window: Handle, process: *mut u32) -> u32;
    fn PostMessageW(window: Handle, message: u32, w: usize, l: isize) -> i32;
    fn CreateWindowExW(
        ex: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: Handle,
        menu: Handle,
        instance: Handle,
        param: Handle,
    ) -> Handle;
    fn DestroyWindow(window: Handle) -> i32;
    fn ShowWindow(window: Handle, command: i32) -> i32;
    fn IsWindow(window: Handle) -> i32;
    fn SetPropW(window: Handle, name: *const u16, value: Handle) -> i32;
    fn GetPropW(window: Handle, name: *const u16) -> Handle;
    fn RemovePropW(window: Handle, name: *const u16) -> Handle;
    fn PeekMessageW(message: *mut Message, window: Handle, min: u32, max: u32, remove: u32) -> i32;
    fn TranslateMessage(message: *const Message) -> i32;
    fn DispatchMessageW(message: *const Message) -> isize;
    fn PostQuitMessage(code: i32);
    fn MsgWaitForMultipleObjectsEx(
        count: u32,
        handles: *const Handle,
        timeout: u32,
        wake: u32,
        flags: u32,
    ) -> u32;
    fn LoadImageW(
        instance: Handle,
        name: *const u16,
        kind: u32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> Handle;
    fn DestroyIcon(icon: Handle) -> i32;
    fn GetSystemMetrics(index: i32) -> i32;
    fn GetClientRect(window: Handle, rect: *mut WindowRect) -> i32;
    fn ClientToScreen(window: Handle, point: *mut Point) -> i32;
    fn MonitorFromWindow(window: Handle, flags: u32) -> Handle;
    fn GetMonitorInfoW(monitor: Handle, info: *mut MonitorInfo) -> i32;
    fn GetDpiForWindow(window: Handle) -> u32;
    fn GetWindowDpiAwarenessContext(window: Handle) -> Handle;
    fn AreDpiAwarenessContextsEqual(a: Handle, b: Handle) -> i32;
    fn GetWindowLongPtrW(window: Handle, index: i32) -> isize;
    fn SendMessageTimeoutW(
        window: Handle,
        message: u32,
        w: usize,
        l: isize,
        flags: u32,
        timeout: u32,
        result: *mut usize,
    ) -> isize;
}
#[repr(C)]
#[derive(Default)]
struct Point {
    x: i32,
    y: i32,
}
#[repr(C)]
#[derive(Default)]
struct Message {
    window: Handle,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    point: Point,
    private: u32,
}

/// An unowned window keeps the controller and mpv VO input queues independent.
/// Reuse it so the WM_NULL posted after tracking is actually consumed alive.
struct MenuHost(Handle);
const MENU_MARKER: &str = "EnigmaxCinePlayer.PopupHost";
impl MenuHost {
    fn valid(&self) -> bool {
        unsafe {
            IsWindow(self.0) != 0
                && GetPropW(self.0, wide(MENU_MARKER).as_ptr()) == GetModuleHandleW(ptr::null())
        }
    }
    fn new() -> Result<Self, String> {
        let h = unsafe {
            CreateWindowExW(
                0x80,
                wide("STATIC").as_ptr(),
                wide("Enigmax CinePlayer — Menús").as_ptr(),
                0x80000000,
                0,
                0,
                0,
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        if h.is_null() {
            return Err(format!(
                "No se pudo crear la ventana del menú: {}",
                std::io::Error::last_os_error()
            ));
        }
        if unsafe { SetPropW(h, wide(MENU_MARKER).as_ptr(), GetModuleHandleW(ptr::null())) } == 0 {
            unsafe {
                DestroyWindow(h);
            }
            return Err("No se pudo identificar la ventana del menú".into());
        }
        Ok(Self(h))
    }
    fn pump(&self) {
        let mut message = Message::default();
        for _ in 0..64 {
            if unsafe { PeekMessageW(&mut message, self.0, 0, 0, 1) } == 0 {
                break;
            }
            if message.message == 0x12 {
                unsafe {
                    PostQuitMessage(message.wparam as i32);
                }
                break;
            }
            unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
}
impl Drop for MenuHost {
    fn drop(&mut self) {
        if self.valid() {
            unsafe {
                RemovePropW(self.0, wide(MENU_MARKER).as_ptr());
                DestroyWindow(self.0);
            }
        }
    }
}
thread_local! {static MENU_HOST: RefCell<Option<MenuHost>> = const {RefCell::new(None)};}

struct DependencyDirectory(Handle);
impl Drop for DependencyDirectory {
    fn drop(&mut self) {
        unsafe { RemoveDllDirectory(self.0) };
    }
}
pub struct Library {
    handle: Handle,
    // Keep the registered, application-owned runtime directory alive while
    // the module and its delayed dependencies may need it. Never add PATH/CWD.
    _runtime: Option<DependencyDirectory>,
}
pub fn replace_file(source: &Path, destination: &Path) -> Result<(), String> {
    let a = source
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    let b = destination
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    if unsafe { MoveFileExW(a.as_ptr(), b.as_ptr(), 1 | 8) } == 0 {
        Err(std::io::Error::last_os_error().to_string())
    } else {
        Ok(())
    }
}
impl Library {
    pub fn load(path: &Path) -> Result<Self, String> {
        let resolved =
            std::fs::canonicalize(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let runtime = resolved.parent().map(|p| p.join("runtime"));
        let runtime = if let Some(path) = runtime.filter(|p| p.is_dir()) {
            let path = std::fs::canonicalize(&path).map_err(|e| e.to_string())?;
            let wide = path
                .as_os_str()
                .encode_wide()
                .chain(Some(0))
                .collect::<Vec<_>>();
            let cookie = unsafe { AddDllDirectory(wide.as_ptr()) };
            if cookie.is_null() {
                return Err(format!(
                    "No se pudo registrar runtime: {}",
                    std::io::Error::last_os_error()
                ));
            }
            Some(DependencyDirectory(cookie))
        } else {
            None
        };
        let path = resolved
            .as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<_>>();
        // DLL folder, application directory, explicitly registered runtime and
        // system locations. LOAD_LIBRARY_SEARCH_DEFAULT_DIRS excludes PATH/CWD.
        let handle = unsafe { LoadLibraryExW(path.as_ptr(), ptr::null_mut(), 0x100 | 0x1000) };
        if handle.is_null() {
            Err(format!(
                "No se pudo cargar {}: {}",
                resolved.display(),
                std::io::Error::last_os_error()
            ))
        } else {
            Ok(Self {
                handle,
                _runtime: runtime,
            })
        }
    }
    pub fn symbol(&self, name: &CStr) -> Result<*mut c_void, String> {
        let p = unsafe { GetProcAddress(self.handle, name.as_ptr()) };
        if p.is_null() {
            Err(format!("libmpv no exporta {}", name.to_string_lossy()))
        } else {
            Ok(p)
        }
    }
}
impl Drop for Library {
    fn drop(&mut self) {
        unsafe { FreeLibrary(self.handle) };
    }
}

pub fn message(text: &str, error: bool) {
    notice(
        "Enigmax CinePlayer",
        if error { "Error" } else { "Información" },
        text,
        false,
    );
}
pub fn notice(title: &str, heading: &str, text: &str, question: bool) -> bool {
    let buttons: &[(i32, &str)] = if question {
        &[(6, "Actualizar"), (2, "Cancelar")]
    } else {
        &[(1, "Aceptar")]
    };
    match task_dialog(
        ptr::null_mut(),
        title,
        heading,
        text,
        buttons,
        if question { 2 } else { 1 },
        false,
    ) {
        Ok(button) => button == 6,
        Err(_) => {
            // Windows common controls can be unavailable during startup failure.
            unsafe {
                MessageBoxW(
                    ptr::null_mut(),
                    wide(&crate::i18n::tr(text)).as_ptr(),
                    wide(&crate::i18n::tr(title)).as_ptr(),
                    if question { 0x124 } else { 0x40 },
                ) == 6
            }
        }
    }
}

/// Owned icon resources. Keep this alive until after libmpv destroys its window.
pub struct Branding {
    small: Handle,
    large: Handle,
    applied_to: usize,
}

impl Branding {
    pub fn new() -> Result<Self, String> {
        // Resource ordinal 1 is embedded by assets/windows.rc.
        let module = unsafe { GetModuleHandleW(ptr::null()) };
        // MAKEINTRESOURCEW(1): this ordinal token is never dereferenced by Rust.
        let resource = std::ptr::without_provenance::<u16>(1);
        let small = unsafe {
            LoadImageW(
                module,
                resource,
                1,
                GetSystemMetrics(49),
                GetSystemMetrics(50),
                0,
            )
        };
        let large = unsafe {
            LoadImageW(
                module,
                resource,
                1,
                GetSystemMetrics(11),
                GetSystemMetrics(12),
                0,
            )
        };
        if small.is_null() || large.is_null() {
            let error = std::io::Error::last_os_error();
            if !small.is_null() {
                unsafe { DestroyIcon(small) };
            }
            if !large.is_null() {
                unsafe { DestroyIcon(large) };
            }
            return Err(format!(
                "No se pudo cargar el icono de Enigmax CinePlayer: {error}"
            ));
        }
        Ok(Self {
            small,
            large,
            applied_to: 0,
        })
    }

    pub fn apply(&mut self, window: usize) -> Result<(), String> {
        if window == 0 || self.applied_to == window {
            return Ok(());
        }
        let mut result = 0;
        for (size, icon) in [(0, self.small), (1, self.large)] {
            // WM_SETICON. A timeout prevents a stalled video thread blocking the controller.
            if unsafe {
                SendMessageTimeoutW(
                    window as Handle,
                    0x80,
                    size,
                    icon as isize,
                    2,
                    1000,
                    &mut result,
                )
            } == 0
            {
                return Err(format!(
                    "No se pudo aplicar el icono: {}",
                    std::io::Error::last_os_error()
                ));
            }
        }
        self.applied_to = window;
        Ok(())
    }
}

impl Drop for Branding {
    fn drop(&mut self) {
        unsafe {
            DestroyIcon(self.small);
            DestroyIcon(self.large);
        }
    }
}

/// Native menu; Windows provides mouse/keyboard navigation, accessibility and DPI scaling.
pub struct Menu(Handle);
/// Player-owned information uses the same stereo surface as its menus.
pub fn player_message(m: &crate::mpv::Mpv, text: &str, error: bool) {
    if !crate::popup::stereo(m) && !crate::popup::xr_active(m) {
        message(text, error);
        return;
    }
    overlay_message(m, text, error);
}
pub fn about(m: &crate::mpv::Mpv, text: &str) {
    if crate::popup::about(m, text).is_err() && !m.shutdown_requested() {
        notice("Enigmax CinePlayer", "Acerca de", text, false);
    }
}
pub fn overlay_message(m: &crate::mpv::Mpv, text: &str, error: bool) {
    overlay_text(m, text, if error { "Error" } else { "Información" }, true);
}
fn overlay_text(m: &crate::mpv::Mpv, text: &str, title: &str, accept: bool) {
    let w = m
        .get("osd-width")
        .and_then(|v| v.parse::<i32>().ok())
        .unwrap_or(1280);
    let h = m
        .get("osd-height")
        .and_then(|v| v.parse::<i32>().ok())
        .unwrap_or(720);
    let width = (w * 2 / 3).clamp(400, 1000).min(w - 16);
    let font = ((h / 13).clamp(22, 64) / 3).clamp(11, 24);
    let chars = ((width - 64) / (font * 4 / 5).max(1)).max(10) as usize;
    let mut entries = Vec::new();
    let text = crate::i18n::tr(text);
    for line in text.lines() {
        let line = line.chars().take(4096).collect::<Vec<_>>();
        let mut rest = line.as_slice();
        while !rest.is_empty() {
            let cut = if rest.len() <= chars
                || (width >= 400
                    && rest.starts_with(&['h', 't', 't', 'p', 's'])
                    && rest.len() <= 48)
            {
                rest.len()
            } else {
                rest[..chars]
                    .iter()
                    .rposition(|c| c.is_whitespace())
                    .filter(|pos| *pos > chars / 3)
                    .map_or(chars, |pos| pos + 1)
            };
            let (chunk, remainder) = rest.split_at(cut);
            rest = remainder;
            entries.push(crate::popup::Entry {
                id: 0,
                literal: true,
                label: chunk.iter().collect(),
                checked: false,
                enabled: false,
                emphasized: false,
                controls: None,
                control_labels: None,
                swatch: None,
                slider: None,
                children: vec![],
            });
            if entries.len() >= 1000 {
                break;
            }
        }
        if entries.len() >= 1000 {
            break;
        }
    }
    // Do not auto-scroll long informational overlays to a trailing action.
    if accept {
        entries.push(crate::popup::Entry::action(1, "Aceptar".into()));
    }
    let _ = crate::popup::show_information(m, title, entries);
}
impl Menu {
    pub fn new() -> Result<Self, String> {
        let h = unsafe { CreatePopupMenu() };
        if h.is_null() {
            Err("No se pudo crear el menú de Windows".into())
        } else {
            Ok(Self(h))
        }
    }
    pub fn item(&self, id: u32, text: &str, checked: bool) -> Result<(), String> {
        self.literal_item(id, &crate::i18n::tr(text), checked)
    }
    pub(crate) fn literal_item(&self, id: u32, text: &str, checked: bool) -> Result<(), String> {
        // Ampersands in media/track/device names must not become keyboard mnemonics.
        let text = wide(&text.replace('&', "&&"));
        let ok = unsafe {
            AppendMenuW(
                self.0,
                if checked { 8 } else { 0 },
                id as usize,
                text.as_ptr(),
            )
        };
        if ok == 0 {
            Err("No se pudo añadir una opción al menú".into())
        } else {
            Ok(())
        }
    }
    /// Read-only status line; Windows excludes it from keyboard navigation.
    pub fn label(&self, text: &str) -> Result<(), String> {
        let text = wide(&crate::i18n::tr(text).replace('&', "&&"));
        if unsafe { AppendMenuW(self.0, 1, 0, text.as_ptr()) } == 0 {
            Err("No se pudo mostrar el estado del menú".into())
        } else {
            Ok(())
        }
    }
    pub fn submenu(&self, text: &str, child: Menu) -> Result<(), String> {
        let ok = unsafe {
            AppendMenuW(
                self.0,
                0x10,
                child.0 as usize,
                wide(&crate::i18n::tr(text).replace('&', "&&")).as_ptr(),
            )
        };
        if ok == 0 {
            return Err("No se pudo añadir el submenú".into());
        }
        std::mem::forget(child); // DestroyMenu(parent) also destroys its submenus.
        Ok(())
    }
    pub fn separator(&self) {
        unsafe { AppendMenuW(self.0, 0x800, 0, ptr::null()) };
    }
    pub fn show(&self, m: &crate::mpv::Mpv) -> Result<u32, String> {
        self.show_titled(m, "Opciones")
    }
    pub(crate) fn show_titled(&self, m: &crate::mpv::Mpv, title: &str) -> Result<u32, String> {
        if crate::popup::needs_eye_projection(crate::popup::projection(m))
            || crate::popup::xr_active(m)
            || m.user_data("user-data/enigmax-toolbar-popup").as_deref() == Some("yes")
        {
            return crate::popup::show(m, title, self.entries()?);
        }
        let window = m.get("window-id").and_then(|v| v.parse().ok()).unwrap_or(0);
        // Pause only overlay input/timing, not the movie. The Lua script also
        // keeps the bar visible and resets its activity time on return.
        let _ = m.command(&["script-message-to", "enigmax_controls", "popup", "yes"]);
        let result = self.show_window(window);
        let _ = m.command(&["script-message-to", "enigmax_controls", "popup", "no"]);
        result
    }
    pub(crate) fn entries(&self) -> Result<Vec<crate::popup::Entry>, String> {
        fn read(menu: Handle, depth: usize) -> Result<Vec<crate::popup::Entry>, String> {
            if depth > 16 {
                return Err("El menú supera el límite de profundidad".into());
            }
            let count = unsafe { GetMenuItemCount(menu) };
            if !(0..=10000).contains(&count) {
                return Err("Número de opciones no válido".into());
            }
            let mut items = Vec::new();
            for i in 0..count {
                let state = unsafe { GetMenuState(menu, i as u32, 0x400) };
                let child = unsafe { GetSubMenu(menu, i) };
                if child.is_null() && state & 0x800 != 0 {
                    continue;
                }
                let mut text = vec![0u16; 4096];
                let n = unsafe { GetMenuStringW(menu, i as u32, text.as_mut_ptr(), 4096, 0x400) };
                if n < 0 {
                    return Err("No se pudo leer la opción".into());
                }
                let label = String::from_utf16_lossy(&text[..n as usize]).replace("&&", "&");
                items.push(crate::popup::Entry {
                    id: unsafe { GetMenuItemID(menu, i) },
                    label,
                    literal: true,
                    checked: state & 8 != 0,
                    enabled: state & 3 == 0,
                    emphasized: false,
                    controls: None,
                    control_labels: None,
                    swatch: None,
                    slider: None,
                    children: if child.is_null() {
                        vec![]
                    } else {
                        read(child, depth + 1)?
                    },
                });
            }
            Ok(items)
        }
        read(self.0, 0)
    }
    fn show_window(&self, window: usize) -> Result<u32, String> {
        let foreground = unsafe { GetForegroundWindow() };
        let mut pid = 0;
        if !foreground.is_null() {
            unsafe {
                GetWindowThreadProcessId(foreground, &mut pid);
            }
            if pid != std::process::id() {
                return Ok(0);
            } // stale request: do not steal another app's focus
        }
        let owner = if window == 0 {
            foreground
        } else {
            window as Handle
        };
        if owner.is_null() || unsafe { IsWindow(owner) } == 0 {
            return Ok(0);
        }
        unsafe {
            GetWindowThreadProcessId(owner, &mut pid);
        }
        if pid != std::process::id() {
            return Err("La ventana del reproductor no es válida".into());
        }
        let mut point = Point::default();
        if unsafe { GetCursorPos(&mut point) } == 0 {
            return Err("No se pudo localizar el cursor".into());
        }
        // Menus opened from the floating shelf grow upward, inside the movie,
        // rather than extending below the player into another application.
        let mut client = WindowRect::default();
        let mut lower = Point::default();
        let above = unsafe { GetClientRect(owner, &mut client) } != 0 && {
            lower.y = client.bottom * 3 / 4;
            (unsafe { ClientToScreen(owner, &mut lower) }) != 0 && point.y >= lower.y
        };
        MENU_HOST.with(|slot| {
            let mut slot = slot.borrow_mut();
            if slot.as_ref().is_none_or(|h| !h.valid()) {
                *slot = Some(MenuHost::new()?);
            }
            let host = slot.as_ref().ok_or("Falta la ventana del menú")?;
            host.pump();
            unsafe {
                ShowWindow(host.0, 4);
                SetForegroundWindow(host.0);
            }
            let until = Instant::now() + Duration::from_millis(200);
            loop {
                host.pump();
                if unsafe { GetForegroundWindow() } == host.0 {
                    break;
                }
                if Instant::now() >= until {
                    unsafe {
                        ShowWindow(host.0, 0);
                    }
                    return Err("Windows no pudo activar el menú del reproductor".into());
                }
                unsafe {
                    MsgWaitForMultipleObjectsEx(0, ptr::null(), 10, 0x04FF, 0x4);
                }
            }
            let back = wide(&crate::i18n::tr("‹  Volver"));
            unsafe {
                cine_menu_begin(self.0, host.0, owner, back.as_ptr());
                SetLastError(0);
            }
            let id = unsafe {
                TrackPopupMenu(
                    self.0,
                    0x100 | 0x2 | if above { 0x20 | 0x8 } else { 0 },
                    point.x,
                    point.y,
                    0,
                    host.0,
                    ptr::null(),
                )
            };
            let error = std::io::Error::last_os_error();
            unsafe {
                cine_menu_end();
                PostMessageW(host.0, 0, 0, 0);
            }
            host.pump(); // WM_NULL must reach a live window, not one just destroyed
            let current = unsafe { GetForegroundWindow() };
            let restore = current == host.0 || current == owner;
            unsafe {
                ShowWindow(host.0, 0);
            }
            if restore && unsafe { IsWindow(owner) } != 0 {
                unsafe {
                    SetForegroundWindow(owner);
                }
                let mut result = 0;
                // Activation across queues is asynchronous. Wait boundedly for
                // the video window to process it before accepting another menu.
                unsafe {
                    SendMessageTimeoutW(owner, 0, 0, 0, 2, 200, &mut result);
                }
            }
            if id == 0 && error.raw_os_error().unwrap_or(0) != 0 {
                Err(format!("Error del menú: {error}"))
            } else {
                Ok(id as u32)
            }
        })
    }
}
impl Drop for Menu {
    fn drop(&mut self) {
        unsafe { DestroyMenu(self.0) };
    }
}

#[cfg(test)]
mod menu_tests {
    use super::*;
    #[test]
    fn explorer_paths_preserve_unicode_spaces_and_order() {
        let folder = PathBuf::from(r"E:\Cine 3D");
        let files = wide("E:\\Cine 3D\0Uno.iso\0Dos ñ.mkv\0");
        assert_eq!(
            selected_files(&files, true),
            [folder.join("Uno.iso"), folder.join("Dos ñ.mkv")]
        );
        let one = wide(r"E:\Cine 3D\Dos ñ.mkv");
        for multi in [true, false] {
            assert_eq!(selected_files(&one, multi), [folder.join("Dos ñ.mkv")]);
        }
    }
    #[test]
    fn stereo_snapshot_keeps_submenus_with_eight_children() {
        let menu = Menu::new().unwrap();
        let child = Menu::new().unwrap();
        menu.item(1, "Inicio", false).unwrap();
        for id in 10..18 {
            child.item(id, "Opción", id == 12).unwrap();
        }
        menu.submenu("A && B & C", child).unwrap();
        let items = menu.entries().unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[1].label, "A && B & C");
        assert!(items[1].literal);
        assert_eq!(items[1].children.len(), 8);
        assert_eq!(items[1].children[2].id, 12);
        assert!(items[1].children[2].checked);
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetGuiResources(process: Handle, flags: u32) -> u32;
        fn GetMenuStringW(menu: Handle, id: u32, text: *mut u16, count: i32, flags: u32) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> Handle;
    }
    #[test]
    #[ignore = "Run separately: GetGuiResources counts resources from all parallel video tests"]
    fn native_popup_theme_preserves_text_and_releases_gdi_resources() {
        let host = MenuHost::new().unwrap();
        let root = Menu::new().unwrap();
        root.label("Subtítulos").unwrap();
        root.separator();
        root.item(7, "Español · Forzados\nPGS", true).unwrap();
        let child = Menu::new().unwrap();
        child.item(8, "Rojo/cian", false).unwrap();
        root.submenu("3D", child).unwrap();
        let before = unsafe { GetGuiResources(GetCurrentProcess(), 0) };
        let back = wide(&crate::i18n::tr("‹  Volver"));
        for _ in 0..100 {
            unsafe {
                cine_menu_begin(root.0, host.0, host.0, back.as_ptr());
            }
            let mut s = [0u16; 80];
            let n = unsafe { GetMenuStringW(root.0, 7, s.as_mut_ptr(), 80, 0) };
            assert_eq!(
                String::from_utf16_lossy(&s[..n as usize]),
                "Español · Forzados\nPGS"
            );
            unsafe {
                cine_menu_end();
            }
        }
        let after = unsafe { GetGuiResources(GetCurrentProcess(), 0) };
        println!("100 menu theme lifetimes: GDI {before} -> {after}");
        assert!(after <= before + 2, "GDI grew: {before} -> {after}");
    }
}

#[repr(C)]
struct OpenFileName {
    size: u32,
    owner: Handle,
    instance: Handle,
    filter: *const u16,
    custom: *mut u16,
    max_custom: u32,
    filter_index: u32,
    file: *mut u16,
    max_file: u32,
    title_file: *mut u16,
    max_title: u32,
    initial_dir: *const u16,
    title: *const u16,
    flags: u32,
    file_offset: u16,
    extension: u16,
    default_ext: *const u16,
    custom_data: isize,
    hook: *mut c_void,
    template: *const u16,
    reserved: *mut c_void,
    reserved2: u32,
    flags_ex: u32,
}
#[link(name = "comdlg32")]
unsafe extern "system" {
    fn GetOpenFileNameW(data: *mut OpenFileName) -> i32;
    fn CommDlgExtendedError() -> u32;
}
pub fn open_file(owner: usize, subtitles: bool) -> Result<Option<PathBuf>, String> {
    Ok(choose_files(owner, subtitles, false)?.into_iter().next())
}
pub fn queue_files(owner: usize) -> Result<Vec<PathBuf>, String> {
    choose_files(owner, false, true)
}
fn selected_files(buffer: &[u16], multi: bool) -> Vec<PathBuf> {
    let mut parts = buffer
        .split(|v| *v == 0)
        .take_while(|v| !v.is_empty())
        .map(|v| PathBuf::from(std::ffi::OsString::from_wide(v)));
    let Some(base) = parts.next() else {
        return Vec::new();
    };
    if multi {
        let paths: Vec<_> = parts.map(|p| base.join(p)).collect();
        if !paths.is_empty() {
            return paths;
        }
    }
    vec![base]
}
fn choose_files(owner: usize, subtitles: bool, multi: bool) -> Result<Vec<PathBuf>, String> {
    let mut buffer = vec![0u16; 32768];
    let filter = if subtitles {
        wide(&format!(
            "{}\0*.srt;*.ass;*.ssa;*.sup;*.idx;*.sub;*.vtt;*.ttml;*.dfxp;*.smi;*.sami;*.mpl2;*.jss;*.scc;*.stl\0*.*\0*.*\0",
            crate::i18n::tr("Subtítulos")
        ))
    } else {
        let video = "*.mkv;*.mk3d;*.mp4;*.iso;*.m2ts;*.bdmv;*.avi;*.mov;*.webm;*.ts;*.mts;*.mpg;*.mpeg;*.vob;*.m4v;*.wmv;*.asf;*.mxf;*.flv;*.3gp;*.ogv;*.m2v;*.mka;*.rm;*.rmvb;*.ssif;*.mpls;*.ifo;*.3g2;*.f4v;*.dv;*.h264;*.264;*.h265;*.265;*.hevc;*.h266;*.vvc;*.mjpg;*.mjpeg;*.nut;*.ogm;*.trp;*.tp;*.mod;*.tod;*.qt;*.mpv;*.dif;*.dat;*.avs2;*.avs3;*.evc;*.jxs;*.jpegxs";
        let audio = "*.aac;*.ac3;*.eac3;*.dts;*.flac;*.wav;*.mp3;*.m4a;*.ogg;*.opus;*.wma;*.aiff;*.alac;*.mka;*.mp2;*.wv;*.tta;*.caf;*.thd;*.mlp;*.dtsma;*.dtshd;*.dsf;*.dff;*.aif;*.au;*.amr;*.ape;*.oga;*.m4b;*.cda;*.c2";
        wide(&format!(
            "{} / Audio / Blu-ray / DVD\0{video};{audio}\0{}\0{video}\0Audio\0{audio}\0Blu-ray / UHD / DVD\0*.iso;*.bdmv;*.mpls;*.ssif;*.ifo\0*.*\0*.*\0",
            crate::i18n::tr("Vídeo"),
            crate::i18n::tr("Vídeo")
        ))
    };
    let title = wide(&crate::i18n::tr(if subtitles {
        "Añadir subtítulos"
    } else {
        "Abrir vídeo"
    }));
    // SAFETY: OPENFILENAMEW permits zero for all unused pointer/optional fields.
    let mut data: OpenFileName = unsafe { std::mem::zeroed() };
    data.size = std::mem::size_of::<OpenFileName>() as u32;
    data.owner = owner as Handle;
    data.filter = filter.as_ptr();
    data.filter_index = 1;
    data.file = buffer.as_mut_ptr();
    data.max_file = buffer.len() as u32;
    data.title = title.as_ptr();
    data.flags = 0x1000 | 0x800 | 0x8 | 0x80000;
    if multi {
        data.flags |= 0x200;
    } // OFN_ALLOWMULTISELECT with OFN_EXPLORER
    if unsafe { GetOpenFileNameW(&mut data) } != 0 {
        Ok(selected_files(&buffer, multi))
    } else {
        let error = unsafe { CommDlgExtendedError() };
        if error == 0 {
            Ok(Vec::new())
        } else {
            Err(format!("Error del selector de archivos: {error}"))
        }
    }
}

#[repr(C)]
#[derive(Default)]
struct WindowRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}
#[repr(C)]
pub struct WindowPlacement {
    length: u32,
    flags: u32,
    show: u32,
    min: [i32; 2],
    max: [i32; 2],
    normal: [i32; 4],
}
#[link(name = "user32")]
unsafe extern "system" {
    fn GetWindowPlacement(window: Handle, placement: *mut WindowPlacement) -> i32;
    fn SetWindowPlacement(window: Handle, placement: *const WindowPlacement) -> i32;
}
pub fn capture_placement(window: usize) -> Option<WindowPlacement> {
    let mut p = WindowPlacement {
        length: std::mem::size_of::<WindowPlacement>() as u32,
        flags: 0,
        show: 0,
        min: [0; 2],
        max: [0; 2],
        normal: [0; 4],
    };
    (unsafe { GetWindowPlacement(window as Handle, &mut p) } != 0).then_some(p)
}
pub fn restore_placement(window: usize, p: &WindowPlacement) -> bool {
    unsafe { SetWindowPlacement(window as Handle, p) != 0 }
}
#[repr(C)]
struct MonitorInfo {
    size: u32,
    monitor: WindowRect,
    work: WindowRect,
    flags: u32,
}
/// Fit a 16:9 client rectangle inside half the physical monitor dimensions.
/// Quantize to whole 16x9 units, avoiding fractional pixels on unusual monitors.
fn movie_client_size(width: i32, height: i32) -> Option<(i32, i32)> {
    let units = (width / 32).min(height / 18);
    (units > 0).then_some((units * 16, units * 9))
}
/// mpv owns window sizing on its VO thread, including DPI-aware borders.
/// Keep its geometry option authoritative across render-backend recreation.
pub fn movie_geometry(window: usize) -> Result<String, String> {
    let mut info = MonitorInfo {
        size: std::mem::size_of::<MonitorInfo>() as u32,
        monitor: WindowRect::default(),
        work: WindowRect::default(),
        flags: 0,
    };
    if unsafe { GetMonitorInfoW(MonitorFromWindow(window as Handle, 2), &mut info) } == 0 {
        return Err("No se pudo consultar la pantalla de reproducción".into());
    }
    let (w, h) = movie_client_size(
        info.monitor.right - info.monitor.left,
        info.monitor.bottom - info.monitor.top,
    )
    .ok_or("Dimensiones de pantalla no válidas")?;
    Ok(format!("{w}x{h}"))
}
#[cfg(test)]
#[test]
fn half_screen_client_is_16_by_9_on_portrait_ultrawide_and_4k() {
    for (w, h) in [
        (1920, 1080),
        (3840, 2160),
        (3440, 1440),
        (1080, 1920),
        (2560, 1600),
    ] {
        let (cw, ch) = movie_client_size(w, h).unwrap();
        assert_eq!(cw * 9, ch * 16);
        assert!(cw <= w / 2 && ch <= h / 2);
        assert!(cw + 16 > w / 2 || ch + 9 > h / 2);
    }
    assert_eq!(movie_client_size(0, 1080), None);
}
/// On-demand physical window diagnostics, never a playback polling loop.
pub fn display_geometry(window: usize) -> Option<serde_json::Value> {
    let hwnd = window as Handle;
    let mut client = WindowRect::default();
    let mut origin = Point::default();
    let mut info = MonitorInfo {
        size: std::mem::size_of::<MonitorInfo>() as u32,
        monitor: WindowRect::default(),
        work: WindowRect::default(),
        flags: 0,
    };
    unsafe {
        if IsWindow(hwnd) == 0
            || GetClientRect(hwnd, &mut client) == 0
            || ClientToScreen(hwnd, &mut origin) == 0
            || GetMonitorInfoW(MonitorFromWindow(hwnd, 2), &mut info) == 0
        {
            return None;
        }
        Some(serde_json::json!({
            "client": [origin.x, origin.y, client.right-client.left, client.bottom-client.top],
            "monitor": [info.monitor.left, info.monitor.top,
                info.monitor.right-info.monitor.left, info.monitor.bottom-info.monitor.top],
            "dpi": GetDpiForWindow(hwnd),
            "perMonitorV2": AreDpiAwarenessContextsEqual(GetWindowDpiAwarenessContext(hwnd), -4isize as Handle) != 0,
            "borderStyle": GetWindowLongPtrW(hwnd, -16) & 0x00c40000,
        }))
    }
}

#[cfg(test)]
impl Menu {
    pub fn labels(&self) -> Vec<String> {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetMenuItemCount(menu: Handle) -> i32;
            fn GetMenuStringW(menu: Handle, item: u32, text: *mut u16, max: i32, flags: u32)
            -> i32;
        }
        let mut labels = Vec::new();
        for i in 0..unsafe { GetMenuItemCount(self.0) } {
            let mut text = [0u16; 512];
            let len = unsafe { GetMenuStringW(self.0, i as u32, text.as_mut_ptr(), 512, 0x400) };
            if len > 0 {
                labels.push(String::from_utf16_lossy(&text[..len as usize]));
            }
        }
        labels
    }
}

unsafe extern "C" {
    fn cine_name(owner: Handle, title: *const u16, cancel: *const u16, name: *mut u16) -> i32;
    fn cine_folder(owner: Handle, title: *const u16, path: *mut u16) -> i32;
    fn cine_copy(owner: Handle, text: *const u16) -> i32;
    fn cine_clock(epoch: u64, parts: *mut u16) -> i32;
}
pub fn local_time(ms: u64) -> Option<[u16; 5]> {
    let mut v = [0; 5];
    (ms < 253402300800000 && unsafe { cine_clock(ms, v.as_mut_ptr()) } != 0).then_some(v)
}
pub fn copy_info(owner: usize, text: &str) -> Result<(), String> {
    if unsafe { cine_copy(owner as Handle, wide(text).as_ptr()) } == 0 {
        Err("Clipboard".into())
    } else {
        Ok(())
    }
}
pub fn mark_name(owner: usize, current: &str) -> Option<String> {
    let mut buf = wide(current);
    buf.resize(65, 0);
    buf[64] = 0;
    let title = wide(&crate::i18n::tr("Nombre del marcador"));
    let cancel = wide(&crate::i18n::tr("Cancelar"));
    (unsafe {
        cine_name(
            owner as Handle,
            title.as_ptr(),
            cancel.as_ptr(),
            buf.as_mut_ptr(),
        )
    } != 0)
        .then(|| {
            String::from_utf16_lossy(&buf[..buf.iter().position(|v| *v == 0).unwrap_or(64)])
                .trim()
                .to_owned()
        })
}
pub fn folder(owner: usize) -> Option<PathBuf> {
    let mut buf = [0u16; 260];
    (unsafe {
        cine_folder(
            owner as Handle,
            wide("Blu-ray / UHD").as_ptr(),
            buf.as_mut_ptr(),
        )
    } != 0)
        .then(|| selected_files(&buf, false).pop())
        .flatten()
}
#[link(name = "comdlg32")]
unsafe extern "system" {
    fn GetSaveFileNameW(data: *mut OpenFileName) -> i32;
}
pub fn output_file(owner: usize, save: bool, png: bool) -> Result<Option<PathBuf>, String> {
    let mut buf = vec![0u16; 32768];
    let filter = wide(if png {
        "PNG\0*.png\0"
    } else {
        "M3U / M3U8\0*.m3u;*.m3u8\0"
    });
    let ext = wide(if png { "png" } else { "m3u8" });
    let mut d: OpenFileName = unsafe { std::mem::zeroed() };
    d.size = std::mem::size_of::<OpenFileName>() as u32;
    d.owner = owner as Handle;
    d.filter = filter.as_ptr();
    d.file = buf.as_mut_ptr();
    d.max_file = buf.len() as u32;
    d.default_ext = ext.as_ptr();
    d.flags = 0x80000 | 0x800 | 8 | if save { 2 } else { 0x1000 };
    let ok = unsafe {
        if save {
            GetSaveFileNameW(&mut d)
        } else {
            GetOpenFileNameW(&mut d)
        }
    };
    if ok == 0 {
        let err = unsafe { CommDlgExtendedError() };
        return if err == 0 {
            Ok(None)
        } else {
            Err(format!("M3U: {err}"))
        };
    }
    Ok(selected_files(&buf, false).pop())
}
