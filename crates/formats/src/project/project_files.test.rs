use super::*;
use materialcraft_core::{Graph, GraphInstance, Resource};
use std::sync::Arc;

fn linked_packages() -> Package {
    let mut package = Package::new("Root");
    let mut graph = Graph::new("Root");
    let bytes = ResourceBytes::new(vec![1, 2, 3]);
    for name in ["Third", "First", "Fourth", "Fifth", "Second"] {
        let path = format!("mcraft://{name}.sbs");
        let id = graph.add_node("graph_instance", [0.0; 2]);
        graph.node_mut(id).unwrap().instance = Some(GraphInstance {
            label: String::new(),
            package: path.clone(),
            graph: name.into(),
            inputs: Vec::new(),
            outputs: Vec::new(),
            defaults: Default::default(),
        });
        let mut dependency = Package::new(name);
        let mut source = Graph::new(name);
        for index in 0..24 {
            source.add_node("uniform", [index as f32, 0.0]);
        }
        dependency.graphs.push(source);
        dependency.resources.push(Resource::new("Shared", "sample.bin", bytes.clone()));
        package.dependencies.insert(path, Arc::new(dependency));
    }
    package.graphs.push(graph);
    package
}

#[test]
fn parallel_save_keeps_dependency_paths_and_all_member_bytes() {
    let package = linked_packages();
    for archive in [false, true] {
        let (serial, names) = ProjectFiles::build_with_dependency_paths(&package, "root.sbs", archive, false).unwrap();
        assert_eq!(names.len(), package.dependencies.len());
        for workers in [0, 2, usize::MAX] {
            let (prepared, paths) = ProjectFiles::build_with_workers(&package, "root.sbs", archive, false, workers).unwrap();
            assert_eq!(paths, names);
            assert_eq!(prepared.entry, serial.entry);
            assert_eq!(prepared.files, serial.files);
            assert_eq!(prepared.sidecars, serial.sidecars);
        }
    }
}

#[test]
fn parallel_save_reports_the_first_missing_resource_in_path_order() {
    let mut package = linked_packages();
    for name in ["Second", "First"] {
        let dependency = package.dependencies.get_mut(&format!("mcraft://{name}.sbs")).unwrap();
        Arc::make_mut(dependency).resources.push(Resource::new(name, "missing.bin", ResourceBytes::default()));
    }

    for workers in [1, 4] {
        let Err(error) = ProjectFiles::build_with_workers(&package, "root.sbs", true, false, workers) else { panic!("saved an incomplete dependency") };
        assert!(error.to_string().contains("First"), "{error}");
    }
}

#[test]
fn a_declared_version_reaches_every_sbs_file_without_replacing_an_ordinary_save() {
    let package = linked_packages();
    let version = SbsVersion::parse(SbsVersion::SUGGESTED).unwrap();
    let (ordinary, _) = ProjectFiles::build_with_workers(&package, "root.sbs", false, false, 1).unwrap();
    let (declared, names) = ProjectFiles::build_sbs_declaring(&package, "root.sbs", false, &version, 2).unwrap();

    let written: Vec<_> = declared.files.iter().filter(|(file, _)| file.ends_with(".sbs")).collect();
    assert_eq!(written.len(), names.len() + 1);
    for (file, bytes) in written {
        let text = std::str::from_utf8(bytes.as_slice()).unwrap();
        for field in ["formatVersion", "updaterVersion"] {
            assert!(text.contains(&format!("<{field} v=\"{}\"/>", version.as_str())), "{file}: {field}");
        }

        // An ordinary save beside this one links to its own copies, so neither may overwrite the other's
        assert!(*file == declared.entry || !ordinary.files.contains_key(file), "{file}");
    }
}
