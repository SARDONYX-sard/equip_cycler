//! The widget set the editor needs, over two Dear ImGui instances:
//!
//! - [`RsGui`]: this plugin's own context (imgui-rs, Dear ImGui 1.89),
//! - `SmfGui` (feature `menu-framework`): SKSE Menu Framework's context,
//!   through the functions its DLL exports.
//!
//! Both call the cimgui C API, so one macro implements both; only the few
//! signatures that differ between ImGui versions are passed in.

use std::ffi::CString;

/// Immediate-mode widgets with explicit begin/end pairs (call `end_*` only
/// when the matching `begin_*` returned true, except `end_window`).
pub trait Gui {
    fn display_size(&self) -> [f32; 2];
    /// Always pair with [`Gui::end_window`].
    fn begin_window(
        &self,
        title: &str,
        open: &mut bool,
        pos: [f32; 2],
        size: [f32; 2],
        min_size: [f32; 2],
    ) -> bool;
    fn end_window(&self);
    /// Always pair with [`Gui::end_child`].
    fn begin_child(&self, id: &str, size: [f32; 2], border: bool) -> bool;
    fn end_child(&self);

    fn text(&self, s: &str);
    fn text_colored(&self, color: [f32; 4], s: &str);
    fn text_disabled(&self, s: &str) {
        self.text_colored([0.6, 0.6, 0.6, 1.0], s);
    }
    fn separator(&self);
    fn same_line(&self);
    /// Same line without spacing.
    fn same_line_tight(&self);
    fn dummy(&self, size: [f32; 2]);

    /// `width` 0 = fit the label.
    fn button(&self, label: &str, width: f32) -> bool;
    fn arrow_button(&self, id: &str, up: bool) -> bool;
    /// A button without frame padding (fits in a table row).
    fn small_button(&self, label: &str) -> bool;
    fn checkbox(&self, label: &str, value: &mut bool) -> bool;
    /// `format` is a printf format such as `"%.2f s"`.
    fn slider_f32(&self, label: &str, value: &mut f32, min: f32, max: f32, format: &str) -> bool;

    /// Pair with [`Gui::end_tab_bar`] when it returns true.
    fn begin_tab_bar(&self, id: &str) -> bool;
    fn end_tab_bar(&self);
    /// Pair with [`Gui::end_tab_item`] when it returns true.
    fn begin_tab_item(&self, label: &str) -> bool;
    fn end_tab_item(&self);
    fn radio(&self, label: &str, active: bool) -> bool;
    /// Single-line text input (up to 255 bytes).
    fn input_text(&self, id: &str, hint: &str, value: &mut String) -> bool;

    fn begin_combo(&self, id: &str, preview: &str, large: bool) -> bool;
    fn end_combo(&self);
    fn selectable(&self, label: &str, selected: bool) -> bool;
    fn set_item_default_focus(&self);

    /// A table with a horizontal border between rows.
    fn begin_table(&self, id: &str, columns: usize) -> bool;
    fn table_setup_column(&self, label: &str, fixed_width: bool);
    fn table_headers_row(&self);
    fn table_next_row(&self);
    fn table_set_column(&self, index: usize);
    fn end_table(&self);

    fn push_id(&self, id: usize);
    fn pop_id(&self);
    fn push_transparent_buttons(&self);
    fn pop_style_color(&self);
    fn push_cell_padding(&self, padding: [f32; 2]);
    /// Smaller frame padding and item spacing (2 style vars: pop with
    /// `pop_style_vars(2)`).
    fn push_compact(&self, frame_padding: [f32; 2], item_spacing: [f32; 2]);
    fn pop_style_vars(&self, count: usize);
    fn pop_style_var(&self);
    fn begin_disabled(&self, disabled: bool);
    fn end_disabled(&self);

    fn open_popup(&self, id: &str);
    fn begin_popup(&self, id: &str) -> bool;
    fn close_current_popup(&self);
    fn end_popup(&self);

    fn is_item_hovered(&self) -> bool;
    fn tooltip(&self, s: &str);

    fn content_avail(&self) -> [f32; 2];
    fn set_next_item_width(&self, width: f32);
    fn text_line_height(&self) -> f32;
    fn text_width(&self, s: &str) -> f32;
}

pub(crate) fn cs(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

/// Copies `value` into a NUL-terminated input buffer.
pub(crate) fn input_buffer(value: &str) -> [u8; 256] {
    let mut buf = [0u8; 256];
    let mut len = value.len().min(255);
    while !value.is_char_boundary(len) {
        len -= 1;
    }
    buf[..len].copy_from_slice(&value.as_bytes()[..len]);
    buf
}

/// Reads an input buffer back.
pub(crate) fn from_input_buffer(buf: &[u8]) -> String {
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).into_owned()
}

