//! Embeds the application and tray icons in the Windows executables.
fn main() {
    println!("cargo:rerun-if-changed=assets/app");
    embed_resource::compile("assets/app/app.rc", embed_resource::NONE)
        .manifest_optional()
        .expect("Cannot embed the application icons");
}
