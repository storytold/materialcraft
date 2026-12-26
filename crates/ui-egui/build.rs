//! Embeds contributor credits and translation catalogs for the UI.
//!
//! The translation output is `$OUT_DIR/craft_i18n.rs`, written by craft-i18n-build from the app's own catalogs in
//! `locales/<locale>/materialcraft.tsv` always, merged with a craft-i18n checkout's when `CRAFT_I18N_DIR` names one
//! (a relative path is taken from the package directory).

#[path = "build_i18n_dir.rs"]
mod i18n_dir;

mod build_credits;

/// Opt in to the Graphite font set when the shared fonts checkout supplies it.
/// A build without that checkout uses the suite faces and script fallback chains.
fn graphite_fonts() {
    println!("cargo::rustc-check-cfg=cfg(graphite_fonts)");
    println!("cargo::rerun-if-env-changed=CRAFT_FONTS_DIR");
    let root = std::env::var_os("CRAFT_FONTS_DIR").map_or_else(|| std::path::PathBuf::from("../../craft-fonts"), std::path::PathBuf::from);
    let dir = root.join("graphite");
    println!("cargo::rerun-if-changed={}", dir.display());
    let fonts = ["inter/Inter_400Regular.ttf", "inter/Inter_700Bold.ttf", "dm-mono/DMMono_400Regular.ttf"];
    if let Ok(dir) = dir.canonicalize()
        && fonts.iter().all(|file| dir.join(file).is_file())
    {
        println!("cargo::rustc-env=GRAPHITE_FONTS={}", dir.display());
        println!("cargo::rustc-cfg=graphite_fonts");
    }
}

fn main() {
    graphite_fonts();
    println!("cargo::rerun-if-changed=build_credits.rs");
    if let Err(error) = build_credits::write_embedded_credits() {
        println!("cargo::error=embedding contributor credits: {error}");
    }

    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=build_i18n_dir.rs");
    let mut catalogs = craft_i18n_build::Catalogs::new("materialcraft").app_dir("locales");
    if let Some(dir) = i18n_dir::checkout_dir(std::env::var_os("CRAFT_I18N_DIR")) {
        catalogs = catalogs.dir(dir);
    }

    if let Err(error) = catalogs.write("craft_i18n.rs") {
        println!("cargo::error={error}");
    }
}
