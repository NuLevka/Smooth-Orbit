//! Gives the program its icon, its manifest and what Explorer says about it.
fn main() {
    println!("cargo:rerun-if-changed=res");
    println!("cargo:rerun-if-changed=res/smooth.ico");
    let mut r = winresource::WindowsResource::new();
    let file_version = (1u64 << 48) | (1u64 << 16);
    r.set_version_info(winresource::VersionInfo::FILEVERSION, file_version)
        .set_version_info(winresource::VersionInfo::PRODUCTVERSION, file_version)
        .set_icon("res/smooth.ico")
        .set_manifest_file("res/smooth.manifest")
        .set("ProductName", "Smooth Orbit")
        .set("FileDescription", "Smooth Orbit")
        .set("FileVersion", "1.0.1.0")
        .set("ProductVersion", "1.0.1")
        .set("LegalCopyright", "Nulevka · Smooth Orbit (GPL-3.0)");
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
}
