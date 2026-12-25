//! AI 在关卡副本上试写或回放，成功后一次性提交编辑，不会把试玩状态写入工程。
use crate::bridge::{SchemaU32, SchemaU64};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TileEdit {
    pub x: SchemaU32,
    pub y: SchemaU32,
    pub tile: String,
}
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PixelEdit {
    pub expected_revision: SchemaU64,
    /// 从 1 开始的关卡序号。
    pub level: SchemaU32,
    #[schemars(length(min = 1, max = 768))]
    pub edits: Vec<TileEdit>,
    #[serde(default)]
    pub dry_run: bool,
}
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Move {
    pub ticks: SchemaU32,
    /// -1 左移，0 停下，1 右移。
    pub axis: i32,
    /// 只在此段第一帧按下。
    #[serde(default)]
    pub jump: bool,
    #[serde(default)]
    pub held: bool,
}
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Replay {
    pub expected_revision: SchemaU64,
    pub level: SchemaU32,
    #[schemars(length(min = 1, max = 256))]
    pub moves: Vec<Move>,
}
pub enum Action {
    Inspect,
    Edit(PixelEdit),
    Replay(Replay),
}
#[derive(Debug, Serialize, JsonSchema)]
pub struct PixelResult {
    #[serde(flatten)]
    pub state: serde_json::Map<String, Value>,
}

#[cfg(any(feature = "rust-bridge", feature = "ffi-bridge"))]
pub(crate) fn dispatch(scene: &mut hezhou_core::Scene, action: Action) -> anyhow::Result<Value> {
    use anyhow::ensure;
    use hezhou_core::pixel::{replay_inputs, Game, Segment};
    use serde_json::json;
    if !matches!(action, Action::Inspect) {
        crate::workspace::require_editing(scene)?;
    }
    let stage = scene
        .pixel
        .as_mut()
        .ok_or_else(|| anyhow::anyhow!("请先打开 pixel-quest 工程"))?;
    let revision = stage.revision();
    let (expected, index) = match &action {
        Action::Inspect => {
            return Ok(
                json!({"revision":revision,"campaign":stage.data.as_ref(),"playing":stage.game.is_some()}),
            )
        }
        Action::Edit(req) => (req.expected_revision.0, req.level.0),
        Action::Replay(req) => (req.expected_revision.0, req.level.0),
    };
    ensure!(expected == revision, "关卡已更改，请重新调用 pixel_inspect");
    ensure!(
        (1..=stage.data.levels.len()).contains(&(index as usize)),
        "关卡序号无效"
    );
    let n = index as usize - 1;
    match action {
        Action::Inspect => unreachable!(),
        Action::Edit(req) => {
            ensure!(
                (1..=768).contains(&req.edits.len()),
                "需要 1 到 768 次图块编辑"
            );
            let edits = req
                .edits
                .iter()
                .map(|tile| (tile.x.0 as usize, tile.y.0 as usize, tile.tile.as_str()));
            let changed = stage
                .paint_batch(n, edits, req.dry_run)
                .map_err(anyhow::Error::msg)?;
            if changed && !req.dry_run {
                crate::workspace::refresh_scene();
            }
            Ok(
                json!({"revision":stage.revision(),"level":index,"changed":changed,"dry_run":req.dry_run}),
            )
        }
        Action::Replay(req) => {
            let segments = req
                .moves
                .into_iter()
                .map(|m| Segment {
                    ticks: m.ticks.0,
                    axis: m.axis,
                    jump: m.jump,
                    held: m.held,
                })
                .collect::<Vec<_>>();
            let inputs = replay_inputs(&segments).map_err(anyhow::Error::msg)?;
            let mut game = Game::new(&stage.data, n);
            let mut ticks = 0;
            for input in inputs {
                game.advance(&stage.data, 1. / 60., input);
                ticks += 1;
                if game.won {
                    break;
                }
            }
            Ok(
                json!({"revision":revision,"level":game.index+1,"won":game.won,"ticks":ticks,"deaths":game.deaths,
                      "gems":game.gems.len(),"x":game.x,"y":game.y,"grounded":game.grounded}),
            )
        }
    }
}
