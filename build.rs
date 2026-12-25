//! Puts the icon and the details shown in the file's properties into the program.

fn main() {
    println!("cargo:rerun-if-changed=assets/pasty.ico");
    if std::env::var("CARGO_CFG_WINDOWS").is_err() {
        return;
    }
    // Only loaded when first used, so that Pasty stays small while it waits in the tray.
    let is_release = std::env::var("PROFILE").is_ok_and(|profile| profile == "release");
    for library in ["d2d1", "dwrite", "mfplay"].into_iter().filter(|_| is_release) {
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{library}.dll");
    }
    println!("cargo:rustc-link-arg-bins=delayimp.lib");

    let mut res = winresource::WindowsResource::new();
    res.set_language(0x0409) // English
        .set_icon("assets/pasty.ico")
        .set("ProductName", "Pasty")
        .set("FileDescription", "Pasty - clipboard manager")
        .set("Comments", env!("CARGO_PKG_DESCRIPTION"))
        .set("LegalCopyright", "MIT License")
        .set("InternalName", "pasty")
        .set("OriginalFilename", "Pasty.exe");
    res.compile().expect("could not add the icon and file details");
}
