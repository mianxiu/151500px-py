fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("Assets/icon.ico");
        res.set("ProductName", "151500PX-Export");
        res.set("FileDescription", "151500PX Photoshop Batch Export Tool");
        if let Err(err) = res.compile() {
            println!("cargo:warning=Failed to embed Windows resource: {err}");
        }
    }
}
