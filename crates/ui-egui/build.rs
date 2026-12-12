//! Embeds the translation catalogs as `$OUT_DIR/craft_i18n.rs` with craft-i18n-build: the app's own catalogs in
//! `locales/<locale>/materialcraft.tsv` always, merged with a craft-i18n checkout's when `CRAFT_I18N_DIR` names one
//! (a relative path is taken from the package directory). Also embeds the Georgian interface face from craft-fonts as
//! `$OUT_DIR/craft_fonts.rs` when `CRAFT_FONTS_DIR` names a checkout (an empty table without; `CRAFT_FONTS_REQUIRED=1`
//! makes the face mandatory, as in releases).

#[path = "build_i18n_dir.rs"]
mod i18n_dir;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=build_i18n_dir.rs");
    println!("cargo::rerun-if-env-changed=CRAFT_FONTS_DIR");
    println!("cargo::rerun-if-env-changed=CRAFT_FONTS_REQUIRED");
    if let Err(error) = craft_fonts_build::Embed::new().scripts(&["Geor"]).write("craft_fonts.rs") {
        println!("cargo::error={error}");
    }
    let mut catalogs = craft_i18n_build::Catalogs::new("materialcraft").app_dir("locales");
    if let Some(dir) = i18n_dir::checkout_dir(std::env::var_os("CRAFT_I18N_DIR")) {
        catalogs = catalogs.dir(dir);
    }
    if let Err(error) = catalogs.write("craft_i18n.rs") {
        println!("cargo::error={error}");
    }
}
