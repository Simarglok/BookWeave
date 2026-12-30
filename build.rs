//! Puts icon, name and version into `bookweave.exe`. It names no publisher.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=icons/BookWeave.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("icons/BookWeave.ico")
        // The version comes from Cargo.toml by itself.
        .set("ProductName", "BookWeave")
        // Windows shows this as the name of the program.
        .set("FileDescription", "BookWeave")
        .compile_for("bookweave")
        .expect("no resources for bookweave.exe");
}
