//! Rust bindings for [SKSE Menu Framework](https://www.nexusmods.com/skyrimspecialedition/mods/120352).
//!
//! - [`sys`]: the ImGui API exported by `SKSEMenuFramework.dll` (cimgui
//!   names such as `igBegin`), generated from `include/SKSEMenuFramework.h`
//!   by `smf_bindgen`. Call these only from a render callback.
//! - this module: the `SKSEMenuFramework::` API (sections, windows, events),
//!   written by hand after the header.
//!
//! Every function resolves its export lazily with `GetProcAddress`, like the
//! C++ header. Check [`is_loaded`] before using anything.
//!
//! Regenerate `sys.rs` after updating the header:
//!
//! ```sh
//! cargo run -p smf_bindgen -- crates/skse_menu_framework/include/SKSEMenuFramework.h crates/skse_menu_framework/src/sys.rs
//! ```

pub mod sys;

use core::ffi::{CStr, c_char, c_void};
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::ffi::CString;

use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};

fn module() -> HMODULE {
    static MODULE: AtomicUsize = AtomicUsize::new(0);
    let m = MODULE.load(Ordering::Acquire);
    if m != 0 {
        return m as HMODULE;
    }
    let name: Vec<u16> = "SKSEMenuFramework".encode_utf16().chain(Some(0)).collect();
    let m = unsafe { GetModuleHandleW(name.as_ptr()) };
    MODULE.store(m as usize, Ordering::Release);
    m
}

/// Whether `SKSEMenuFramework.dll` is loaded in the process.
pub fn is_loaded() -> bool {
    !module().is_null()
}

/// Whether the DLL exports `name`.
pub fn has_export(name: &CStr) -> bool {
    is_loaded() && unsafe { GetProcAddress(module(), name.as_ptr().cast()) }.is_some()
}

/// A lazily resolved export.
pub struct Proc {
    name: &'static CStr,
    addr: AtomicUsize,
}

impl Proc {
    pub const fn new(name: &'static CStr) -> Self {
        Self { name, addr: AtomicUsize::new(0) }
    }

    /// The export's address.
    ///
    /// # Panics
    /// When the DLL is not loaded or does not export the function.
    pub fn get(&self) -> *const () {
        let a = self.addr.load(Ordering::Acquire);
        if a != 0 {
            return a as *const ();
        }
        let f = unsafe { GetProcAddress(module(), self.name.as_ptr().cast()) };
        let Some(f) = f else {
            panic!("SKSEMenuFramework does not export {:?}", self.name);
        };
        self.addr.store(f as usize, Ordering::Release);
        f as *const ()
    }

    /// The export's address, or `None` when unavailable.
    pub fn try_get(&self) -> Option<*const ()> {
        if !is_loaded() {
            return None;
        }
        let a = self.addr.load(Ordering::Acquire);
        if a != 0 {
            return Some(a as *const ());
        }
        let f = unsafe { GetProcAddress(module(), self.name.as_ptr().cast()) }?;
        self.addr.store(f as usize, Ordering::Release);
        Some(f as *const ())
    }
}

macro_rules! export {
    ($name:literal: fn($($arg:ty),*) $(-> $ret:ty)?) => {{
        static PROC: Proc = Proc::new($name);
        PROC.try_get().map(|f| unsafe { core::mem::transmute::<*const (), unsafe extern "C" fn($($arg),*) $(-> $ret)?>(f) })
    }};
}

/// `SKSEMenuFramework::SectionFlags`
pub mod section_flags {
    pub const NONE: u32 = 0;
    pub const HIDDEN: u32 = 1 << 0;
    pub const DISABLED: u32 = 1 << 1;
}

/// `SKSEMenuFramework::Model::EventType`
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventType {
    None = 0,
    OpenMenu = 1,
    CloseMenu = 2,
    BeforeRender = 3,
    AfterRender = 4,
}

/// `SKSEMenuFramework::Model::WindowInterface`, owned by the framework.
#[repr(C)]
pub struct WindowInterface {
    pub is_open: AtomicBool,
    pub block_user_input: AtomicBool,
}

