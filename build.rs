// Embed the GearHub logo as the exe's icon (Explorer, taskbar, Alt+Tab).
fn main() {
    println!("cargo:rerun-if-changed=logo/gearhub.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("logo/gearhub.ico");
        res.compile().expect("embedding the exe icon");
    }
}
