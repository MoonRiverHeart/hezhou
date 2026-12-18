//! Strict MCP requests translated to the same commands used by the editor.
//! Do not accept a free-form operation name from a remote caller.
use crate::bridge::{EngineBridge, SchemaF32, SchemaU32, SchemaU64};
use rmcp::{handler::server::wrapper::Json, ErrorData};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VoxelCreate {
    /// A deterministic unsigned 32-bit terrain seed.
    pub seed: SchemaU32,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VoxelInspect {
    /// Individual [x,y,z] cells, with Y up. At most 4096 samples total.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cells: Option<Vec<[i32; 3]>>,
    /// Inclusive lower corner of the sample box. Supply together with size.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<[i32; 3]>,
    /// Sample box extents in cells. Each axis must be positive.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<[SchemaU32; 3]>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VoxelRaycast {
    pub origin: [SchemaF32; 3],
    pub direction: [SchemaF32; 3],
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BlockEdit {
    /// Cell coordinate [x,y,z].
    pub cell: [i32; 3],
    /// Palette ID. Zero removes the block.
    pub block: SchemaU32,
    /// If supplied, reject the entire batch when this cell has changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected: Option<SchemaU32>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VoxelEdit {
    pub expected_revision: SchemaU64,
    #[schemars(length(min = 1, max = 4096))]
    pub edits: Vec<BlockEdit>,
    /// Validate without writing blocks, advancing revision or changing history.
    #[serde(default)]
    pub dry_run: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HistoryAction {
    Undo,
    Redo,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VoxelHistory {
    pub expected_revision: SchemaU64,
    pub action: HistoryAction,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PlayAction {
    Begin,
    Step,
    Reset,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlayInput {
    /// Forward motion from -1 to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forward: Option<SchemaF32>,
    /// Strafe from -1 to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub right: Option<SchemaF32>,
    /// Relative horizontal turn in radians.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub yaw_delta: Option<SchemaF32>,
    /// Relative vertical turn in radians, positive looks up.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pitch_delta: Option<SchemaF32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jump: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sprint: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mine: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<bool>,
    /// Select a hotbar slot 1..8.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub select: Option<SchemaU32>,
    /// 7 crafts planks. 8 crafts bricks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub craft: Option<SchemaU32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub respawn: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VoxelPlay {
    pub expected_revision: SchemaU64,
    pub action: PlayAction,
    /// Only for step. One-shot input is applied on the first tick.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input: Option<PlayInput>,
    /// Only for step. Number of 1/60 s ticks in 1..600.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ticks: Option<SchemaU32>,
}

/// The scene owns the output format, including operation-specific fields.
#[derive(Debug, Serialize, JsonSchema)]
pub struct VoxelResult {
    #[serde(flatten)]
    pub state: serde_json::Map<String, Value>,
}

pub(crate) fn execute(
    bridge: &dyn EngineBridge,
    operation: &str,
    params: impl Serialize,
) -> Result<Json<VoxelResult>, ErrorData> {
    let mut command = serde_json::to_value(params)
        .map_err(|err| ErrorData::invalid_params(err.to_string(), None))?;
    command["op"] = Value::from(operation);
    let result = bridge.voxel_command(command).map_err(|error| {
        ErrorData::invalid_params(
            error.to_string(),
            Some(json!({"operation":operation,"inspect":"voxel_inspect"})),
        )
    })?;
    let Value::Object(state) = result else {
        return Err(ErrorData::internal_error(
            "Expected a voxel state object",
            None,
        ));
    };
    Ok(Json(VoxelResult { state }))
}

#[cfg(any(feature = "rust-bridge", feature = "ffi-bridge"))]
pub(crate) fn dispatch(scene: &mut hezhou_core::Scene, command: Value) -> anyhow::Result<Value> {
    let create = command["op"] == "create";
    let notify =
        command["op"] != "inspect" && command["op"] != "raycast" && command["dry_run"] != true;
    let starting = command["op"] == "begin";
    if command["op"] != "inspect" && command["op"] != "raycast" {
        anyhow::ensure!(
            scene.state == hezhou_core::ecs::GameState::Editing,
            "Stop the manual editor preview before using voxel commands"
        );
        if command["op"] != "reset" && command["op"] != "step" {
            crate::workspace::require_editing(scene)?;
        }
    }
    let state = scene.voxel_command(command).map_err(anyhow::Error::msg)?;
    if starting || create {
        let _ = crate::take_camera();
    }
    if create {
        crate::workspace::refresh_scene();
    }
    if notify {
        crate::workspace::refresh_voxel();
    }
    Ok(state)
}
