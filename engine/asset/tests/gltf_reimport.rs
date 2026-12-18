//! Simulate changing exports of the same source in a DCC application.
#![cfg(feature = "gltf")]

mod common;

use hezhou_asset::{AssetDatabase, AssetId, AssetKind, Cooker, LogicalPath};
use serde_json::json;
use std::{fs, path::Path};

const SOURCE: &str = "assets/paint.gltf";

fn write(root: &Path, names_and_red: &[(&str, f32)]) {
    let materials: Vec<_> = names_and_red
        .iter()
        .map(|&(name, red)| {
            let mut data = json!({"pbrMetallicRoughness": {"baseColorFactor": [red, 0, 0, 1]}});
            if !name.is_empty() {
                data["name"] = name.into();
            }
            data
        })
        .collect();
    let file = json!({"asset":{"version":"2.0"},"materials":materials});
    common::write_project_asset(root, SOURCE, file.to_string().as_bytes());
}

fn import(db: &mut AssetDatabase, items: &[(&str, f32)]) -> Vec<AssetId> {
    write(db.project_root(), items);
    let source = db
        .register_file_asset(&LogicalPath::new(SOURCE).unwrap())
        .unwrap();
    let result = db.import_gltf(source).unwrap();
    (0..items.len())
        .map(|i| {
            let entry = result.sub_asset(AssetKind::Material, i).unwrap();
            let locator = db.locator_of(entry.id).unwrap();
            assert_eq!(locator.to_string(), format!("{SOURCE}#material:{i}"));
            assert_eq!(db.id_of_locator(locator), Some(entry.id));
            entry.id
        })
        .collect()
}

#[test]
fn named_reorders_insertions_and_removals_survive_scan_and_cook() {
    let temp = common::tempdir();
    let mut db = AssetDatabase::open(temp.path()).unwrap();
    let first = import(&mut db, &[("Red", 1.0), ("Blue", 1.0)]);
    assert_eq!(
        import(&mut db, &[("Blue", 1.0), ("Red", 1.0)]),
        [first[1], first[0]]
    );
    let next = import(&mut db, &[("New", 0.5), ("Blue", 1.0), ("Red", 0.9)]);
    assert!(!first.contains(&next[0]));
    assert_eq!(&next[1..], [first[1], first[0]]);
    assert!(db.take_warnings().is_empty());
    let mut db = AssetDatabase::open(temp.path()).unwrap();
    let manifest = Cooker::new(&db).plan(&[first[0]]).unwrap();
    assert_eq!(
        manifest.entry(first[0]).unwrap().locator.to_string(),
        format!("{SOURCE}#material:2")
    );
    assert_eq!(import(&mut db, &[("New", 0.5), ("Blue", 1.0)]), &next[..2]);
    assert!(db.locator_of(first[0]).is_none());
    assert!(Cooker::new(&db).plan(&[first[0]]).is_err());
    assert!(db
        .warnings()
        .iter()
        .any(|w| w.contains("Red") && w.contains(&first[0].to_string())));
    let recreated = import(&mut db, &[("Red", 0.9), ("New", 0.5), ("Blue", 1.0)]);
    assert_ne!(recreated[0], first[0]);
}

#[test]
fn duplicate_names_anonymous_and_renames_only_match_unique_content() {
    let temp = common::tempdir();
    let mut db = AssetDatabase::open(temp.path()).unwrap();
    let first = import(
        &mut db,
        &[
            ("Paint", 0.1),
            ("Paint", 0.2),
            ("", 0.3),
            ("", 0.4),
            ("Old", 0.5),
        ],
    );
    let next = import(
        &mut db,
        &[
            ("", 0.4),
            ("Paint", 0.2),
            ("New", 0.5),
            ("Paint", 0.1),
            ("", 0.3),
        ],
    );
    assert_eq!(next, [first[3], first[1], first[4], first[0], first[2]]);
    assert!(db
        .take_warnings()
        .iter()
        .any(|w| w.contains("Old") && w.contains("New")));
    let changed = import(&mut db, &[("Newer", 0.8)]);
    assert!(!first.contains(&changed[0]));
    assert!(first.iter().all(|id| db.locator_of(*id).is_none()));
}

#[test]
fn ambiguous_removals_retire_affected_ids_instead_of_guessing_a_slot() {
    let temp = common::tempdir();
    let mut db = AssetDatabase::open(temp.path()).unwrap();
    let ambiguous = [("", 0.1), ("", 0.1), ("Same", 0.2), ("Same", 0.2)];
    let first = import(&mut db, &ambiguous);
    assert_eq!(import(&mut db, &ambiguous), first);
    let next = import(&mut db, &[("", 0.1), ("Same", 0.2)]);
    assert!(next.iter().all(|id| !first.contains(id)));
    assert!(first.iter().all(|id| db
        .warnings()
        .iter()
        .any(|w| w.contains(&id.to_string()) && w.contains(SOURCE))));
    let db = AssetDatabase::open(temp.path()).unwrap();
    assert!(first.iter().all(|id| db.locator_of(*id).is_none()));
}

#[test]
fn legacy_meta_without_fingerprints_only_reuses_unique_names() {
    let temp = common::tempdir();
    let mut db = AssetDatabase::open(temp.path()).unwrap();
    let first = import(&mut db, &[("Red", 1.0), ("", 0.9), ("Blue", 0.2)]);
    let path = temp.path().join(format!("{SOURCE}.meta"));
    let mut meta: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    meta.as_object_mut()
        .unwrap()
        .remove("gltf_next_sub_asset_id");
    for sub in meta["sub_assets"].as_object_mut().unwrap().values_mut() {
        sub.as_object_mut().unwrap().remove("content_hash");
    }
    fs::write(&path, meta.to_string()).unwrap();
    let next = import(&mut db, &[("Blue", 0.2), ("", 0.9), ("Red", 1.0)]);
    assert_eq!(next[0], first[2]);
    assert_eq!(next[2], first[0]);
    assert_ne!(next[1], first[1]);
}
