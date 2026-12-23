//! Signalsmith Stretch (MIT), header files in `signalsmith/`, behind the few C functions of `src/wrapper.cpp`.
fn main() {
    println!("cargo::rerun-if-changed=src/wrapper.cpp");
    println!("cargo::rerun-if-changed=signalsmith");
    cc::Build::new()
        .cpp(true)
        .std("c++14")
        .file("src/wrapper.cpp")
        .include("signalsmith")
        .flag_if_supported("/EHsc")
        .define("_USE_MATH_DEFINES", None)
        // also in a debug build: it runs while the music plays
        .opt_level(2)
        .warnings(false)
        .compile("ovdj_signalsmith");
}
