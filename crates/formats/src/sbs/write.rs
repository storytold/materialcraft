use super::{
    constant::{PROJECT_VERSION_PI, SBS_SCHEMA, SELF_DEPENDENCY, SELF_DEPENDENCY_UID, UPDATER_VERSION},
    sbs_writer::SbsWriter,
};
use crate::Result;
use materialcraft_core::Package;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// Standalone SBS readers use the first field to select the XML grammar.
pub fn output_versions(pkg: &Package) -> (&str, &str) {
    let (original, updater) = project_versions(pkg);
    (output_format_version(Some(original)), updater)
}

/// The headers embedded in native projects and published materials.
pub fn project_versions(pkg: &Package) -> (&str, &str) {
    match pkg.sbs_version.as_deref() {
        Some(version) => (version, version),
        None => (project_format_version(pkg.format_version.as_deref()), UPDATER_VERSION),
    }
}

pub fn valid_version_override(version: &str) -> bool {
    const MAX_COMPONENT_DIGITS: usize = 9;
    let mut parts = version.split('.');
    let number = |part: &str| (1..=MAX_COMPONENT_DIGITS).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit());

    (0..4).all(|_| parts.next().is_some_and(number)) && parts.next().is_none()
}

/// The first saved release or imported revision, even while an override is active.
pub fn project_format_version(imported: Option<&str>) -> &str {
    imported.filter(|version| !version.trim().is_empty()).unwrap_or(UPDATER_VERSION)
}

pub(super) fn is_release(version: &str) -> bool {
    // Only release characters can be included verbatim in a processing instruction
    let core = version.split(['-', '+']).next().unwrap_or_default();
    let mut parts = core.split('.');
    (0..3).all(|_| parts.next().is_some_and(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit())))
        && parts.next().is_none()
        && version.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'))
}

pub fn output_format_version(imported: Option<&str>) -> &str {
    let original = project_format_version(imported);
    if is_release(original) { SBS_SCHEMA } else { original }
}

/// Keep the first release outside the schema fields without adding a package element.
pub fn project_version_instruction(imported: Option<&str>) -> Option<String> {
    let original = project_format_version(imported);
    is_release(original).then(|| format!("<?{PROJECT_VERSION_PI} {original}?>"))
}

pub fn write_sbs(pkg: &Package) -> Result<Vec<u8>> {
    write_document(pkg, output_versions(pkg), false, craft_sbs::MAX_SBS_BYTES)
}

/// Project files link resource entries but still need the image bytes for inline graph icons.
pub(crate) fn write_linked_sbs(pkg: &Package) -> Result<Vec<u8>> {
    write_document(pkg, output_versions(pkg), true, craft_sbs::MAX_SBS_BYTES)
}

pub(crate) fn write_project_source(pkg: &Package) -> Result<Vec<u8>> {
    write_document(pkg, project_versions(pkg), true, craft_sbs::MAX_SBS_BYTES)
}

pub(crate) fn check_size(bytes: usize, limit: u64) -> Result<()> {
    if bytes as u64 > limit {
        return Err(crate::FormatError::BadPackage(format!("SBS exceeds the {limit}-byte reader limit")));
    }

    Ok(())
}

fn write_document(pkg: &Package, (format_version, updater_version): (&str, &str), linked_resources: bool, limit: u64) -> Result<Vec<u8>> {
    let mut writer = SbsWriter { last_uid: SELF_DEPENDENCY_UID, external_packages: BTreeMap::new(), inline_icons: BTreeMap::new() };

    let mut content = String::new();
    if let Some(version) = &pkg.sbs_version {
        if !valid_version_override(version) {
            return Err(crate::FormatError::BadPackage("Expected four SBS version numbers of up to nine digits each".into()));
        }

        // Keep the original version so clearing the override also works after reopening
        let original = project_format_version(pkg.format_version.as_deref());
        let _ = write!(content, r#"<materialcraftVersionOverride original="{}"/>"#, super::xml::xml_escape(original));
    } else if format_version == SBS_SCHEMA
        && let Some(instruction) = project_version_instruction(pkg.format_version.as_deref())
    {
        content.push_str(&instruction);
    }

    if !pkg.description.is_empty() {
        let _ = write!(content, "<desc v=\"{}\"/>", super::xml::xml_escape(&pkg.description));
    }

    super::port_metadata::write_entries(&mut content, &pkg.metadata, &mut writer);
    content.push_str("<content>");
    super::group_layout::write(&mut content, pkg, &mut writer, SELF_DEPENDENCY_UID, linked_resources)?;
    content.push_str("</content>");

    // Avoid a second document-sized allocation when the body alone is too large
    check_size(content.len(), limit)?;
    let dependencies = std::iter::once((SELF_DEPENDENCY, SELF_DEPENDENCY_UID)).chain(writer.external_packages.iter().map(|(file, uid)| (file.as_str(), *uid)));
    let document = craft_sbs::write_package(&pkg.name, format_version, updater_version, dependencies, &content);
    check_size(document.len(), limit)?;

    Ok(document)
}

#[test]
fn shared_icons_must_fit_with_the_remaining_content_and_envelope() {
    use materialcraft_core::{Graph, Resource, ResourceBytes};

    let mut pkg = Package::new("Shared");
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(16, 16, image::Rgb([30, 60, 90])).write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    let mut resource = Resource::new("shared", "shared.png", ResourceBytes::new(bytes.into_inner()));
    resource.source = "shared.png".into();
    pkg.resources.push(resource);
    pkg.graphs = vec![Graph::new("First"), Graph::new("Second")];
    for graph in &mut pkg.graphs {
        graph.icon = "shared".into();
    }

    for linked in [true, false] {
        let full = write_document(&pkg, output_versions(&pkg), linked, craft_sbs::MAX_SBS_BYTES).unwrap();
        let limit = full.len() as u64;

        let saved = write_document(&pkg, output_versions(&pkg), linked, limit).unwrap();
        let read = super::read_sbs(&saved, "shared.sbs", &|_| Some(pkg.resources[0].bytes.as_slice().to_vec())).unwrap();

        assert!(read.pkg.graphs.iter().all(|g| g.icon == "shared"));
        assert!(write_document(&pkg, output_versions(&pkg), linked, limit - 1).is_err());

        let mut smaller = pkg.clone();
        smaller.graphs[1].icon.clear();

        assert!(write_document(&smaller, output_versions(&smaller), linked, limit - 1).is_ok());
    }
}
