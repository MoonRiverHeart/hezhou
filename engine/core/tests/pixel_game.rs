use hezhou_core::{pixel::*, Project, ProjectFile, Scene};
use serde_json::json;
fn doc() -> Campaign {
    serde_json::from_str::<ProjectFile>(include_str!(
        "../../templates/pixel-quest/assets/scenes/main.scene"
    ))
    .unwrap()
    .pixel
    .unwrap()
}
#[test]
fn authored_levels_can_be_finished_with_movement_and_jumps() {
    let campaign = doc();
    let segments: Vec<Segment> = serde_json::from_str(include_str!(
        "../../player/tests/fixtures/pixel-replay.json"
    ))
    .unwrap();
    let inputs = replay_inputs(&segments).unwrap();
    assert_eq!(inputs.len(), 800);
    let mut game = Game::new(&campaign, 0);
    for input in inputs {
        game.advance(&campaign, 1. / 60., input);
        assert_eq!(game.deaths, 0);
    }
    assert!(game.won);
    assert_eq!(game.index, 2);
    game.advance(
        &campaign,
        1. / 60.,
        Input {
            restart: true,
            ..Default::default()
        },
    );
    assert!(!game.won);
    assert_eq!(game.index, 0);
}
#[test]
fn painting_history_and_invalid_saves() {
    let mut stage = Stage::new(doc());
    assert!(stage
        .command(&json!({"op":"paint","x":1,"y":10,"tile":"#"}))
        .is_err());
    stage
        .command(&json!({"op":"paint","x":1,"y":3,"tile":"*"}))
        .unwrap();
    for op in [
        "new",
        "copy",
        "move_left",
        "move_right",
        "remove",
        "prev",
        "next",
    ] {
        stage.command(&json!({"op":op})).unwrap();
        stage.data.validate().unwrap();
    }
    let before = stage.data.clone();
    stage.start(false);
    assert!(stage.command(&json!({"op":"remove"})).is_err());
    let mut scene = Scene::new();
    scene.pixel = Some(stage);
    let snapshot = Project::snapshot_to_json(&scene).unwrap();
    let mut bad: serde_json::Value = serde_json::from_str(&snapshot).unwrap();
    bad["pixel"]["levels"][0]["tiles"][3] = json!("bad tiles");
    assert!(Project::restore_from_json(&bad.to_string(), &mut scene).is_err());
    assert!(scene.pixel.as_ref().unwrap().game.is_some());
    scene.clear();
    assert!(scene.pixel.is_none());
    Project::restore_from_json(&snapshot, &mut scene).unwrap();
    assert_eq!(scene.pixel.as_ref().unwrap().data, before);
    assert!(scene.pixel.unwrap().game.is_none());
}

