//! 每次运行独立持有输入、角色、音频和动画。更新与绘制准备共享本帧的输入和时间。
use super::startup;
use crate::{
    animation_control::PlayerAnimationState,
    animation_graph::PlayerAnimationGraph,
    asset_catalog::PlayerAssetCatalog,
    audio_runtime::PlayerAudioRuntime,
    camera_state::PlayerCameraState,
    gameplay_runtime::PlayerGameplayRuntime,
    host::{HostLog, PlayerHostContext},
    input_state::PlayerInputState,
    logging::LogLevel,
    skinned_asset::{SelectedSkinnedAsset, PLAYER_SKINNED_ENTITY_ID},
};
use hezhou_platform::KeyCode;
use hezhou_rhi_vulkan::UIVulkanRenderer;

pub(super) struct Runtime {
    input: PlayerInputState,
    previous_space: bool,
    camera: PlayerCameraState,
    pub(super) third_person: bool,
    camera_missing_warned: bool,
    camera_pose_logged: bool,
    #[cfg(feature = "mono-host")]
    assets: PlayerAssetCatalog,
    audio: PlayerAudioRuntime,
    gameplay: PlayerGameplayRuntime,
    mesh: Option<SelectedSkinnedAsset>,
    animation: PlayerAnimationState,
    graph: Option<PlayerAnimationGraph>,
    palette_updates: u64,
}

impl Runtime {
    pub(super) fn new(
        context: &mut PlayerHostContext<'_>,
        renderer: &mut UIVulkanRenderer,
    ) -> Self {
        let mesh = startup::mesh(context, renderer);
        let animation = PlayerAnimationState::from_selected_asset(mesh.as_ref());
        context.log.host_log(
            LogLevel::Info,
            &format!("蒙皮动画运行时：{}", animation.summary()),
        );
        let graph = match PlayerAnimationGraph::from_selected_asset(mesh.as_ref()) {
            Ok(mut graph) => {
                graph.bind_playback(&animation);
                context.log.host_log(LogLevel::Info, &graph.summary());
                Some(graph)
            }
            Err(error) => {
                context.log.host_log(
                    LogLevel::Warn,
                    &format!("动画状态图构建失败：{error}，回退单 clip palette 路径"),
                );
                None
            }
        };
        let assets = PlayerAssetCatalog::from_index(context.index);
        context.log.host_log(LogLevel::Info, &assets.summary());
        let audio = startup::audio(context);
        let gameplay = PlayerGameplayRuntime::new(context.start_scene);
        context.log.host_log(LogLevel::Info, &gameplay.summary());

        let third_person = context.manifest.third_person_demo && context.start_scene.voxel().is_none() && context.start_scene.pixel.is_none();
        if third_person {
            context.log.host_log(
                LogLevel::Info,
                "第三人称 demo：启用 WASD/方向键 + Space 输入、相机跟随 ABI v7",
            );
        }
        Self {
            input: PlayerInputState::new(),
            previous_space: false,
            camera: PlayerCameraState::new(),
            camera_missing_warned: false,
            camera_pose_logged: false,
            third_person,
            #[cfg(feature = "mono-host")]
            assets,
            audio,
            gameplay,
            mesh,
            animation,
            graph,
            palette_updates: 0,
        }
    }

    #[cfg(feature = "mono-host")]
    pub(super) fn bridge(
        &mut self,
        scene: &mut hezhou_core::Scene,
    ) -> crate::csharp_context::PlayerCSharpContext {
        crate::csharp_context::PlayerCSharpContext::new_with_player_states(
            scene,
            &mut self.animation,
            &mut self.assets,
            &mut self.audio,
            &mut self.gameplay,
            self.graph
                .as_mut()
                .map_or(std::ptr::null_mut(), std::ptr::from_mut),
            &mut self.input,
            &mut self.camera,
        )
    }

    pub(super) fn sample_input(&mut self, renderer: &UIVulkanRenderer) {
        sample_keyboard(&mut self.input, &mut self.previous_space, |key| {
            renderer.is_key_down(key as u32)
        });
    }

    pub(super) fn update(&mut self, scene: &mut hezhou_core::Scene, dt: f32) {
        self.audio.update(dt);
        self.gameplay.update(dt);
        // 由场景调度 ECS 系统，渲染器和角色适配层都不再驱动 world。
        scene.update(dt);
        if let Some(graph) = &mut self.graph {
            graph.advance_player(&mut self.animation, dt);
        } else if self.mesh.is_some() {
            self.animation.advance(dt);
        }
    }

