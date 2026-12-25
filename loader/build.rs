fn main() {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let def_path = std::path::Path::new(&manifest_dir).join("exports.def");
    println!("cargo:rerun-if-changed={}", def_path.display());
    let prefix = if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        "/DEF:"
    } else {
        ""
    };
    println!("cargo:rustc-cdylib-link-arg={prefix}{}", def_path.display());
}
