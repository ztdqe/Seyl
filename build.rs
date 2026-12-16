fn main() {
    println!("cargo:rerun-if-changed=assets/z.ico");
    println!("cargo:rerun-if-changed=assets/update-public-key.hex");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/z.ico");
        res.set("ProductName", "Seyl");
        res.set("FileDescription", "Seyl");
        res.compile().expect("Windows icon resource compilation failed");
    }
}