/// Implements [`Gui`] for `$ty` over the cimgui functions of `$sys`.
/// `begin_child_impl(sys, id, size, border) -> bool` and
/// `begin_tooltip_impl(sys)` absorb the version differences.
macro_rules! impl_gui {
    ($ty:ty, $sys:path, begin_child = $begin_child:expr, begin_tooltip = $begin_tooltip:expr) => {
        #[allow(unused_unsafe)]
        impl $crate::gui::Gui for $ty {
            fn display_size(&self) -> [f32; 2] {
                use $sys as sys;
                let vp = unsafe { sys::igGetMainViewport().as_ref() };
                vp.map_or([1920.0, 1080.0], |v| [v.Size.x, v.Size.y])
            }

            fn begin_window(
                &self,
                title: &str,
                open: &mut bool,
                pos: [f32; 2],
                size: [f32; 2],
                min: [f32; 2],
            ) -> bool {
                use $sys as sys;
                let title = $crate::gui::cs(title);
                unsafe {
                    sys::igSetNextWindowPos(
                        sys::ImVec2 { x: pos[0], y: pos[1] },
                        sys::ImGuiCond_FirstUseEver as _,
                        sys::ImVec2 { x: 0.0, y: 0.0 },
                    );
                    sys::igSetNextWindowSize(
                        sys::ImVec2 { x: size[0], y: size[1] },
                        sys::ImGuiCond_FirstUseEver as _,
                    );
                    sys::igSetNextWindowSizeConstraints(
                        sys::ImVec2 { x: min[0], y: min[1] },
                        sys::ImVec2 { x: f32::MAX, y: f32::MAX },
                        None,
                        core::ptr::null_mut(),
                    );
                    sys::igBegin(title.as_ptr(), open, sys::ImGuiWindowFlags_NoCollapse as _)
                }
            }

            fn end_window(&self) {
                use $sys as sys;
                unsafe { sys::igEnd() }
            }

            fn begin_child(&self, id: &str, size: [f32; 2], border: bool) -> bool {
                let id = $crate::gui::cs(id);
                let f = $begin_child;
                unsafe { f(id.as_ptr(), size, border) }
            }

            fn end_child(&self) {
                use $sys as sys;
                unsafe { sys::igEndChild() }
            }

            fn text(&self, s: &str) {
                use $sys as sys;
                let s = $crate::gui::cs(s);
                unsafe { sys::igTextUnformatted(s.as_ptr(), core::ptr::null()) }
            }

            fn text_colored(&self, c: [f32; 4], s: &str) {
                use $sys as sys;
                unsafe {
                    sys::igPushStyleColor_Vec4(
                        sys::ImGuiCol_Text as _,
                        sys::ImVec4 { x: c[0], y: c[1], z: c[2], w: c[3] },
                    )
                };
                self.text(s);
                unsafe { sys::igPopStyleColor(1) };
            }

            fn separator(&self) {
                use $sys as sys;
                unsafe { sys::igSeparator() }
            }

            fn same_line(&self) {
                use $sys as sys;
                unsafe { sys::igSameLine(0.0, -1.0) }
            }

            fn same_line_tight(&self) {
                use $sys as sys;
                unsafe { sys::igSameLine(0.0, 0.0) }
            }

            fn dummy(&self, size: [f32; 2]) {
                use $sys as sys;
                unsafe { sys::igDummy(sys::ImVec2 { x: size[0], y: size[1] }) }
            }

            fn button(&self, label: &str, width: f32) -> bool {
                use $sys as sys;
                let label = $crate::gui::cs(label);
                unsafe { sys::igButton(label.as_ptr(), sys::ImVec2 { x: width, y: 0.0 }) }
            }

            fn arrow_button(&self, id: &str, up: bool) -> bool {
                use $sys as sys;
                let id = $crate::gui::cs(id);
                let dir = if up { sys::ImGuiDir_Up } else { sys::ImGuiDir_Down };
                unsafe { sys::igArrowButton(id.as_ptr(), dir as _) }
            }

            fn small_button(&self, label: &str) -> bool {
                use $sys as sys;
                let label = $crate::gui::cs(label);
                unsafe { sys::igSmallButton(label.as_ptr()) }
            }

            fn checkbox(&self, label: &str, value: &mut bool) -> bool {
                use $sys as sys;
                let label = $crate::gui::cs(label);
                unsafe { sys::igCheckbox(label.as_ptr(), value) }
            }

            fn slider_f32(
                &self,
                label: &str,
                value: &mut f32,
                min: f32,
                max: f32,
                format: &str,
            ) -> bool {
                use $sys as sys;
                let label = $crate::gui::cs(label);
                let format = $crate::gui::cs(format);
                unsafe { sys::igSliderFloat(label.as_ptr(), value, min, max, format.as_ptr(), 0) }
            }

            fn begin_tab_bar(&self, id: &str) -> bool {
                use $sys as sys;
                let id = $crate::gui::cs(id);
                unsafe { sys::igBeginTabBar(id.as_ptr(), 0) }
            }

            fn end_tab_bar(&self) {
                use $sys as sys;
                unsafe { sys::igEndTabBar() }
            }

            fn begin_tab_item(&self, label: &str) -> bool {
                use $sys as sys;
                let label = $crate::gui::cs(label);
                unsafe { sys::igBeginTabItem(label.as_ptr(), core::ptr::null_mut(), 0) }
            }

            fn end_tab_item(&self) {
                use $sys as sys;
                unsafe { sys::igEndTabItem() }
            }

            fn radio(&self, label: &str, active: bool) -> bool {
                use $sys as sys;
                let label = $crate::gui::cs(label);
                unsafe { sys::igRadioButton_Bool(label.as_ptr(), active) }
            }

            fn input_text(&self, id: &str, hint: &str, value: &mut String) -> bool {
                use $sys as sys;
                let id = $crate::gui::cs(id);
                let hint = $crate::gui::cs(hint);
                let mut buf = $crate::gui::input_buffer(value);
                let changed = unsafe {
                    sys::igInputTextWithHint(
                        id.as_ptr(),
                        hint.as_ptr(),
                        buf.as_mut_ptr().cast(),
                        buf.len(),
                        0,
                        None,
                        core::ptr::null_mut(),
                    )
                };
                if changed {
                    *value = $crate::gui::from_input_buffer(&buf);
                }
                changed
            }

            fn begin_combo(&self, id: &str, preview: &str, large: bool) -> bool {
                use $sys as sys;
                let id = $crate::gui::cs(id);
                let preview = $crate::gui::cs(preview);
                let mut flags = sys::ImGuiComboFlags_NoArrowButton;
                if large {
                    flags |= sys::ImGuiComboFlags_HeightLarge;
                }
                unsafe { sys::igBeginCombo(id.as_ptr(), preview.as_ptr(), flags as _) }
            }

            fn end_combo(&self) {
                use $sys as sys;
                unsafe { sys::igEndCombo() }
            }

            fn selectable(&self, label: &str, selected: bool) -> bool {
                use $sys as sys;
                let label = $crate::gui::cs(label);
                unsafe {
                    sys::igSelectable_Bool(
                        label.as_ptr(),
                        selected,
                        0,
                        sys::ImVec2 { x: 0.0, y: 0.0 },
                    )
                }
            }

            fn set_item_default_focus(&self) {
                use $sys as sys;
                unsafe { sys::igSetItemDefaultFocus() }
            }

            fn begin_table(&self, id: &str, columns: usize) -> bool {
                use $sys as sys;
                let id = $crate::gui::cs(id);
                let flags = sys::ImGuiTableFlags_NoPadOuterX | sys::ImGuiTableFlags_BordersInnerH;
                unsafe {
                    sys::igBeginTable(
                        id.as_ptr(),
                        columns as _,
                        flags as _,
                        sys::ImVec2 { x: 0.0, y: 0.0 },
                        0.0,
                    )
                }
            }

            fn table_setup_column(&self, label: &str, fixed: bool) {
                use $sys as sys;
                let label = $crate::gui::cs(label);
                let flags = if fixed { sys::ImGuiTableColumnFlags_WidthFixed } else { 0 };
                unsafe { sys::igTableSetupColumn(label.as_ptr(), flags as _, 0.0, 0) }
            }

            fn table_headers_row(&self) {
                use $sys as sys;
                unsafe { sys::igTableHeadersRow() }
            }

            fn table_next_row(&self) {
                use $sys as sys;
                unsafe { sys::igTableNextRow(0, 0.0) }
            }

            fn table_set_column(&self, index: usize) {
                use $sys as sys;
                unsafe {
                    sys::igTableSetColumnIndex(index as _);
                }
            }

            fn end_table(&self) {
                use $sys as sys;
                unsafe { sys::igEndTable() }
            }

            fn push_id(&self, id: usize) {
                use $sys as sys;
                unsafe { sys::igPushID_Int(id as _) }
            }

            fn pop_id(&self) {
                use $sys as sys;
                unsafe { sys::igPopID() }
            }

            fn push_transparent_buttons(&self) {
                use $sys as sys;
                unsafe {
                    sys::igPushStyleColor_Vec4(
                        sys::ImGuiCol_Button as _,
                        sys::ImVec4 { x: 0.0, y: 0.0, z: 0.0, w: 0.0 },
                    )
                }
            }

            fn pop_style_color(&self) {
                use $sys as sys;
                unsafe { sys::igPopStyleColor(1) }
            }

            fn push_cell_padding(&self, p: [f32; 2]) {
                use $sys as sys;
                unsafe {
                    sys::igPushStyleVar_Vec2(
                        sys::ImGuiStyleVar_CellPadding as _,
                        sys::ImVec2 { x: p[0], y: p[1] },
                    )
                }
            }

            fn push_compact(&self, fp: [f32; 2], sp: [f32; 2]) {
                use $sys as sys;
                unsafe {
                    sys::igPushStyleVar_Vec2(
                        sys::ImGuiStyleVar_FramePadding as _,
                        sys::ImVec2 { x: fp[0], y: fp[1] },
                    );
                    sys::igPushStyleVar_Vec2(
                        sys::ImGuiStyleVar_ItemSpacing as _,
                        sys::ImVec2 { x: sp[0], y: sp[1] },
                    );
                }
            }

            fn pop_style_vars(&self, count: usize) {
                use $sys as sys;
                unsafe { sys::igPopStyleVar(count as _) }
            }

            fn pop_style_var(&self) {
                use $sys as sys;
                unsafe { sys::igPopStyleVar(1) }
            }

            fn begin_disabled(&self, disabled: bool) {
                use $sys as sys;
                unsafe { sys::igBeginDisabled(disabled) }
            }

            fn end_disabled(&self) {
                use $sys as sys;
                unsafe { sys::igEndDisabled() }
            }

            fn open_popup(&self, id: &str) {
                use $sys as sys;
                let id = $crate::gui::cs(id);
                unsafe { sys::igOpenPopup_Str(id.as_ptr(), 0) }
            }

            fn begin_popup(&self, id: &str) -> bool {
                use $sys as sys;
                let id = $crate::gui::cs(id);
                unsafe { sys::igBeginPopup(id.as_ptr(), 0) }
            }

            fn close_current_popup(&self) {
                use $sys as sys;
                unsafe { sys::igCloseCurrentPopup() }
            }

            fn end_popup(&self) {
                use $sys as sys;
                unsafe { sys::igEndPopup() }
            }

            fn is_item_hovered(&self) -> bool {
                use $sys as sys;
                unsafe { sys::igIsItemHovered(0) }
            }

            fn tooltip(&self, s: &str) {
                use $sys as sys;
                let f = $begin_tooltip;
                if unsafe { f() } {
                    self.text(s);
                    unsafe { sys::igEndTooltip() };
                }
            }

            fn content_avail(&self) -> [f32; 2] {
                use $sys as sys;
                let mut v = sys::ImVec2 { x: 0.0, y: 0.0 };
                unsafe { sys::igGetContentRegionAvail(&mut v) };
                [v.x, v.y]
            }

            fn set_next_item_width(&self, w: f32) {
                use $sys as sys;
                unsafe { sys::igSetNextItemWidth(w) }
            }

            fn text_line_height(&self) -> f32 {
                use $sys as sys;
                unsafe { sys::igGetTextLineHeight() }
            }

            fn text_width(&self, s: &str) -> f32 {
                use $sys as sys;
                let s = $crate::gui::cs(s);
                let mut v = sys::ImVec2 { x: 0.0, y: 0.0 };
                unsafe { sys::igCalcTextSize(&mut v, s.as_ptr(), core::ptr::null(), false, -1.0) };
                v.x
            }
        }
    };
}

