fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").map(|value| value == "windows").unwrap_or(false) {
        let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "1.0.3".to_owned());
        let binary_version = format!("{version}.0");
        let mut resource = winres::WindowsResource::new();
        resource.set("FileVersion", &binary_version);
        resource.set("ProductVersion", &binary_version);
        resource.set("CompanyName", "its-xths");
        resource.set("FileDescription", "Java Executor for Notepad++");
        resource.set("ProductName", "Java Executor");
        resource.set("LegalCopyright", "Copyright (c) 2026 its-xths");
        resource.compile().expect("Windows resource compilation failed");
    }
}
