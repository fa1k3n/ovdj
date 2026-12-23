fn main() {
    println!("cargo:rerun-if-changed=../packaging/windows/puckspin.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|o| o == "windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("../packaging/windows/puckspin.ico").set("ProductName", "OV DJ").set("FileDescription", "OV DJ");
        r.compile().expect("the icon in the program");
    }
}
