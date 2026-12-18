//! An actual JSON-RPC client exercises the MCP router and the live Rust bridge.
//! This integration-test process owns its workspace and current-thread runtime.
#![cfg(feature = "rust-bridge")]

use hezhou_core::Scene;
use hezhou_mcp::{run_with_io, HezhouMcpServer, RustBridge};
use serde_json::{json, Value};
use std::{path::Path, ptr::null_mut, sync::Arc, time::Duration};
use tokio::io::{
    AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, Lines, ReadHalf, WriteHalf,
};

use std::sync::atomic::{AtomicBool, Ordering};
static DIRTY_SCRIPT: AtomicBool = AtomicBool::new(false);

struct Client {
    input: Lines<BufReader<ReadHalf<DuplexStream>>>,
    output: WriteHalf<DuplexStream>,
    id: u64,
}

impl Client {
    async fn send(&mut self, message: Value) {
        self.output
            .write_all(format!("{message}\n").as_bytes())
            .await
            .unwrap();
    }

    async fn request(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        self.send(json!({"jsonrpc":"2.0", "id":self.id, "method":method, "params":params}))
            .await;
        loop {
            let line = self
                .input
                .next_line()
                .await
                .unwrap()
                .expect("server closed");
            let response: Value = serde_json::from_str(&line).unwrap();
            if response["id"] == self.id {
                return response;
            }
        }
    }

    async fn call(&mut self, name: &str, arguments: Value) -> Value {
        let response = self
            .request("tools/call", json!({"name":name,"arguments":arguments}))
            .await;
        assert!(
            response["error"].is_null() && response["result"]["isError"] != true,
            "{response}"
        );
        response["result"]["structuredContent"].clone()
    }

    async fn rejected(&mut self, name: &str, arguments: Value) {
        let response = self
            .request("tools/call", json!({"name":name,"arguments":arguments}))
            .await;
        assert!(
            response["error"].is_object() || response["result"]["isError"] == true,
            "{response}"
        );
    }
}

