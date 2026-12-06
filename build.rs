fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/logo_256.rgba");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico")
            .set("ProductName", "WarrantyFetch")
            .set("FileDescription", "WarrantyFetch - Dell Warranty Lookup")
            .set("CompanyName", "Don Horrox")
            .set("LegalCopyright", "Copyright (c) 2026 Don Horrox. MIT License.");
        if let Err(e) = res.compile() {
            println!("cargo:warning=Could not embed Windows resources: {e}");
        }
    }
}
