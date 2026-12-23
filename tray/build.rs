fn main() {
    println!("cargo:rerun-if-changed=../packaging/windows/ovdj.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|o| o == "windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("../packaging/windows/ovdj.ico").set("ProductName", ovdj_names::ENGINE).set("FileDescription", ovdj_names::ENGINE);
        r.compile().expect("the icon in the program");
    }
}