/// `RenderFunction`: draws with [`sys`] inside the framework's frame.
pub type RenderFunction = unsafe extern "system" fn();
/// `InputEventCallback`: receives `RE::InputEvent*`; return true to block it.
pub type InputEventCallback = unsafe extern "system" fn(*mut c_void) -> bool;
pub type HudElementCallback = unsafe extern "system" fn();
pub type EventCallback = unsafe extern "system" fn(EventType);

fn cstring(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

/// `SKSEMenuFramework::Model::Internal::key`: prefix of [`add_section_item`].
static SECTION_KEY: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// `SetSection`: the mod's top-level entry in the framework menu.
pub fn set_section(key: &str) {
    *SECTION_KEY.lock().unwrap_or_else(|e| e.into_inner()) = key.to_owned();
}

/// `AddSectionItem`: adds `<section>/<menu>`. Paths use `/` as separator;
/// escape a literal slash with a backslash.
pub fn add_section_item(menu: &str, render: RenderFunction) {
    let key = SECTION_KEY.lock().unwrap_or_else(|e| e.into_inner()).clone();
    full_path_add_section_item(&format!("{key}/{menu}"), render);
}

/// `FullPathAddSectionItem`
pub fn full_path_add_section_item(path: &str, render: RenderFunction) {
    if let Some(f) = export!(c"AddSectionItem": fn(*const c_char, RenderFunction)) {
        let path = cstring(path);
        unsafe { f(path.as_ptr(), render) };
    }
}

/// `RenameSection`
pub fn rename_section(path: &str, new_name: &str) -> bool {
    export!(c"RenameSection": fn(*const c_char, *const c_char) -> bool)
        .is_some_and(|f| unsafe { f(cstring(path).as_ptr(), cstring(new_name).as_ptr()) })
}

/// `DeleteSection`
pub fn delete_section(path: &str) -> bool {
    export!(c"DeleteSection": fn(*const c_char) -> bool).is_some_and(|f| unsafe { f(cstring(path).as_ptr()) })
}

/// `SetSectionFlags`
pub fn set_section_flags(path: &str, flags: u32, mask: u32) -> bool {
    export!(c"SetSectionFlags": fn(*const c_char, u32, u32) -> bool)
        .is_some_and(|f| unsafe { f(cstring(path).as_ptr(), flags, mask) })
}

/// `GetSectionFlags`
pub fn get_section_flags(path: &str) -> Option<u32> {
    let f = export!(c"GetSectionFlags": fn(*const c_char, *mut u32) -> bool)?;
    let mut out = 0;
    unsafe { f(cstring(path).as_ptr(), &mut out) }.then_some(out)
}

/// `AddWindow`: a free window drawn by `render` while its `is_open` is set.
pub fn add_window(render: RenderFunction, pause_game: bool) -> Option<&'static WindowInterface> {
    let f = export!(c"AddWindow": fn(RenderFunction) -> *mut WindowInterface)?;
    let w = unsafe { f(render).as_ref() }?;
    w.block_user_input.store(pause_game, Ordering::Release);
    Some(w)
}

/// `AddWindowWithView`
pub fn add_window_with_view(render: RenderFunction, view: &str, pause_game: bool) -> Option<&'static WindowInterface> {
    let f = export!(c"AddWindowWithView": fn(RenderFunction, *const c_char) -> *mut WindowInterface)?;
    let w = unsafe { f(render, cstring(view).as_ptr()).as_ref() }?;
    w.block_user_input.store(pause_game, Ordering::Release);
    Some(w)
}

/// `GetMainWindow`: the framework's own menu window.
pub fn main_window() -> Option<&'static WindowInterface> {
    let f = export!(c"GetMainWindow": fn() -> *mut WindowInterface)?;
    unsafe { f().as_ref() }
}

/// `SetHotkeyEnabled`
pub fn set_hotkey_enabled(enabled: bool) {
    if let Some(f) = export!(c"SetHotkeyEnabled": fn(bool)) {
        unsafe { f(enabled) };
    }
}

/// `IsHotkeyEnabled`
pub fn is_hotkey_enabled() -> bool {
    export!(c"IsHotkeyEnabled": fn() -> bool).is_some_and(|f| unsafe { f() })
}

/// `IsAnyBlockingWindowOpened`
pub fn is_any_blocking_window_opened() -> bool {
    export!(c"IsAnyBlockingWindowOpened": fn() -> bool).is_some_and(|f| unsafe { f() })
}

