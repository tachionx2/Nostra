fn main() {
    println!("cargo:rerun-if-changed=../web");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|o| o == "windows") {
        let mut r = winresource::WindowsResource::new();
        r.set("ProductName", "Nostra").set("FileDescription", "Nostra Server");
        if std::path::Path::new("nostra.ico").exists() {
            r.set_icon("nostra.ico");
        }
        r.compile().expect("risorse di Windows");
    }
}
