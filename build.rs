//! Ikon dan keterangan versi untuk `coretan.exe`. Di sistem lain nggak ngapa-ngapain.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=packaging/coretan.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("packaging/coretan.ico")
        .set("ProductName", "Coretan")
        .set("FileDescription", "Coretan")
        .set("LegalCopyright", "MIT License")
        .compile()
        .expect("ikon untuk coretan.exe");
}
