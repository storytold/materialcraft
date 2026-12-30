use super::{
    constant::{SELF_DEPENDENCY, SELF_DEPENDENCY_UID, UPDATER_VERSION},
    sbs_writer::SbsWriter,
};
use crate::Result;
use materialcraft_core::Package;
use std::collections::BTreeMap;

/// Both project formats keep the first saved version, including imported SBS schema revisions.
pub fn output_format_version(imported: Option<&str>) -> &str {
    imported.filter(|version| !version.trim().is_empty()).unwrap_or(UPDATER_VERSION)
}

pub fn write_sbs(pkg: &Package) -> Result<Vec<u8>> {
    let format_version = output_format_version(pkg.format_version.as_deref());
    let mut writer = SbsWriter { last_uid: SELF_DEPENDENCY_UID, external_packages: BTreeMap::new() };

    let mut content = String::new();
    if !pkg.description.is_empty() {
        use std::fmt::Write as _;
        let _ = write!(content, "<desc v=\"{}\"/>", super::xml::xml_escape(&pkg.description));
    }
    super::port_metadata::write_entries(&mut content, &pkg.metadata, &mut writer);
    content.push_str("<content>");
    super::group_layout::write(&mut content, pkg, &mut writer, SELF_DEPENDENCY_UID)?;
    content.push_str("</content>");

    let dependencies = std::iter::once((SELF_DEPENDENCY, SELF_DEPENDENCY_UID)).chain(writer.external_packages.iter().map(|(file, uid)| (file.as_str(), *uid)));
    Ok(craft_sbs::write_package(&pkg.name, format_version, UPDATER_VERSION, dependencies, &content))
}
