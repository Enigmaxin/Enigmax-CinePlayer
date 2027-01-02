//! Minimal owned bindings to the stable libmpv C client API.
//! The library is loaded by absolute path, never from a media file's directory.
use crate::windows;
use std::{
    cell::RefCell,
    ffi::{CStr, CString, c_char, c_int, c_void},
    path::Path,
    ptr,
};

#[repr(C)]
pub struct Event {
    pub id: c_int,
    pub error: c_int,
    pub userdata: u64,
    pub data: *mut c_void,
}
#[repr(C)]
pub struct ClientMessage {
    pub count: c_int,
    pub args: *const *const c_char,
}
#[repr(C)]
pub struct EndFile {
    pub reason: c_int,
    pub error: c_int,
}

type Handle = *mut c_void;
type Create = unsafe extern "C" fn() -> Handle;
type Destroy = unsafe extern "C" fn(Handle);
type Init = unsafe extern "C" fn(Handle) -> c_int;
type Set = unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int;
type Command = unsafe extern "C" fn(Handle, *const *const c_char) -> c_int;
type CommandAsync = unsafe extern "C" fn(Handle, u64, *const *const c_char) -> c_int;
type Get = unsafe extern "C" fn(Handle, *const c_char) -> *mut c_char;
type Free = unsafe extern "C" fn(*mut c_void);
type Wait = unsafe extern "C" fn(Handle, f64) -> *const Event;
type Error = unsafe extern "C" fn(c_int) -> *const c_char;
type Name = unsafe extern "C" fn(Handle) -> *const c_char;
type Version = unsafe extern "C" fn() -> u64;
#[repr(C)]
union NodeValue {
    string: *mut c_char,
    list: *mut NodeList,
    number: i64,
    bytes: *mut ByteArray,
}
#[repr(C)]
struct ByteArray {
    data: *mut u8,
    size: usize,
}
#[repr(C)]
struct Node {
    value: NodeValue,
    format: c_int,
}
#[repr(C)]
struct NodeList {
    count: c_int,
    values: *mut Node,
    keys: *mut *mut c_char,
}

#[derive(Clone)]
pub struct Shutdown(std::sync::Arc<ShutdownInner>);
struct ShutdownInner {
    update: std::sync::Mutex<Option<(std::path::PathBuf, std::time::Instant)>>,
    requested: std::sync::atomic::AtomicBool,
    target: std::sync::Mutex<Option<(usize, unsafe extern "C" fn(Handle))>>,
}
impl Shutdown {
    pub fn request_update(&self, ready: std::path::PathBuf) {
        if let Ok(mut pending) = self.0.update.lock() {
            *pending = Some((ready, std::time::Instant::now()));
            drop(pending);
            self.request();
        }
    }
    pub fn request(&self) {
        self.0
            .requested
            .store(true, std::sync::atomic::Ordering::Release);
        self.wake();
    }
    fn wake(&self) {
        if let Ok(target) = self.0.target.lock()
            && let Some((handle, wake)) = *target
        {
            unsafe { wake(handle as Handle) }
        }
    }
}
pub struct Mpv {
    shutdown: Shutdown,
    handle: Handle,
    library: windows::Library,
    destroy: Destroy,
    init: Init,
    option: Set,
    set: Set,
    command: Command,
    command_async: CommandAsync,
    watch: RefCell<Option<crate::text_import::Watch>>,
    seeks: RefCell<cineplayer_core::seek::Queue>,
    get: Get,
    free: Free,
    wait: Wait,
    error: Error,
    name: Name,
    registry: Option<Box<crate::mvc::Registry>>,
}

fn c(s: &str) -> Result<CString, String> {
    CString::new(s).map_err(|_| "Texto con NUL no permitido".into())
}

