//! Windows: Icon und Versionsangaben in `rui.exe` einbetten. Das Icon
//! erscheint im Explorer, in der Taskleiste und an Dateien, die mit Rui
//! verknüpft sind (`rui.exe,0`).

fn main() {
    println!("cargo:rerun-if-changed=../packaging/icons/rui.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../packaging/icons/rui.ico")
            .set("ProductName", "Rui")
            .set("FileDescription", "Rui")
            .set("CompanyName", "Jonas Gaiching")
            .set("LegalCopyright", "MIT License");
        if let Err(e) = res.compile() {
            panic!("Windows-Ressourcen: {e}");
        }
    }
}
