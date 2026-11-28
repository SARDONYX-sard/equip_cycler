//! Own Dear ImGui context drawn from the DXGI present call (port of the C++
//! `RenderHook` / `ui::Init`).

use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::{sync::Mutex, time::Instant};

use ech_core::{
    equipset::Equipset,
    gear::{Gear, GearCategory, GearSlot},
};
use ech_imgui::EditorHost;
use imgui::{BackendFlags, ConfigFlags};
use libskyrim::{
    re::Renderer,
    relocation::RelocationID,
    rex::{DXGI_SWAP_CHAIN_DESC, com_call, succeeded},
    skse_error, skse_message,
};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    UI::WindowsAndMessaging::GetClientRect,
};

use crate::{gear, hooks::write_thunk_call, paths, state};

struct RenderState {
    imgui: imgui::Context,
    renderer: ech_dx11::Renderer,
    hwnd: HWND,
    last_frame: Instant,
    mouse_pos: [f32; 2],
}

// Only touched from the render (main) thread.
unsafe impl Send for RenderState {}

static RENDER: Mutex<Option<RenderState>> = Mutex::new(None);
static INITIALIZED: AtomicBool = AtomicBool::new(false);
static PRESENT_ORIGINAL: AtomicUsize = AtomicUsize::new(0);

pub fn is_initialized() -> bool {
    INITIALIZED.load(Ordering::Acquire)
}

/// Hooks the present call. Rendering starts once [`init`] succeeded.
pub fn install() {
    let base = RelocationID::new(75461, 77246).address();
    if base != 0 {
        write_thunk_call(
            "DXGIPresent",
            base + 0x9,
            present_thunk as *const () as usize,
            &PRESENT_ORIGINAL,
        );
    }
}

/// Creates the ImGui context on the game's D3D11 device. Call after the
/// renderer exists (SKSE `kInputLoaded`).
pub fn init() -> Result<(), String> {
    let renderer = unsafe { Renderer::get_singleton().as_ref() }.ok_or("cannot get renderer")?;
    let swap_chain = renderer.main_window().swap_chain;
    if swap_chain.is_null() {
        return Err("cannot get swap chain".into());
    }
    let mut desc: DXGI_SWAP_CHAIN_DESC = unsafe { core::mem::zeroed() };
    let hr = com_call!(swap_chain, GetDesc: fn(*mut DXGI_SWAP_CHAIN_DESC) -> i32; &mut desc);
    if !succeeded(hr) {
        return Err(format!("cannot get swap chain description: {hr:#X}"));
    }

    let (font_file, font_size, color_style, language) = {
        let st = state::lock();
        (
            st.settings.menu_font_file.clone(),
            st.settings.menu_font_size,
            st.settings.menu_color_style.clone(),
            st.texts.language.clone(),
        )
    };

    let mut imgui = imgui::Context::create();
    let _ = std::fs::create_dir_all(
        std::path::Path::new(paths::IMGUI_INI_PATH).parent().unwrap_or(std::path::Path::new(".")),
    );
    imgui.set_ini_filename(Some(std::path::PathBuf::from(paths::IMGUI_INI_PATH)));
    imgui.set_platform_name(Some("equip_cycler-win32".to_owned()));
    {
        let io = imgui.io_mut();
        io.config_windows_move_from_title_bar_only = true;
        io.config_flags |= ConfigFlags::NAV_ENABLE_KEYBOARD | ConfigFlags::NAV_ENABLE_GAMEPAD;
        io.backend_flags |= BackendFlags::HAS_GAMEPAD;
    }
    match ech_imgui::style::load_font(&mut imgui, &font_file, font_size, &language) {
        Some(path) => skse_message!("font loaded: {path}"),
        None if !font_file.is_empty() => {
            skse_error!("cannot read font '{font_file}', using the default font")
        }
        None => {}
    }
    ech_imgui::style::apply_color_style(&mut imgui, &color_style);

    let dx11 =
        unsafe { ech_dx11::Renderer::new(&mut imgui, renderer.device(), renderer.context())? };
    *RENDER.lock().unwrap_or_else(|e| e.into_inner()) = Some(RenderState {
        imgui,
        renderer: dx11,
        hwnd: desc.output_window,
        last_frame: Instant::now(),
        mouse_pos: [0.0; 2],
    });
    INITIALIZED.store(true, Ordering::Release);
    skse_message!("UI initialized");
    Ok(())
}

pub struct GameHost;

impl EditorHost for GameHost {
    fn equipped(&mut self) -> Option<Equipset> {
        gear::equipped_equipset()
    }

    fn gear_name(&mut self, gear: &Gear) -> Option<String> {
        gear::gear_name(gear)
    }

    fn candidates(&mut self, slot: GearSlot) -> Vec<(Gear, GearCategory)> {
        gear::candidates(slot)
    }

    fn languages(&mut self) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(paths::TRANSLATION_DIR) else {
            return Vec::new();
        };
        let mut langs: Vec<String> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("json")))
            .filter_map(|p| p.file_stem().and_then(|s| s.to_str()).map(str::to_ascii_lowercase))
            .collect();
        langs.sort();
        langs
    }
}

extern "C" fn present_thunk(p1: u32) {
    let original = PRESENT_ORIGINAL.load(Ordering::Acquire);
    unsafe { core::mem::transmute::<usize, extern "C" fn(u32)>(original)(p1) };
    if !is_initialized() {
        return;
    }

    let mut st = state::lock();
    if !st.own_editor_open() {
        return;
    }
    let mut guard = RENDER.lock().unwrap_or_else(|e| e.into_inner());
    let Some(rs) = guard.as_mut() else {
        return;
    };

    let now = Instant::now();
    let delta = now.duration_since(rs.last_frame).as_secs_f32().max(1.0e-6);
    rs.last_frame = now;
    let mut rect: RECT = unsafe { core::mem::zeroed() };
    unsafe { GetClientRect(rs.hwnd, &mut rect) };

    let input = core::mem::take(&mut st.ui_input);
    {
        let io = rs.imgui.io_mut();
        io.display_size = [(rect.right - rect.left) as f32, (rect.bottom - rect.top) as f32];
        io.delta_time = delta;
        io.mouse_draw_cursor = true;
        if input.reset {
            let raw = io as *mut imgui::Io as *mut imgui::sys::ImGuiIO;
            unsafe {
                imgui::sys::ImGuiIO_ClearInputKeys(raw);
                imgui::sys::ImGuiIO_ClearInputCharacters(raw);
            }
            rs.mouse_pos = [io.display_size[0] / 2.0, io.display_size[1] / 2.0];
        }
        ech_imgui::input::move_mouse(io, &mut rs.mouse_pos, input.mouse_delta);
        for (code, down) in input.keys {
            ech_imgui::input::feed_key(io, code, down);
        }
        for c in input.chars {
            if !c.is_control() {
                io.add_input_character(c);
            }
        }
    }

    let ui = rs.imgui.new_frame();
    let st = &mut *st;
    if let Some(editor) = st.editor.as_mut() {
        editor.draw_window(&ech_imgui::RsGui(ui), &st.texts, &mut GameHost);
    }
    st.apply_editor_settings();
    let draw_data = rs.imgui.render();
    if let Err(e) = rs.renderer.render(draw_data) {
        skse_error!("ImGui DX11 render failed: {e}");
    }
    if st.editor.as_ref().is_some_and(|e| !e.is_open()) {
        st.close_editor();
    }
}
