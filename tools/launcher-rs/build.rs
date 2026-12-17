// Embeds the exe icon and version info (Explorer, shortcuts, taskbar before the window opens).
fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app.ico")
            .set("FileDescription", "Overflow Warning")
            .set("ProductName", "Overflow Warning")
            .set("OriginalFilename", "OverflowWarning.exe")
            .set("LegalCopyright", "Fan-made, non-commercial. Game images and resources (c) AISNO Games.");
        res.compile().expect("resource compile");
    }
}
