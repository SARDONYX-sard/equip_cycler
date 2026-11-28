fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    
    let mut res = winresource::WindowsResource::new();
    res.set("FileDescription", "Equipment Cycle Hotkeys SKSE plugin");
    res.set("ProductName", "EquipCycler");
    res.set("OriginalFilename", "equip_cycler.dll");
    res.set("FileVersion", env!("CARGO_PKG_VERSION"));
    if let Err(e) = res.compile() {
        println!("cargo:warning=cannot embed version resource: {e}");
    }

    let version = std::process::Command::new("git")
        .args(["describe", "--always", "--dirty", "--tags"])
        .output()
        .map(|o| String::from_utf8(o.stdout).unwrap_or_default())
        .unwrap_or_else(|_| "unknown".into());
    println!("cargo:rustc-env=LIBSKYRIM_PLUGIN_VC_VERSION={}", version.trim());
}
