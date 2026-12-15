fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/icon-32.rgba");

    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "TokForge");
        res.set(
            "FileDescription",
            "TokForge — Native Rust Desktop Client for TikTok Web",
        );
        res.set("OriginalFilename", "tokforge.exe");
        res.set(
            "LegalCopyright",
            "MIT License — TokForge Contributors",
        );
        if let Err(err) = res.compile() {
            panic!("Failed to compile Windows PE icon resources: {err}");
        }
    }
}
