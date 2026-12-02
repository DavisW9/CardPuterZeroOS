// The shared library's soname on Linux, so a Debian package or an app's
// own copy names its major: libgh0st_app.so.1.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        println!("cargo:rustc-cdylib-link-arg=-Wl,-soname,libgh0st_app.so.1");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
