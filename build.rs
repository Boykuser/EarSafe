// Встраивает иконку приложения (app.ico) и метаданные в exe.
fn main() {
    println!("cargo:rerun-if-changed=app.ico");
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("app.ico");
        res.set("ProductName", "EarSafe");
        res.set("FileDescription", "EarSafe");
        res.set("LegalCopyright", "EarSafe");
        // Версия в свойствах exe: показываем "1.1" (как в окне «О программе»),
        // хотя semver в Cargo.toml — 1.1.0.
        res.set("FileVersion", "1.1");
        res.set("ProductVersion", "1.1");
        if let Err(e) = res.compile() {
            println!("cargo:warning=winresource: {e}");
        }
    }
}
