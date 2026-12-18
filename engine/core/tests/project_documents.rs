use hezhou_core::{Project, RenderableComponent, Scene};
use serde_json::{json, Value};
use std::{fs, path::Path};

fn read(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

#[test]
fn save_as_never_replaces_existing_directory_or_standalone() {
    let tmp = tempfile::tempdir().unwrap();
    let mut scene = Scene::new();
    scene.create_cube();
    let original = Project::create_with_scene("A".into(), tmp.path().into(), Some(&scene)).unwrap();
    let file = original.get_path().join("project.json");
    let old = fs::read(&file).unwrap();
    assert_eq!(read(&file)["entities"].as_array().unwrap().len(), 1);
    assert!(Project::create_new("A".into(), tmp.path().into()).is_err());
    assert!(Project::create_new("B".into(), file.clone()).is_err());
    assert!(Project::create_new("../unsafe".into(), tmp.path().into()).is_err());
    assert_eq!(fs::read(&file).unwrap(), old);
    let dir = tmp.path().join("Unrelated");
    fs::create_dir(&dir).unwrap();
    assert!(Project::create_new("Unrelated".into(), tmp.path().into()).is_err());
    assert_eq!(dir.read_dir().unwrap().count(), 0);
}

#[test]
fn legacy_project_updates_the_configured_scene_and_preserves_extensions() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let scenes = root.join("assets/scenes");
    fs::create_dir_all(&scenes).unwrap();
    let mut scene = Scene::new();
    let cube = scene.create_cube();
    let mut doc: Value = serde_json::from_str(&Project::snapshot_to_json(&scene).unwrap()).unwrap();
    doc["name"] = json!("UserProject");
    doc["extension"] = json!({"future": 1});
    doc["entities"][0]["components"]["custom"] = json!("kept");
    let file = root.join("project.json");
    let entry = scenes.join("level.scene");
    fs::write(&file, doc.to_string()).unwrap();
    doc["name"] = json!("Level");
    doc["modified_at"] = json!("2020-01-01T00:00:00Z");
    doc["entities"][0]["name"] = json!("Stale");
    fs::write(&entry, doc.to_string()).unwrap();
    let build = root.join("build.settings.json");
    fs::write(&build, r#"{"start_scene":"scenes/level.scene"}"#).unwrap();
    let mut project = Project::load(root.into()).unwrap();
    assert_eq!(project.active_scene_path().unwrap(), entry);
    assert_ne!(project.get_entity(cube.id).unwrap().name, "Stale");
    scene.set_entity_name(cube, "Edited".into());
    let renderable = scene
        .world
        .get_component_mut::<RenderableComponent>(cube)
        .unwrap();
    renderable.texture_path = Some("textures/leaf.png".into());
    renderable.cast_shadow = false;
    renderable.receive_shadow = false;
    project.sync_from_scene(&scene);
    project.save().unwrap();
    for path in [&file, &entry] {
        let saved = read(path);
        assert_eq!(saved["extension"]["future"], 1);
        assert_eq!(saved["entities"][0]["components"]["custom"], "kept");
        assert_eq!(saved["entities"][0]["name"], "Edited");
    }
    assert_eq!(read(&file)["active_scene"], "scenes/level.scene");
    assert_eq!(read(&entry)["name"], "Level");
    assert!(read(&entry).get("active_scene").is_none());
    let mut exported = Scene::new();
    Project::restore_from_json(&fs::read_to_string(&entry).unwrap(), &mut exported).unwrap();
    let renderable = exported
        .world
        .get_component_ref::<RenderableComponent>(cube)
        .unwrap();
    assert_eq!(
        renderable.texture_path.as_deref(),
        Some("textures/leaf.png")
    );
    assert!(!renderable.cast_shadow && !renderable.receive_shadow);
    fs::write(&build, r#"{"start_scene":"scenes/other.scene"}"#).unwrap();
    let reloaded = Project::load(root.into()).unwrap();
    assert_eq!(reloaded.active_scene_path().unwrap(), entry);
    assert_eq!(reloaded.get_entity(cube.id).unwrap().name, "Edited");
}

#[test]
fn edited_scene_and_undo_keep_their_own_path_when_basenames_are_equal() {
    let tmp = tempfile::tempdir().unwrap();
    let mut scene = Scene::new();
    let cube = scene.create_cube();
    let mut project =
        Project::create_with_scene("A".into(), tmp.path().into(), Some(&scene)).unwrap();
    let first = project.active_scene_path().unwrap();
    let old = fs::read(&first).unwrap();
    let snapshot = project.editing_snapshot(&scene).unwrap();
    let other = project.get_path().join("assets/other/main.scene");
    project.select_scene_file(&other).unwrap();
    scene.set_entity_name(cube, "Other".into());
    project.sync_from_scene(&scene);
    project.save().unwrap();
    assert_eq!(fs::read(&first).unwrap(), old);
    assert_eq!(read(&other)["entities"][0]["name"], "Other");
    let opened = Project::load(project.get_path().to_owned()).unwrap();
    assert_eq!(opened.active_scene_path().unwrap(), other);
    project
        .restore_editing_snapshot(&snapshot, &mut scene)
        .unwrap();
    assert_eq!(project.active_scene_path().unwrap(), first);
    assert_ne!(scene.get_entity_name(cube).unwrap(), "Other");
}

#[test]
fn validation_and_failed_staging_leave_project_and_other_files_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let mut project = Project::create_new("A".into(), tmp.path().into()).unwrap();
    let root = project.get_path().clone();
    let file = root.join("project.json");
    let before = fs::read(&file).unwrap();
    for path in [
        "other.scene",
        "assets/../other.scene",
        "assets/icons/check.svg",
    ] {
        assert!(project.select_scene_file(&root.join(path)).is_err());
    }
    let bad = root.join("assets/broken.scene");
    fs::write(&bad, b"invalid").unwrap();
    project.select_scene_file(&bad).unwrap();
    assert!(project.save().is_err());
    assert_eq!(fs::read(&bad).unwrap(), b"invalid");
    assert_eq!(fs::read(&file).unwrap(), before);
    let mut doc = read(&file);
    doc["active_scene"] = json!("../external.scene");
    fs::write(&file, doc.to_string()).unwrap();
    assert!(Project::load(root).is_err());
}

#[cfg(unix)]
#[test]
fn symlink_replacement_cannot_redirect_a_save_outside_assets() {
    let tmp = tempfile::tempdir().unwrap();
    let mut project = Project::create_new("A".into(), tmp.path().into()).unwrap();
    let first = project.active_scene_path().unwrap();
    let dest = tmp.path().join("external.scene");
    fs::rename(&first, &dest).unwrap();
    let before = fs::read(&dest).unwrap();
    std::os::unix::fs::symlink(&dest, &first).unwrap();
    assert!(project.save().is_err());
    assert_eq!(fs::read(&dest).unwrap(), before);
}

#[test]
fn migration_reads_newer_scene_and_rejects_external_changes_after_load() {
    let tmp = tempfile::tempdir().unwrap();
    let mut scene = Scene::new();
    let id = scene.create_cube();
    let project = Project::create_with_scene("A".into(), tmp.path().into(), Some(&scene)).unwrap();
    let file = project.get_path().join("project.json");
    let entry = project.active_scene_path().unwrap();
    let mut doc = read(&file);
    doc.as_object_mut().unwrap().remove("active_scene");
    doc["modified_at"] = json!("2020-01-01T00:00:00Z");
    fs::write(&file, doc.to_string()).unwrap();
    let mut level = read(&entry);
    level["entities"][0]["name"] = json!("newer");
    fs::write(&entry, level.to_string()).unwrap();
    let mut opened = Project::load(project.get_path().to_owned()).unwrap();
    assert_eq!(opened.get_entity(id.id).unwrap().name, "newer");
    level["entities"][0]["name"] = json!("external");
    fs::write(&entry, level.to_string()).unwrap();
    assert!(opened.save().is_err());
    assert_eq!(read(&entry), level);
    assert_eq!(read(&file), doc);
}

#[test]
fn saving_another_scene_preserves_the_original_standalone_snapshot() {
    let tmp = tempfile::tempdir().unwrap();
    let original = tmp.path().join("standalone.project.json");
    let mut scene = Scene::new();
    let cube = scene.create_cube();
    let mut project =
        Project::create_with_scene("A".into(), original.clone(), Some(&scene)).unwrap();
    assert_eq!(project.editing_document_path().unwrap(), original);
    let before = fs::read(&original).unwrap();
    let undo = project.editing_snapshot(&scene).unwrap();
    for extension in ["scene", "hzscene", "hezhou"] {
        let destination = tmp
            .path()
            .join(format!("assets/scenes/Untitled.{extension}"));
        project.select_scene_file(&destination).unwrap();
        scene.set_entity_name(cube, extension.into());
        project.sync_from_scene(&scene);
        project.save().unwrap();
        assert_eq!(project.editing_document_path().unwrap(), destination);
        assert_eq!(read(&destination)["entities"][0]["name"], extension);
        assert_eq!(fs::read(&original).unwrap(), before);
    }
    project.restore_editing_snapshot(&undo, &mut scene).unwrap();
    assert_eq!(project.editing_document_path().unwrap(), original);
    assert_ne!(scene.get_entity_name(cube).unwrap(), "hezhou");
}