async fn run(client: &mut Client, root: &Path) {
    let reply = client
        .request(
            "initialize",
            json!({
                "protocolVersion":"2025-11-25", "capabilities":{},
                "clientInfo":{"name":"hezhou-test","version":"1"}
            }),
        )
        .await;
    assert!(
        reply["result"]["capabilities"]["tools"].is_object(),
        "{reply}"
    );
    client
        .send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}))
        .await;
    let status = client.call("editor_status", json!({})).await;
    assert_eq!(
        Path::new(status["workspace"].as_str().unwrap()),
        root.canonicalize().unwrap()
    );
    assert_eq!(status["build"]["status"], "idle");
    assert!(status["capabilities"]
        .as_array()
        .unwrap()
        .contains(&json!("project_from_template")));
    let template = json!({"name":"Starter", "template_id":"empty-3d", "discard_changes":true});
    client
        .rejected(
            "project_from_template",
            json!({"name":"Starter","template_id":"../bad","discard_changes":true}),
        )
        .await;
    client
        .rejected(
            "project_from_template",
            json!({"name":"Starter","template_id":"empty-3d","discard_changes":false}),
        )
        .await;
    assert!(!root.join("Starter").exists());
    DIRTY_SCRIPT.store(true, Ordering::Release);
    client
        .rejected("project_from_template", template.clone())
        .await;
    client
        .rejected("project_create", json!({"name":"Starter"}))
        .await;
    assert!(!root.join("Starter").exists());
    assert_eq!(hezhou_mcp::take_retired_instance(), None);
    DIRTY_SCRIPT.store(false, Ordering::Release);
    let made = client.call("project_from_template", template.clone()).await;
    assert_eq!(made["name"], "Starter");
    assert_eq!(
        hezhou_mcp::take_retired_instance(),
        Some(("OldScript".to_string(), 131))
    );
    assert_eq!(hezhou_mcp::take_retired_instance(), None);
    client.rejected("project_from_template", template).await;
    assert!(hezhou_mcp::take_project_refresh());
    assert!(!hezhou_mcp::take_project_refresh());
    assert!(!hezhou_mcp::take_scene_refresh());

    let start = client.call("voxel_create", json!({"seed": 73})).await;
    assert_eq!(start["seed"], 73);
    let entities = client.call("list_entities", json!({})).await;
    let id = &entities["entities"][0]["id"];
    assert!(id.is_number(), "{entities}");
    let movement = json!({"entity_id":id, "position":[3.0,4.0,5.0]});
    client.call("set_entity_position", movement.clone()).await;
    client.rejected("set_game_state", json!({"state":1})).await;
    client
        .rejected("project_create", json!({"name":"InvalidAssets"}))
        .await;
    let current = client.call("get_project_info", json!({})).await;
    assert_eq!(current["name"], "Starter");
    client
        .rejected(
            "project_open",
            json!({"name":"InvalidAssets","discard_changes":true}),
        )
        .await;
    assert_eq!(client.call("voxel_inspect", json!({})).await["seed"], 73);
    let rev = &start["revision"];
    client.rejected("voxel_create", json!({"seed": 9})).await;
    client
        .rejected("project_create", json!({"name":"../escape"}))
        .await;
    client
        .call("project_create", json!({"name":"Terrarium"}))
        .await;
    client
        .rejected("project_create", json!({"name":"Terrarium"}))
        .await;

    let cell = [-1, 25, 1];
    let inspect = json!({"cells":[cell], "origin":[0,25,1],"size":[2,1,1]});
    let query = client.call("voxel_inspect", inspect.clone()).await;
    assert_eq!(query["cells"].as_array().unwrap().len(), 3);
    assert_eq!(query["block"], 0);
    assert!(query["palette"].is_array());
    let edit = json!({"expected_revision":rev,"edits":[{"cell":cell,"block":7,"expected":0}]});
    let mut dry_run = edit.clone();
    dry_run["dry_run"] = json!(true);
    let preview = client.call("voxel_edit", dry_run).await;
    assert_eq!(preview["changed"], 1);
    assert_eq!(preview["revision"], *rev);
    let mut invalid = edit.clone();
    invalid["edits"]
        .as_array_mut()
        .unwrap()
        .push(json!({"cell":[999,25,1],"block":1}));
    client.rejected("voxel_edit", invalid).await;
    assert_eq!(
        client.call("voxel_inspect", inspect.clone()).await["block"],
        0
    );

    let edited = client.call("voxel_edit", edit.clone()).await;
    assert_ne!(edited["revision"], *rev);
    client.rejected("voxel_edit", edit).await;
    let undone = client
        .call(
            "voxel_history",
            json!({"action":"undo","expected_revision":edited["revision"]}),
        )
        .await;
    assert_eq!(
        client.call("voxel_inspect", inspect.clone()).await["block"],
        0
    );
    let redone = client
        .call(
            "voxel_history",
            json!({"action":"redo","expected_revision":undone["revision"]}),
        )
        .await;
    assert!(hezhou_mcp::take_project_refresh());
    client
        .rejected("project_save", json!({"path":"other.json"}))
        .await;
    DIRTY_SCRIPT.store(true, Ordering::Release);
    client
        .rejected(
            "project_open",
            json!({"name":"Starter","discard_changes":true}),
        )
        .await;
    // Saving the scene does not replace the open script.
    client.call("project_save", json!({})).await;
    DIRTY_SCRIPT.store(false, Ordering::Release);
    assert!(!hezhou_mcp::take_project_refresh());
    let play = client
        .call(
            "voxel_play",
            json!({"action":"begin","expected_revision":redone["revision"]}),
        )
        .await;
    assert_eq!(play["mode"], "play");
    client.rejected("set_game_state", json!({"state":0})).await;
    client.rejected("set_entity_position", movement).await;
    client
        .rejected("set_entity_scale", json!({"entity_id":id,"scale":[2,3,4]}))
        .await;
    client
        .rejected("rotate_entity", json!({"entity_id":id,"angle_degrees":20}))
        .await;
    client.rejected("project_save", json!({})).await;
    client
        .rejected(
            "voxel_play",
            json!({"action":"step","expected_revision":play["revision"], "input":{"typo":true}}),
        )
        .await;
    let step = client.call("voxel_play", json!({"action":"step","expected_revision":play["revision"], "ticks":10, "input":{"forward":1}})).await;
    assert_eq!(step["ticks"], 10);
    let reset = client
        .call(
            "voxel_play",
            json!({"action":"reset","expected_revision":step["revision"]}),
        )
        .await;
    assert_eq!(reset["mode"], "edit");
    assert_eq!(reset["avatar"], redone["avatar"]);

    client
        .call(
            "voxel_history",
            json!({"action":"undo","expected_revision":reset["revision"]}),
        )
        .await;
    client
        .rejected(
            "project_open",
            json!({"name":"Terrarium", "discard_changes":false}),
        )
        .await;
    assert_eq!(
        client.call("voxel_inspect", inspect.clone()).await["block"],
        0
    );
    client
        .call(
            "project_open",
            json!({"name":"Terrarium", "discard_changes":true}),
        )
        .await;
    assert_eq!(client.call("voxel_inspect", inspect).await["block"], 7);

    assert_eq!(
        client.call("project_build", json!({})).await["status"],
        "queued"
    );
    client.rejected("project_build", json!({})).await;
    assert!(hezhou_mcp::take_build_request());
    assert!(hezhou_mcp::build_allowed(&root.join("Terrarium")));
    assert!(!hezhou_mcp::build_allowed(root));
    assert!(!hezhou_mcp::take_build_request());
    hezhou_mcp::finish_build(false, "test failure".into());
    let failure = client.call("project_build_status", json!({})).await;
    assert_eq!(failure["status"], "failed");
    assert_eq!(failure["summary"], "test failure");
    client.call("project_build", json!({})).await;
    assert!(hezhou_mcp::take_build_request());
    hezhou_mcp::finish_build(true, "test retry".into());
    assert_eq!(
        client.call("project_build_status", json!({})).await["status"],
        "succeeded"
    );
}

