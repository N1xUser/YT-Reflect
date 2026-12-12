fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/yt-reflect.ico");
        winres::WindowsResource::new()
            .set_icon("assets/yt-reflect.ico")
            .set("ProductName", "Youtube Reflect")
            .set("FileDescription", "Youtube Reflect")
            .set("ProductVersion", "1.0.0-beta.1")
            .set("FileVersion", "1.0.0.0")
            .compile()
            .expect("compile Windows app icon");
    }
}