/// `SetWindowsPauseGame`
pub fn set_windows_pause_game(pause: bool) {
    if let Some(f) = export!(c"SetWindowsPauseGame": fn(bool)) {
        unsafe { f(pause) };
    }
}

/// `GetMenuFrameworkVersion`
pub fn version() -> f32 {
    export!(c"GetMenuFrameworkVersion": fn() -> f32).map_or(0.0, |f| unsafe { f() })
}

/// `GetMenuFrameworkAPIVersion`
pub fn api_version() -> u32 {
    export!(c"GetMenuFrameworkAPIVersion": fn() -> u32).map_or(0, |f| unsafe { f() })
}

/// `PushFont`
pub fn push_font(name: &str) {
    if let Some(f) = export!(c"PushFont": fn(*const c_char)) {
        unsafe { f(cstring(name).as_ptr()) };
    }
}

/// `LoadTexture`: returns the texture and fills its size.
pub fn load_texture(path: &str) -> Option<(sys::ImTextureID, sys::ImVec2)> {
    let f = export!(c"LoadTexture": fn(*const c_char, *mut sys::ImVec2) -> sys::ImTextureID)?;
    let mut size = sys::ImVec2::default();
    let tex = unsafe { f(cstring(path).as_ptr(), &mut size) };
    (!tex.is_null()).then_some((tex, size))
}

/// `DisposeTexture`
pub fn dispose_texture(path: &str) {
    if let Some(f) = export!(c"DisposeTexture": fn(*const c_char)) {
        unsafe { f(cstring(path).as_ptr()) };
    }
}

/// A registration that is removed on drop (`Model::Event`, `InputEvent`, `HudElement`).
pub struct Registration {
    id: i64,
    unregister: unsafe extern "C" fn(i64),
}

impl Drop for Registration {
    fn drop(&mut self) {
        unsafe { (self.unregister)(self.id) };
    }
}

/// `AddEvent` (`RegisterEventPriority`).
pub fn add_event(callback: EventCallback, priority: f32) -> Option<Registration> {
    let register = export!(c"RegisterEventPriority": fn(EventCallback, f32) -> i64)?;
    let unregister = export!(c"UnregisterEvent": fn(i64))?;
    Some(Registration { id: unsafe { register(callback, priority) }, unregister })
}

/// `AddInputEvent`. The export really is named `RegisterInpoutEvent`.
pub fn add_input_event(callback: InputEventCallback) -> Option<Registration> {
    let register = export!(c"RegisterInpoutEvent": fn(InputEventCallback) -> i64)?;
    let unregister = export!(c"UnregisterInputEvent": fn(i64))?;
    Some(Registration { id: unsafe { register(callback) }, unregister })
}

/// `AddHudElement`
pub fn add_hud_element(callback: HudElementCallback) -> Option<Registration> {
    let register = export!(c"RegisterHudElement": fn(HudElementCallback) -> i64)?;
    let unregister = export!(c"UnregisterHudElement": fn(i64))?;
    Some(Registration { id: unsafe { register(callback) }, unregister })
}

/// `FontAwesome::PushSolid` / `PushRegular` / `PushBrands` / `Pop`
pub mod font_awesome {
    use super::Proc;

    macro_rules! action {
        ($fn:ident, $name:literal) => {
            pub fn $fn() {
                static PROC: Proc = Proc::new($name);
                if let Some(f) = PROC.try_get() {
                    let f: unsafe extern "C" fn() = unsafe { core::mem::transmute(f) };
                    unsafe { f() };
                }
            }
        };
    }
    action!(push_solid, c"PushSolid");
    action!(push_regular, c"PushRegular");
    action!(push_brands, c"PushBrands");
    action!(pop, c"Pop");
}

/// C-variadic `ImGui::Text(fmt, ...)` on top of `igTextV`.
///
/// # Safety
/// Call inside a framework render callback; `args` must match `fmt`.
pub unsafe extern "C" fn text_fmt(fmt: *const c_char, args: ...) {
    unsafe { sys::igTextV(fmt, args) }
}

/// Draws `s` as-is (`%s`, so `%` in `s` is not interpreted).
///
/// # Safety
/// Call inside a framework render callback.
pub unsafe fn text(s: &str) {
    let s = cstring(s);
    unsafe { text_fmt(c"%s".as_ptr(), s.as_ptr()) };
}
