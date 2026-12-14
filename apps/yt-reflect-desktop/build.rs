fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/yt-reflect.ico");
        winres::WindowsResource::new()
            .set_icon("assets/yt-reflect.ico")
            .set("ProductName", "Youtube Reflect")
            .set("FileDescription", "Youtube Reflect")
            .set("ProductVersion", "1.1.5")
            .set("FileVersion", "1.1.5.0")
            .compile()
            .expect("compile Windows app icon");
    }
}
