# EquipCycler

Rust port of [Equipment Cycle Hotkeys](https://github.com/panic-sell/equipment-cycle-hotkeys)
for Skyrim SE / AE, built on
[CommonLib-SkyrimLib](https://github.com/SARDONYX-forks/CommonLib-SkyrimLib) (pure Rust).

Bind equipsets (left/right hand, ammo, voice) to hotkeys and cycle through them.

## Differences from the C++ version

- **Presets instead of per-save data.** Hotkeys (key bindings and equipsets) are JSON files in
  `SKSE/Plugins/EquipCycler/presets/`, shared by every save. Nothing is written to the SKSE
  co-save. Saves made with the C++ version are read once and exported as a preset
  (`Imported from save.json`).
- **Key combos.** Up to 4 keys pressed together, pressed once, double- or triple-tapped
  (`{"keys": ["DpadUp"], "taps": 2}`). Holding a hotkey still goes back to its first equipset.
  Combos can be recorded by pressing them in the editor (gamepad included).
- **Translations.** `SKSE/Plugins/EquipCycler/translations/<language>.json`, picked from the
  game's language. A Windows font is used automatically for CJK text.
- **SKSE Menu Framework.** When installed, the editor is a section of its menu instead of a
  separate window (`ui_backend` in `EquipCycler.json`).
- **Migration.** On first start `EquipCycler.json` is created from the C++
  `EquipmentCycleHotkeys.json` when present, and C++ profiles
  (`EquipmentCycleHotkeys/*.json`) are imported as presets.

## Install

Requires [SKSE](https://skse.silverlock.org/) and
[Address Library](https://www.nexusmods.com/skyrimspecialedition/mods/32444).
[SKSE Menu Framework](https://www.nexusmods.com/skyrimspecialedition/mods/120352) is optional.

```text
SKSE/Plugins/equip_cycler.dll
SKSE/Plugins/equip_cycler.pdb                 # optional, for crash loggers
SKSE/Plugins/EquipCycler.json                 # settings, created on first start (comments allowed)
SKSE/Plugins/EquipCycler/translations/*.json
SKSE/Plugins/EquipCycler/presets/*.json       # created in game
```

Default editor toggle: `Shift + \`.

## Crates

| Crate                         | Contents                                                                 |
| ----------------------------- | ------------------------------------------------------------------------ |
| `crates/ech_core`             | Game-independent logic: key combos, gesture detection, presets, settings |
| `crates/ech_imgui`            | The editor, drawn through a `Gui` trait (own ImGui or Menu Framework)    |
| `crates/ech_dx11`             | Dear ImGui Direct3D 11 renderer                                          |
| `crates/skse_menu_framework`  | SKSE Menu Framework bindings, generated from `SKSEMenuFramework.h`       |
| `crates/smf_bindgen`          | The generator of those bindings                                          |
| `crates/equip_cycler`         | The SKSE plugin                                                          |

## Build

```sh
cargo xtask build --release   # -> build/SKSE/Plugins/ (build/ = the mod folder, Data/ layout)
cargo xtask build --no-menu-framework
cargo xtask test
cargo xtask gen-smf           # after updating SKSEMenuFramework.h
```

## License

[GPL-3.0-or-later](./LICENSE). Original Equipment Cycle Hotkeys: [MIT](./LICENSES/LICENSE).