#[test]
fn checkpoint_keeps_gems_and_a_locked_gate_cannot_skip_levels() {
    let data = doc();
    let mut g = Game::new(&data, 0);
    let idle = Input::default();
    g.x = 24.5;
    g.advance(&data, 1. / 60., idle);
    assert!(g.locked > 0);
    assert_eq!(g.index, 0);
    g.x = 4.5;
    g.advance(&data, 1. / 60., idle);
    assert_eq!(g.gems.len(), 1);
    g.x = 11.5;
    g.advance(&data, 1. / 60., idle);
    assert_eq!(g.checkpoint, (11, 10));
    for x in [7.5, 13.5] {
        g.x = x;
        for _ in 0..35 {
            g.advance(&data, 1. / 60., idle);
        }
        assert_eq!(g.x, 11.5);
        assert_eq!(g.gems.len(), 1);
    }
    assert_eq!(g.deaths, 2);
}
#[test]
fn jumps_are_buffered_and_release_changes_height() {
    let data = doc();
    let mut long = Game::new(&data, 0);
    let mut short = long.clone();
    for tick in 0..18 {
        for (g, held) in [(&mut long, true), (&mut short, false)] {
            g.advance(
                &data,
                1. / 60.,
                Input {
                    held,
                    jump: tick == 0,
                    ..Input::default()
                },
            );
        }
    }
    assert!(long.y + 0.5 < short.y && short.y < 11.);
    let mut platform = Game::new(&data, 0);
    platform.x = 2.5;
    for tick in 0..60 {
        platform.advance(
            &data,
            1. / 60.,
            Input {
                held: true,
                jump: tick == 1,
                ..Input::default()
            },
        );
    }
    assert!(platform.grounded);
    assert_eq!(platform.y, 9.);
}
#[test]
fn stroke_and_map_bounds_are_shared_with_renderer() {
    let mut s = Stage::new(doc());
    let rect = MapRect::fit(548, 425, s.level().width());
    assert!(rect.pick(454, 20, 26).is_none());
    let mut paint = json!({"op":"paint","width":548,"height":425,"tile":"#","x":93,"y":174});
    assert_eq!(s.command(&paint).unwrap()["changed"], true);
    paint["from_x"] = paint["x"].clone();
    paint["from_y"] = paint["y"].clone();
    paint["x"] = json!(200);
    s.command(&paint).unwrap();
    assert_eq!(&s.level().tiles[3][4..10], "######");
    s.command(&json!({"op":"select","index":1})).unwrap();
    s.start(false);
    assert_eq!(s.level_index(), 1);
    s.paused = true;
    s.advance(0.1, Input::default());
    assert_eq!(s.game.as_ref().unwrap().ticks, 0);
    s.start(true);
    assert_eq!(s.level_index(), 0);
    assert!(replay_inputs(&[Segment {
        ticks: 3601,
        axis: 1,
        jump: false,
        held: false
    }])
    .is_err());
}
#[test]
fn file_round_trip_and_world_exclusion() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    std::fs::create_dir_all(root.join("assets/scenes")).unwrap();
    for path in [
        "project.json",
        "assets/scenes/main.scene",
        "build.settings.json",
    ] {
        std::fs::copy(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../templates/pixel-quest")
                .join(path),
            root.join(path),
        )
        .unwrap();
    }
    let mut project = Project::load(root.to_owned()).unwrap();
    let mut scene = Scene::new();
    project.sync_to_scene(&mut scene);
    assert!(scene
        .voxel_command(json!({"op":"create","seed":1}))
        .is_err());
    let stage = scene.pixel.as_mut().unwrap();
    stage
        .command(&json!({"op":"paint","x":2,"y":2,"tile":"*"}))
        .unwrap();
    stage.start(false);
    project.sync_from_scene(&scene);
    project.save().unwrap();
    let mut copy = Scene::new();
    Project::load(root.to_owned())
        .unwrap()
        .sync_to_scene(&mut copy);
    let after = copy.pixel.unwrap();
    assert!(after.game.is_none());
    assert_eq!(after.level().cell(2, 2), b'*');
    let mut mixed: serde_json::Value =
        serde_json::from_str(&Project::snapshot_to_json(&scene).unwrap()).unwrap();
    mixed["voxel"] = serde_json::to_value(hezhou_voxel::Sandbox::new(5).authoring_data()).unwrap();
    assert!(Project::restore_from_json(&mixed.to_string(), &mut scene).is_err());
    assert!(scene.pixel.unwrap().game.is_some());
}
#[test]
fn resize_rename_and_batches_preserve_authored_data() {
    let mut stage = Stage::new(doc());
    let old = stage.revision();
    let bad = [(0, 2, "#"), (1, 10, ".")];
    assert!(stage.paint_batch(0, bad.into_iter(), false).is_err());
    assert_eq!(stage.level().cell(0, 2), b'.');
    let paint = [(2, 3, "*")];
    assert!(stage.paint_batch(1, paint.into_iter(), true).unwrap());
    assert_eq!(stage.revision(), old);
    assert!(stage.command(&json!({"op":"width","delta":-1})).is_err());
    assert_eq!(stage.level().width(), 26);
    stage.command(&json!({"op":"width","delta":1})).unwrap();
    assert_eq!(stage.level().width(), 28);
    stage.command(&json!({"op":"width","delta":-1})).unwrap();
    stage
        .command(&json!({"op":"rename","name":"云端灯塔"}))
        .unwrap();
    assert_eq!(stage.level().name, "云端灯塔");
    assert!(stage.command(&json!({"op":"rename","name":" "})).is_err());
    stage.data.validate().unwrap();
}
