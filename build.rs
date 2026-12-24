fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/icon.png");
    println!("cargo:rerun-if-changed=assets/app.manifest");
    let mut res = tauri_winres::WindowsResource::new();
    res.set_icon("assets/icon.ico")
        .set("ProductName", "NkShawa")
        .set("FileDescription", "NkShawa · Ripple")
        .set_manifest_file("assets/app.manifest");
    res.compile().unwrap();
    slint_build::compile("ui/app.slint").unwrap();
}
