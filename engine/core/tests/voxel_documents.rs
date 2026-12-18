use hezhou_core::{Project, Scene};
use serde_json::{json, Value};

#[test]
fn scene_snapshots_validate_before_replacement_and_keep_edits_sparse() {
    let mut scene = Scene::new();
    let status = scene
        .voxel_command(json!({"op":"create","seed":117}))
        .unwrap();
    assert!(scene
        .voxel_command(json!({"op":"create","seed":1}))
        .is_err());
    let edit = scene
        .voxel_command(json!({"op":"edit","expected_revision":status["revision"],
        "edits":[{"cell":[0,7,-3],"block":7}]}))
        .unwrap();
    let snapshot = Project::snapshot_to_json(&scene).unwrap();
    let mut bad: Value = serde_json::from_str(&snapshot).unwrap();
    assert_eq!(bad["voxel"]["world"]["edits"].as_array().unwrap().len(), 1);
    bad["voxel"]["avatar"]["selected"] = 250.into();
    assert!(Project::restore_from_json(&bad.to_string(), &mut scene).is_err());
    assert_eq!(scene.voxel().unwrap().revision(), edit["revision"]);
    scene.clear();
    assert!(scene.voxel().is_none());
    Project::restore_from_json(&snapshot, &mut scene).unwrap();
    assert_ne!(scene.voxel().unwrap().revision(), edit["revision"]);
    assert_eq!(scene.voxel_world().unwrap().get([0, 7, -3]), 7);
}

#[test]
fn save_during_play_uses_checkpoint_and_detaching_survives_metadata_merge() {
    let root = tempfile::tempdir().unwrap();
    let mut scene = Scene::new();
    let init = scene
        .voxel_command(json!({"op":"create","seed":117}))
        .unwrap();
    let mut p =
        Project::create_with_scene("Sandbox".into(), root.path().to_owned(), Some(&scene)).unwrap();
    let start = scene
        .voxel_command(json!({"op":"begin","expected_revision":init["revision"]}))
        .unwrap();
    scene
        .voxel_command(
            json!({"op":"step","input":{"mine":true},"expected_revision":start["revision"]}),
        )
        .unwrap();
    assert_eq!(scene.voxel_world().unwrap().get([0, 6, -4]), 0);
    p.sync_from_scene(&scene);
    p.save().unwrap();
    let mut p = Project::load(p.get_path().to_owned()).unwrap();
    p.sync_to_scene(&mut scene);
    assert_eq!(scene.voxel_world().unwrap().get([0, 6, -4]), 1);
    scene.set_voxel(None);
    p.sync_from_scene(&scene);
    p.save().unwrap();
    for path in [
        p.get_path().join("project.json"),
        p.active_scene_path().unwrap(),
    ] {
        let saved: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert!(saved.get("voxel").is_none());
    }
}