/// The plugin's own ImGui context (valid between `new_frame` and `render`).
pub struct RsGui<'ui>(pub &'ui imgui::Ui);

impl_gui!(
    RsGui<'_>,
    imgui::sys,
    begin_child = |id: *const core::ffi::c_char, size: [f32; 2], border: bool| unsafe {
        imgui::sys::igBeginChild_Str(id, imgui::sys::ImVec2 { x: size[0], y: size[1] }, border, 0)
    },
    begin_tooltip = || unsafe {
        imgui::sys::igBeginTooltip();
        true
    }
);

/// SKSE Menu Framework's ImGui context (valid inside its render callbacks).
#[cfg(feature = "menu-framework")]
pub struct SmfGui;

#[cfg(feature = "menu-framework")]
impl_gui!(
    SmfGui,
    skse_menu_framework::sys,
    begin_child = |id: *const core::ffi::c_char, size: [f32; 2], border: bool| unsafe {
        use skse_menu_framework::sys;
        let flags = if border { sys::ImGuiChildFlags_Border } else { 0 };
        sys::igBeginChild_Str(id, sys::ImVec2 { x: size[0], y: size[1] }, flags, 0)
    },
    begin_tooltip = || unsafe { skse_menu_framework::sys::igBeginTooltip() }
);
