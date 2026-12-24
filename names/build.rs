//! Reads the names out of `clients/ovcp-web/names.js`, the one place they are written (#254).
fn main() {
    let file = "../clients/ovcp-web/names.js";
    println!("cargo:rerun-if-changed={file}");
    let text = std::fs::read_to_string(file).expect(file);
    for (js, env) in [("PRODUCT", "OVDJ_PRODUCT"), ("LONG_NAME", "OVDJ_LONG_NAME"), ("PROTOCOL", "OVDJ_PROTOCOL")] {
        let start = format!("const {js} = '");
        let name = text.lines().find_map(|l| l.strip_prefix(&start)?.strip_suffix("';")).unwrap_or_else(|| panic!("no {js} in {file}"));
        println!("cargo:rustc-env={env}={name}");
    }
}