#[test]
fn live_scene_inspect_edit_play_reopen_and_build_via_json_rpc() {
    let workspace = tempfile::tempdir().unwrap();
    std::env::set_var("HEZHOU_MCP_WORKSPACE", workspace.path());
    hezhou_mcp::set_project_switch_guard(|| {
        assert!(hezhou_core::get_project().try_lock().is_ok());
        !DIRTY_SCRIPT.load(Ordering::Acquire)
    });
    hezhou_mcp::set_project_validator(|candidate| {
        assert!(hezhou_core::get_project().try_lock().is_ok());
        if candidate.get_name() == "InvalidAssets" {
            Err("Invalid project assets".into())
        } else {
            Ok(())
        }
    });
    hezhou_mcp::set_template_factory(|id, name, dest| {
        assert_eq!(id, "empty-3d");
        assert_eq!(dest.file_name().unwrap(), name);
        assert!(hezhou_core::get_project().try_lock().is_ok());
        let mut scene = Scene::new();
        scene.create_cube();
        hezhou_core::Project::create_with_scene(
            name.to_owned(),
            dest.parent().unwrap().to_owned(),
            Some(&scene),
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
    });
    let mut scene = Scene::new();
    let old = scene.create_cube();
    scene.entity_bindings.insert(
        old.id,
        vec![
            hezhou_core::ecs::ScriptBinding {
                class_name: "OldScript".into(),
                instance_id: 131,
                ..Default::default()
            },
            hezhou_core::ecs::ScriptBinding::default(),
        ],
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        // Scene outlives the server and runtime, which only runs on this thread.
        let bridge = unsafe { RustBridge::from_runtime(&mut scene, null_mut(), null_mut(), false) };
        let (server, client) = tokio::io::duplex(256 * 1024);
        let (reader, writer) = tokio::io::split(server);
        let task = tokio::spawn(run_with_io(
            HezhouMcpServer::new(Arc::new(bridge)),
            reader,
            writer,
        ));
        let (input, output) = tokio::io::split(client);
        let mut client = Client {
            input: BufReader::new(input).lines(),
            output,
            id: 0,
        };
        tokio::time::timeout(Duration::from_secs(20), run(&mut client, workspace.path()))
            .await
            .expect("JSON-RPC timed out");
        drop(client);
        task.abort();
        let _ = task.await;
    });
}