    pub(super) fn prepare(
        &mut self,
        context: &mut PlayerHostContext<'_>,
        renderer: &mut UIVulkanRenderer,
        index: u64,
    ) {
        if let Some(asset) = &self.mesh {
            let palette = match &self.graph {
                Some(graph) => Ok(graph.sample_palette()),
                None => {
                    asset.palette_for_clip(self.animation.current_index(), self.animation.time())
                }
            };
            let upload = palette
                .map_err(|e| format!("joint palette 计算失败：{e}"))
                .and_then(|palette| {
                    renderer
                        .upload_skin_palette(PLAYER_SKINNED_ENTITY_ID, &palette.to_le_bytes())
                        .map_err(|e| format!("joint palette 上传失败：{e}"))
                });
            match upload {
                Ok(()) => self.palette_updates += 1,
                Err(error) => context
                    .log
                    .host_log(LogLevel::Warn, &format!("第 {index} 帧 {error}")),
            }
        }
        if self.camera.target().is_some() {
            let scene_ref = &*context.start_scene;
            match self.camera.pose_for(scene_ref) {
                Some(pose) => {
                    renderer.set_camera_params(pose.yaw, pose.renderer_pitch(), pose.x, pose.y, pose.z);
                    if !self.camera_pose_logged {
                        self.camera_pose_logged = true;
                        context.log.host_log(
                                LogLevel::Info,
                                &format!(
                                    "相机跟随：entity={:?} pose=({:.2},{:.2},{:.2}) yaw={:.2} pitch={:.2}",
                                    self.camera.target(),
                                    pose.x,
                                    pose.y,
                                    pose.z,
                                    pose.yaw,
                                    pose.pitch
                                ),
                            );
                    }
                }
                None => {
                    if !self.camera_missing_warned {
                        self.camera_missing_warned = true;
                        context.log.host_log(
                            LogLevel::Warn,
                            &format!(
                                "相机跟随目标实体不存在（entity={:?}）；保持上一帧相机",
                                self.camera.target()
                            ),
                        );
                    }
                }
            }
        }
    }

    pub(super) fn finish(&mut self, log: &mut dyn HostLog) {
        log.host_log(
            LogLevel::Info,
            &format!("音频统计：{}", self.audio.summary()),
        );
        self.audio.stop();
        log.host_log(
            LogLevel::Info,
            &format!("角色统计：{}", self.gameplay.summary()),
        );
        if let Some(graph) = &self.graph {
            log.host_log(
                LogLevel::Info,
                &format!("动画状态图统计：{}", graph.summary()),
            );
        }
        if let Some(asset) = &self.mesh {
            log.host_log(LogLevel::Info, &format!(
                "蒙皮绘制统计：{} 顶点 / {} 三角形 / {} 关节；palette 更新 {} 次（{}）；动画 {}",
                asset.vertex_count(),asset.triangle_count(),asset.joint_count(),self.palette_updates,
                if asset.animation.is_some() {"动画驱动"} else {"静态绑定姿态"},self.animation.summary()
            ));
        }
    }
}

fn sample_keyboard(
    input: &mut PlayerInputState,
    previous_space: &mut bool,
    down: impl Fn(KeyCode) -> bool,
) {
    let right = down(KeyCode::D) || down(KeyCode::Right);
    let left = down(KeyCode::A) || down(KeyCode::Left);
    let forward = down(KeyCode::W) || down(KeyCode::Up);
    let backward = down(KeyCode::S) || down(KeyCode::Down);
    let axis_x = i32::from(right) as f32 - i32::from(left) as f32;
    let axis_z = i32::from(forward) as f32 - i32::from(backward) as f32;
    let space = down(KeyCode::Space);
    let jump_pressed = space && !*previous_space;
    *previous_space = space;
    input.set(axis_x, axis_z, jump_pressed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_cancels_opposite_axes_and_reports_a_single_jump_edge() {
        let mut input = PlayerInputState::new();
        let mut previous = false;
        for edge in [true, false] {
            sample_keyboard(&mut input, &mut previous, |k| {
                matches!(k, KeyCode::W | KeyCode::Left | KeyCode::D | KeyCode::Space)
            });
            assert_eq!(
                (input.axis_x(), input.axis_z(), input.jump_pressed()),
                (0., 1., edge)
            );
        }
        sample_keyboard(&mut input, &mut previous, |_| false);
        assert!(input.is_idle());
        sample_keyboard(&mut input, &mut previous, |k| matches!(k, KeyCode::Space));
        assert!(input.jump_pressed());
    }

    #[test]
    fn player_advances_scene_lifetime_once_per_update() {
        use hezhou_core::{GameState, LifetimeComponent};
        let mut scene = crate::scene_loader::builtin_test_scene();
        assert_eq!(scene.state, GameState::Editing);
        let entity = scene.create_cube();
        scene
            .world
            .add_component(entity, LifetimeComponent::new(0.5));
        let mut runtime = Runtime {
            input: PlayerInputState::new(),
            previous_space: false,
            camera: PlayerCameraState::new(),
            third_person: false,
            camera_missing_warned: false,
            camera_pose_logged: false,
            #[cfg(feature = "mono-host")]
            assets: PlayerAssetCatalog::default(),
            audio: PlayerAudioRuntime::new(),
            gameplay: PlayerGameplayRuntime::new(&mut scene),
            mesh: None,
            animation: PlayerAnimationState::from_selected_asset(None),
            graph: None,
            palette_updates: 0,
        };
        scene.set_state(GameState::Running);
        runtime.update(&mut scene, 0.25);
        assert_eq!(
            scene
                .world
                .get_component_ref::<LifetimeComponent>(entity)
                .unwrap()
                .remaining,
            0.25
        );
        runtime.update(&mut scene, 0.25);
        assert!(!scene.world.entity_exists(entity));
        assert!(!scene.root_entities.contains(&entity));
    }
}
