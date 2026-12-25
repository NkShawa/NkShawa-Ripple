fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/icon.png");
    println!("cargo:rerun-if-changed=assets/app.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
    let out_dir = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let icon_out = out_dir.join("icon.ico");
    let manifest_out = out_dir.join("app.manifest");
    std::fs::copy("assets/icon.ico", &icon_out).unwrap();
    std::fs::copy("assets/app.manifest", &manifest_out).unwrap();
    let mut res = tauri_winres::WindowsResource::new();
    res.set_icon(icon_out.to_str().unwrap())
        .set("ProductName", "NkShawa")
        .set("FileDescription", "NkShawa · Ripple")
        .set_manifest_file(manifest_out.to_str().unwrap());
    res.compile().unwrap();
    }
    println!("cargo:rerun-if-changed=locales");
    println!("cargo:rerun-if-changed=assets/flags");
    let mut langs = String::from("&[\n");
    for row in include_str!("locales/languages.tsv").lines() {
        let fields: Vec<_> = row.split('\t').collect();
        assert_eq!(fields.len(), 4);
        let (code, flag, name, english) = (fields[0], fields[1], fields[2], fields[3]);
        for part in [code, flag] {
            assert!(part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
        }
        langs.push_str(&format!(
            r#"Language {{ code:{code:?}, name:{name:?}, english:{english:?},
            dictionary:include_str!(concat!(env!("CARGO_MANIFEST_DIR"),"/locales/{code}.json")),
            flag:include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"),"/assets/flags/{flag}.svg")) }},
            "#
        ));
    }
    langs.push(']');
    let file = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("languages.rs");
    std::fs::write(file, langs).unwrap();
    slint_build::compile("ui/app.slint").unwrap();
}