impl Mpv {
    pub fn shutdown_signal(&self) -> Shutdown {
        self.shutdown.clone()
    }
    pub fn shutdown_requested(&self) -> bool {
        let signal = &self.shutdown.0;
        if !signal.requested.load(std::sync::atomic::Ordering::Acquire) {
            return false;
        }
        // Validate once after returning from modal dialogs. Both popup and
        // main loop must see a valid shutdown until the player exits.
        if let Ok(mut pending) = signal.update.lock()
            && let Some((path, start)) = pending.take()
            && (start.elapsed() >= std::time::Duration::from_secs(58) || !path.is_file())
        {
            signal
                .requested
                .store(false, std::sync::atomic::Ordering::Release);
            return false;
        }
        true
    }
    pub fn popup_client(&self) -> Result<PopupClient<'_>, String> {
        type CreateClient = unsafe extern "C" fn(Handle, *const c_char) -> Handle;
        let create: CreateClient =
            unsafe { std::mem::transmute(self.library.symbol(c"mpv_create_client")?) };
        let destroy: Destroy = unsafe { std::mem::transmute(self.library.symbol(c"mpv_destroy")?) };
        let handle = unsafe { create(self.handle, c"enigmax_popup".as_ptr()) };
        if handle.is_null() {
            return Err("No se pudo crear el canal de entrada del menú".into());
        }
        Ok(PopupClient {
            handle,
            destroy,
            parent: self,
        })
    }
    #[cfg(test)]
    pub fn screenshot_pixels(&self) -> Result<(usize, usize, Vec<u8>), String> {
        self.screenshot_pixels_kind("subtitles")
    }
    #[cfg(test)]
    pub fn screenshot_pixels_kind(&self, kind: &str) -> Result<(usize, usize, Vec<u8>), String> {
        self.with_frame(kind, |w, h, stride, raw| {
            (
                w,
                h,
                raw.chunks_exact(stride)
                    .flat_map(|row| row[..w * 4].iter().copied())
                    .collect(),
            )
        })
    }
    pub fn with_frame<T>(
        &self,
        kind: &str,
        read: impl FnOnce(usize, usize, usize, &[u8]) -> T,
    ) -> Result<T, String> {
        let kind = c(kind)?;
        type Execute = unsafe extern "C" fn(Handle, *const *const c_char, *mut Node) -> c_int;
        type Release = unsafe extern "C" fn(*mut Node);
        let call: Execute =
            unsafe { std::mem::transmute(self.library.symbol(c"mpv_command_ret")?) };
        let release: Release =
            unsafe { std::mem::transmute(self.library.symbol(c"mpv_free_node_contents")?) };
        let args = [
            c"screenshot-raw".as_ptr(),
            kind.as_ptr(),
            c"rgba".as_ptr(),
            ptr::null(),
        ];
        let mut output = Node {
            value: NodeValue { number: 0 },
            format: 0,
        };
        let status = unsafe { call(self.handle, args.as_ptr(), &mut output) };
        let result = (|| {
            self.check(status)?;
            if output.format != 8 {
                return Err("Captura sin mapa".into());
            }
            // mpv owns and validates the node graph until free_node_contents below.
            let list = unsafe { output.value.list.as_ref() }.ok_or("Captura vacía")?;
            if !(1..=16).contains(&list.count) || list.keys.is_null() || list.values.is_null() {
                return Err("Mapa de captura inválido".into());
            }
            let mut w = 0;
            let mut h = 0;
            let mut stride = 0;
            let mut data = None;
            for i in 0..list.count as usize {
                let key = unsafe { CStr::from_ptr(*list.keys.add(i)) }.to_bytes();
                let value = unsafe { &*list.values.add(i) };
                if value.format == 4 {
                    let n = unsafe { value.value.number };
                    match key {
                        b"w" => w = n,
                        b"h" => h = n,
                        b"stride" => stride = n,
                        _ => {}
                    }
                } else if key == b"data" && value.format == 9 {
                    data = unsafe { value.value.bytes.as_ref() };
                }
            }
            let data = data.ok_or("Faltan píxeles")?;
            if !(1..=8192).contains(&w)
                || !(1..=8192).contains(&h)
                || stride < w * 4
                || stride > 131072
                || data.data.is_null()
                || data.size != (stride * h) as usize
                || data.size > 256 * 1024 * 1024
            {
                return Err("Tamaño de captura inválido".into());
            }
            let raw = unsafe { std::slice::from_raw_parts(data.data, data.size) };
            Ok(read(w as usize, h as usize, stride as usize, raw))
        })();
        unsafe { release(&mut output) };
        result
    }
    pub fn new(path: &Path) -> Result<Self, String> {
        let library = windows::Library::load(path)?;
        // SAFETY: names and signatures match the libmpv client.h ABI; library stays alive.
        unsafe {
            let create: Create = std::mem::transmute(library.symbol(c"mpv_create")?);
            let destroy: Destroy = std::mem::transmute(library.symbol(c"mpv_terminate_destroy")?);
            let init: Init = std::mem::transmute(library.symbol(c"mpv_initialize")?);
            let option: Set = std::mem::transmute(library.symbol(c"mpv_set_option_string")?);
            let set: Set = std::mem::transmute(library.symbol(c"mpv_set_property_string")?);
            let command: Command = std::mem::transmute(library.symbol(c"mpv_command")?);
            let command_async: CommandAsync =
                std::mem::transmute(library.symbol(c"mpv_command_async")?);
            let get: Get = std::mem::transmute(library.symbol(c"mpv_get_property_string")?);
            let free: Free = std::mem::transmute(library.symbol(c"mpv_free")?);
            let wait: Wait = std::mem::transmute(library.symbol(c"mpv_wait_event")?);
            let error: Error = std::mem::transmute(library.symbol(c"mpv_error_string")?);
            let name: Name = std::mem::transmute(library.symbol(c"mpv_client_name")?);
            let version: Version = std::mem::transmute(library.symbol(c"mpv_client_api_version")?);
            if version() >> 16 != 2 {
                return Err("Versión de API libmpv incompatible: se requiere 2.x".into());
            }
            let wake: unsafe extern "C" fn(Handle) =
                std::mem::transmute(library.symbol(c"mpv_wakeup")?);
            let handle = create();
            if handle.is_null() {
                return Err("No se pudo crear libmpv".into());
            }
            Ok(Self {
                shutdown: Shutdown(std::sync::Arc::new(ShutdownInner {
                    requested: std::sync::atomic::AtomicBool::new(false),
                    update: Default::default(),
                    target: std::sync::Mutex::new(Some((handle as usize, wake))),
                })),
                handle,
                library,
                destroy,
                init,
                option,
                set,
                command,
                command_async,
                watch: RefCell::default(),
                seeks: RefCell::default(),
                get,
                free,
                wait,
                error,
                name,
                registry: None,
            })
        }
    }
    fn check(&self, code: c_int) -> Result<(), String> {
        if code >= 0 {
            Ok(())
        } else {
            // SAFETY: mpv returns a static NUL-terminated error message.
            Err(unsafe { CStr::from_ptr((self.error)(code)) }
                .to_string_lossy()
                .into_owned())
        }
    }
    pub fn option(&self, key: &str, value: &str) -> Result<(), String> {
        let (k, v) = (c(key)?, c(value)?);
        self.check(unsafe { (self.option)(self.handle, k.as_ptr(), v.as_ptr()) })
            .map_err(|e| format!("Opción {key}: {e}"))
    }
    pub fn init(&self) -> Result<(), String> {
        self.check(unsafe { (self.init)(self.handle) })
    }
    pub fn observe_string(&self, key: &str, id: u64) -> Result<(), String> {
        type Observe = unsafe extern "C" fn(Handle, u64, *const c_char, c_int) -> c_int;
        let f: Observe =
            unsafe { std::mem::transmute(self.library.symbol(c"mpv_observe_property")?) };
        let key = c(key)?;
        self.check(unsafe { f(self.handle, id, key.as_ptr(), 1) })
    }
    pub fn register_mvc(&mut self, registry: Box<crate::mvc::Registry>) -> Result<(), String> {
        type Register = unsafe extern "C" fn(
            Handle,
            *const c_char,
            *mut c_void,
            crate::mvc::OpenCallback,
        ) -> c_int;
        let register: Register =
            unsafe { std::mem::transmute(self.library.symbol(c"mpv_stream_cb_add_ro")?) };
        if self.registry.is_some() {
            return Err("Los protocolos ya están registrados".into());
        }
        self.registry = Some(registry);
        let registry = self.registry.as_ref().unwrap();
        self.check(unsafe {
            register(
                self.handle,
                c"cine-mvc".as_ptr(),
                (&**registry as *const crate::mvc::Registry)
                    .cast_mut()
                    .cast(),
                crate::mvc::open,
            )
        })?;
        self.check(unsafe {
            register(
                self.handle,
                c"cine-disc".as_ptr(),
                (&**registry as *const crate::mvc::Registry)
                    .cast_mut()
                    .cast(),
                crate::mvc::open,
            )
        })?;
        Ok(())
    }
    pub fn mvc(&self) -> Result<&crate::mvc::Registry, String> {
        self.registry
            .as_deref()
            .ok_or_else(|| "Protocolo MVC no registrado".into())
    }
    pub fn set(&self, key: &str, value: &str) -> Result<(), String> {
        let (k, v) = (c(key)?, c(value)?);
        self.check(unsafe { (self.set)(self.handle, k.as_ptr(), v.as_ptr()) })
            .map_err(|e| format!("{key}: {e}"))
    }
    pub fn command(&self, args: &[&str]) -> Result<(), String> {
        let strings = args
            .iter()
            .enumerate()
            .map(|(i, s)| {
                if i == 1 && args.first() == Some(&"show-text") {
                    c(&crate::i18n::tr(s))
                } else {
                    c(s)
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut pointers = strings.iter().map(|s| s.as_ptr()).collect::<Vec<_>>();
        pointers.push(ptr::null());
        self.check(unsafe { (self.command)(self.handle, pointers.as_ptr()) })
            .map_err(|e| format!("Comando {}: {e}", args.first().copied().unwrap_or("vacío")))
    }
    pub fn get(&self, key: &str) -> Option<String> {
        let key = c(key).ok()?;
        let p = unsafe { (self.get)(self.handle, key.as_ptr()) };
        if p.is_null() {
            return None;
        }
        let result = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
        unsafe { (self.free)(p.cast()) };
        Some(result)
    }
    pub fn command_async(&self, args: &[&str], cookie: u64) -> Result<(), String> {
        let strings = args
            .iter()
            .enumerate()
            .map(|(i, s)| {
                if i == 1 && args.first() == Some(&"show-text") {
                    c(&crate::i18n::tr(s))
                } else {
                    c(s)
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut pointers = strings.iter().map(|s| s.as_ptr()).collect::<Vec<_>>();
        pointers.push(ptr::null());
        self.check(unsafe { (self.command_async)(self.handle, cookie, pointers.as_ptr()) })
    }
    pub fn reset_seeks(&self) {
        self.seeks.borrow_mut().clear();
    }
    fn can_seek(&self) -> bool {
        self.get("idle-active").as_deref() == Some("no")
            && self.get("seekable").as_deref() == Some("yes")
    }
    fn submit_seek(&self, id: u64, request: cineplayer_core::seek::Request) -> Result<(), String> {
        if !self.can_seek() {
            self.reset_seeks();
            return Ok(());
        }
        let mut seconds = request.seconds;
        if request.absolute {
            let end = self
                .get("duration")
                .and_then(|s| s.parse::<f64>().ok())
                .filter(|v| v.is_finite() && *v > 0.0);
            seconds = seconds.max(0.0);
            if let Some(end) = end {
                seconds = seconds.min((end - 0.05).max(0.0));
            }
        }
        if let Err(e) = self.command_async(
            &[
                "seek",
                &seconds.to_string(),
                if request.absolute {
                    "absolute+exact"
                } else {
                    "relative+exact"
                },
            ],
            id,
        ) {
            self.reset_seeks();
            return Err(format!("No se pudo solicitar la búsqueda: {e}"));
        }
        Ok(())
    }
    pub fn seek(&self, seconds: f64, absolute: bool) -> Result<(), String> {
        if !seconds.is_finite() {
            return Err("Posición de búsqueda no válida".into());
        }
        if !self.can_seek() {
            return Ok(());
        }
        let next = self
            .seeks
            .borrow_mut()
            .push(cineplayer_core::seek::Request { seconds, absolute });
        if let Some((id, request)) = next {
            self.submit_seek(id, request)?;
        }
        Ok(())
    }
    pub fn seek_reply(&self, id: u64) -> Result<(), String> {
        let next = self.seeks.borrow_mut().complete(id);
        if let Some((id, request)) = next {
            self.submit_seek(id, request)?;
        }
        Ok(())
    }
    pub fn command_named(&self, name: &str, args: &[(&str, String)]) -> Result<(), String> {
        type Execute = unsafe extern "C" fn(Handle, *const Node, *mut Node) -> c_int;
        type Release = unsafe extern "C" fn(*mut Node);
        let call: Execute =
            unsafe { std::mem::transmute(self.library.symbol(c"mpv_command_node")?) };
        let release: Release =
            unsafe { std::mem::transmute(self.library.symbol(c"mpv_free_node_contents")?) };
        let mut pairs = vec![(c("name")?, c(name)?)];
        for (k, v) in args {
            pairs.push((c(k)?, c(v)?));
        }
        let mut keys = pairs
            .iter()
            .map(|(k, _)| k.as_ptr().cast_mut())
            .collect::<Vec<_>>();
        let mut values = pairs
            .iter()
            .map(|(_, v)| Node {
                value: NodeValue {
                    string: v.as_ptr().cast_mut(),
                },
                format: 1,
            })
            .collect::<Vec<_>>();
        let mut list = NodeList {
            count: values.len() as i32,
            values: values.as_mut_ptr(),
            keys: keys.as_mut_ptr(),
        };
        let input = Node {
            value: NodeValue { list: &mut list },
            format: 8,
        };
        let mut output = Node {
            value: NodeValue { number: 0 },
            format: 0,
        };
        // client.h: storage above remains live for this synchronous call; only
        // the result is allocated by mpv and must be released with its API.
        let result = unsafe { call(self.handle, &input, &mut output) };
        unsafe { release(&mut output) };
        self.check(result)
            .map_err(|e| format!("Comando {name}: {e}"))
    }
    pub fn name(&self) -> String {
        unsafe { CStr::from_ptr((self.name)(self.handle)) }
            .to_string_lossy()
            .into_owned()
    }
    /// user-data's string conversion is JSON, including quotes around strings.
    pub fn user_data(&self, key: &str) -> Option<String> {
        let raw = self.get(key)?;
        Some(serde_json::from_str::<String>(&raw).unwrap_or(raw))
    }
    pub fn watching_srt(&self) -> bool {
        self.watch
            .borrow()
            .as_ref()
            .is_some_and(|watch| watch.matches(self))
    }
    pub fn toggle_srt(&self, imports: &crate::text_import::Imports) -> Result<(), String> {
        if self
            .watch
            .borrow_mut()
            .take()
            .is_some_and(|watch| watch.matches(self))
        {
            return Ok(());
        }
        if let Some(path) = self.get("current-tracks/sub/external-filename")
            && imports.original(&path) == path
            && path.to_ascii_lowercase().ends_with(".srt")
            && !path.contains("://")
            && Path::new(&path).is_absolute()
            && let Some(sid) = self.get("sid").filter(|s| s.parse::<u32>().is_ok())
        {
            self.watch
                .replace(Some(crate::text_import::Watch::start(path, sid)?));
        }
        Ok(())
    }
    /// The event is borrowed from libmpv and valid only until the next wait call.
    pub fn wait(&mut self, timeout: f64) -> &Event {
        let mut timeout = timeout;
        if let Some(mut watch) = self.watch.get_mut().take()
            && watch.poll(self)
        {
            *self.watch.get_mut() = Some(watch);
            if !(0.0..=0.25).contains(&timeout) {
                timeout = 0.25;
            }
        }
        let event = unsafe { &*(self.wait)(self.handle, timeout) };
        if matches!(event.id, 1 | 6 | 7) {
            self.watch.get_mut().take();
        }
        event
    }
}

pub struct PopupClient<'a> {
    handle: Handle,
    destroy: Destroy,
    parent: &'a Mpv,
}
impl PopupClient<'_> {
    pub fn name(&self) -> String {
        unsafe { CStr::from_ptr((self.parent.name)(self.handle)) }
            .to_string_lossy()
            .into_owned()
    }
    pub fn next(&mut self) -> Result<Option<Vec<String>>, String> {
        let event = unsafe { &*(self.parent.wait)(self.handle, 0.25) };
        if event.id == 1 {
            return Err("El reproductor se está cerrando".into());
        }
        if matches!(event.id, 6..=8) {
            return Err("El archivo del menú ha cambiado".into());
        }
        if event.id != 16 || event.data.is_null() {
            return Ok(None);
        }
        let data = unsafe { &*event.data.cast::<ClientMessage>() };
        if !(1..=8).contains(&data.count) || data.args.is_null() {
            return Ok(None);
        }
        let mut result = Vec::new();
        for i in 0..data.count as usize {
            let value = unsafe { *data.args.add(i) };
            if value.is_null() {
                return Ok(None);
            }
            let text = unsafe { CStr::from_ptr(value) }.to_string_lossy();
            if text.len() > 2048 {
                return Ok(None);
            }
            result.push(text.into_owned());
        }
        Ok(Some(result))
    }
}
impl Drop for PopupClient<'_> {
    fn drop(&mut self) {
        unsafe { (self.destroy)(self.handle) };
    }
}

impl Drop for Mpv {
    fn drop(&mut self) {
        // Serialize wakeup against teardown: updater requests never touch a freed handle.
        if let Ok(mut target) = self.shutdown.0.target.lock() {
            *target = None;
        }
        // All client resources are released before unloading the DLL.
        unsafe { (self.destroy)(self.handle) };
        let _ = &self.library;
    }
}
