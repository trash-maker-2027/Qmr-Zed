fn main() {
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        // COM looks this entry point up by name. Keep it out of the import library.
        println!("cargo::rerun-if-changed=exports.def");
        println!(
            "cargo::rustc-link-arg-cdylib=/DEF:{}/exports.def",
            env!("CARGO_MANIFEST_DIR")
        );
    }
}
