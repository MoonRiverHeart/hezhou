use hezhou_voxel::{Sandbox, MAX_BATCH};
use serde_json::{json, Value};

fn change(game: &mut Sandbox, edits: Value, dry: bool) -> Result<Value, String> {
    game.command(
        json!({"op":"edit","expected_revision":game.revision(),"edits":edits,"dry_run":dry}),
    )
}

#[test]
fn rejected_or_dry_batches_change_neither_geometry_nor_history() {
    let mut game = Sandbox::new(117);
    let start = game.data();
    let revision = game.revision();
    let chunk = game.world.chunk_revision([0, -1]);
    let first = json!({"cell":[0,7,-4],"block":7,"expected":0});
    for invalid in [
        json!({"cell":[9999,7,-3],"block":3}),
        json!({"cell":[0,8,0],"block":1}),
        json!({"cell":[0,7,-3],"block":9}),
        json!({"cell":[0,7,-3],"block":1,"expected":4}),
        first.clone(),
    ] {
        assert!(change(&mut game, json!([first, invalid]), false).is_err());
    }
    assert_eq!(
        change(&mut game, json!([first]), true).unwrap()["changed"],
        1
    );
    assert_eq!(game.world.chunk_revision([0, -1]), chunk);
    assert_eq!(game.revision(), revision);
    assert_eq!(game.data(), start);
    assert!(game
        .command(json!({"op":"undo","expected_revision":revision}))
        .is_err());
}

#[test]
fn undo_redo_branch_and_stale_agent_are_isolated() {
    let mut game = Sandbox::new(117);
    let revision = game.revision();
    let edits = json!([{"cell":[0,7,-2],"block":8},{"cell":[-1,7,-2],"block":7}]);
    let done = change(&mut game, edits.clone(), false).unwrap();
    assert_eq!(done["changed"], 2);
    assert_eq!(
        change(&mut game, edits, false).unwrap()["revision"],
        done["revision"]
    );
    assert!(game
        .command(json!({"op":"undo","expected_revision":revision}))
        .is_err());
    let undo = game
        .command(json!({"op":"undo","expected_revision":done["revision"]}))
        .unwrap();
    assert_eq!(game.world.get([0, 7, -2]), 0);
    assert_eq!(game.world.get([-1, 7, -2]), 0);
    assert_eq!(undo["can_redo"], true);
    let next = change(&mut game, json!([{"cell":[0,7,-2],"block":6}]), false).unwrap();
    assert_eq!(next["can_redo"], false);
    assert!(game
        .command(json!({"op":"redo","expected_revision":next["revision"]}))
        .is_err());
}

#[test]
fn bounded_reads_report_the_same_target_as_click_picking() {
    let mut game = Sandbox::new(117);
    let view = game
        .command(json!({"op":"inspect","origin":[0,6,-4],"size":[1,2,1]}))
        .unwrap();
    assert_eq!(
        view["cells"],
        json!([{"cell":[0,6,-4],"block":1},{"cell":[0,7,-4],"block":0}])
    );
    assert_eq!(view["target"]["cell"], json!([0, 6, -4]));
    assert_eq!(view["recipes"].as_array().unwrap().len(), 2);
    for size in [
        [0, 1, 1],
        [u32::MAX; 3],
        [1, MAX_BATCH as u32 + 1, 1],
        [64, 2, 1],
    ] {
        assert!(game
            .command(json!({"op":"inspect","origin":[0,0,0],"size":size}))
            .is_err());
    }
    assert!(game
        .command(json!({"op":"inspect","cells":[[i32::MAX,0,0]]}))
        .is_err());
    assert!(game
        .command(json!({"op":"inspect","unknown":true}))
        .is_err());
}

#[test]
fn play_repeats_movement_but_not_edge_actions_and_returns_failures() {
    let mut game = Sandbox::new(117);
    let state = game.data();
    let begin = game
        .command(json!({"op":"begin","expected_revision":game.revision()}))
        .unwrap();
    assert!(change(&mut game, json!([{"cell":[0,7,-2],"block":8}]), false).is_err());
    let mine=game.command(json!({"op":"step","expected_revision":begin["revision"],"ticks":60,"input":{"mine":true}})).unwrap();
    assert_eq!(mine["actions"]["mine"], true);
    assert_eq!(game.world.data().edits.len(), 1);
    let craft=game.command(json!({"op":"step","expected_revision":mine["revision"],"input":{"craft":7},"ticks":16})).unwrap();
    assert_eq!(craft["avatar"]["inventory"][7], 4);
    let miss=game.command(json!({"op":"step","expected_revision":craft["revision"],"input":{"pitch_delta":1.8,"mine":true}})).unwrap();
    assert_eq!(miss["actions"]["mine_error"], "no_target");
    assert_eq!(game.authoring_data(), state);
    assert!(game
        .command(json!({"op":"step","expected_revision":game.revision(),"ticks":601}))
        .is_err());
    game.command(json!({"op":"reset","expected_revision":miss["revision"]}))
        .unwrap();
    assert_eq!(game.data(), state);
}
