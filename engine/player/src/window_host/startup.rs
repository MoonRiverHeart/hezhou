//! 只在启动阶段访问清单和导入数据，运行中不再扫描资产。
use crate::{
    audio_runtime::PlayerAudioRuntime,
    host::{HostError, PlayerHostContext},
    logging::LogLevel,
    skinned_asset::{select_first_skinned_asset, SelectedSkinnedAsset, PLAYER_SKINNED_ENTITY_ID},
};
use hezhou_rhi_vulkan::{SkinnedMeshUpload, UIVulkanRenderer};

pub(super) fn window(
    context: &mut PlayerHostContext<'_>,
    limit: u32,
) -> Result<UIVulkanRenderer, HostError> {
    let window = &context.manifest.window;
    context.log.host_log(
        LogLevel::Info,
        &format!(
            "WindowPlayerHost：创建窗口 {}x{} mode={} title={:?}",
            window.width,
            window.height,
            window.mode.as_str(),
            window.title
        ),
    );

    // 使用运行时已加载的起始场景（Project JSON 恢复；失败时已回退内置 cube+light）。
    let entities = context.start_scene.get_all_entities().len();
    context.log.host_log(
        LogLevel::Info,
        &format!(
            "使用起始场景：{entities} 个实体（来源：{}）",
            context.start_scene_source.summary()
        ),
    );
    context
        .log
        .host_log(LogLevel::Info, &context.imported_assets.summary());
    if context.start_scene_source.is_fallback() {
        context.log.host_log(
            LogLevel::Warn,
            "起始场景使用内置回退（cube + directional light），不是包内真实场景",
        );
    }

    let mut renderer = UIVulkanRenderer::for_player(window.width, window.height, &window.title)
        .map_err(|error| {
            HostError::new(format!(
                "创建窗口/Vulkan 渲染器失败（{}x{}）：{error}，请检查显示环境、显卡驱动和 Vulkan 运行时",
                window.width, window.height,
            ))
        })?;
    context.log.host_log(
        LogLevel::Info,
        &format!(
            "窗口与 Vulkan 渲染器创建成功：{}x{}，quality={}，frame_limit={}",
            renderer.get_extent().0,
            renderer.get_extent().1,
            context.manifest.quality.as_str(),
            limit
        ),
    );

    // 场景保存源路径，烘焙包则按资产 ID 存储文件。索引只在启动时解析一次。
    let textures = context.index.entries().filter_map(|entry| {
        let locator = entry.locator.as_ref()?;
        (entry.kind == hezhou_asset::AssetKind::Texture && !locator.is_sub_asset())
            .then(|| (locator.path().as_str().to_owned(), entry.output.clone()))
    });
    renderer.set_packaged_textures(context.assets_dir, textures.collect());
    renderer.set_scene(context.start_scene);
    // 与编辑器的默认透视视图一致，上传弧度。脚本接管后使用跟随相机。
    let pose = crate::camera_state::CameraPose::starter();
    renderer.set_camera_params(pose.yaw, pose.renderer_pitch(), pose.x, pose.y, pose.z);
    // 质量档 → PBR draw path（0=Low/1=Medium/2=High；Ultra 本轮用 High）。
    let quality_preset = match context.manifest.quality {
        crate::config::QualityTier::Low => 0,
        crate::config::QualityTier::Medium => 1,
        crate::config::QualityTier::High | crate::config::QualityTier::Ultra => 2,
    };
    renderer.set_render_quality_preset_u32(quality_preset);
    context.log.host_log(
        LogLevel::Info,
        &format!(
            "渲染质量档：{}（preset {}）；PBR draw path 将在首帧创建",
            context.manifest.quality.as_str(),
            quality_preset
        ),
    );

    Ok(renderer)
}

pub(super) fn mesh(
    context: &mut PlayerHostContext<'_>,
    renderer: &mut UIVulkanRenderer,
) -> Option<SelectedSkinnedAsset> {
    let asset = match select_first_skinned_asset(context.imported_assets) {
        Ok(Some(asset)) => asset,
        Ok(None) => {
            context.log.host_log(
                LogLevel::Warn,
                "包内没有带 joints/weights 的蒙皮 mesh，继续渲染已加载场景",
            );
            return None;
        }
        Err(error) => {
            context.log.host_log(
                LogLevel::Warn,
                &format!("蒙皮资产解析失败：{error}，继续渲染已加载场景"),
            );
            return None;
        }
    };
    context.log.host_log(LogLevel::Info, &asset.summary());
    if let Err(error) = upload_mesh(renderer, &asset) {
        context
            .log
            .host_log(LogLevel::Warn, &format!("{error}，继续渲染已加载场景"));
        return None;
    }
    context.log.host_log(
        LogLevel::Info,
        &format!(
            "蒙皮网格上传成功：{} 顶点 / {} 三角形 / {} 关节（entity {}），palette 每帧更新",
            asset.vertex_count(),
            asset.triangle_count(),
            asset.joint_count(),
            PLAYER_SKINNED_ENTITY_ID
        ),
    );
    Some(asset)
}

fn upload_mesh(
    renderer: &mut UIVulkanRenderer,
    asset: &SelectedSkinnedAsset,
) -> Result<(), String> {
    let palette = asset
        .palette_at(0.)
        .map_err(|e| format!("初始蒙皮计算失败：{e}"))?;
    let (vertices, indices) = asset.upload_parts();
    renderer
        .upload_skinned_mesh(SkinnedMeshUpload {
            entity_id: PLAYER_SKINNED_ENTITY_ID,
            vertices,
            indices,
            material: None,
            texture_path: None,
        })
        .map_err(|e| format!("蒙皮网格上传失败：{e}"))?;
    if let Err(error) =
        renderer.upload_skin_palette(PLAYER_SKINNED_ENTITY_ID, &palette.to_le_bytes())
    {
        renderer.remove_skinned_mesh(PLAYER_SKINNED_ENTITY_ID);
        return Err(format!("初始 joint palette 上传失败：{error}"));
    }
    Ok(())
}

pub(super) fn audio(context: &mut PlayerHostContext<'_>) -> PlayerAudioRuntime {
    let mut audio_runtime = PlayerAudioRuntime::new();
    context.log.host_log(
        LogLevel::Info,
        &format!(
            "音频引擎：backend={}（silent={}）",
            audio_runtime.backend(),
            audio_runtime.is_silent()
        ),
    );
    match audio_runtime.load_first_audio(context.assets_dir, context.index) {
        Ok(Some(sound_id)) => context.log.host_log(
            LogLevel::Info,
            &format!(
                "音频：加载首个 Audio 资产 {}（backend={}，source={}）",
                sound_id,
                audio_runtime.backend(),
                audio_runtime
                    .source()
                    .map(|path| path.display().to_string())
                    .unwrap_or_else(|| "<none>".to_string())
            ),
        ),
        Ok(None) => context.log.host_log(
            LogLevel::Warn,
            "包内没有 Audio 资产：音频 API 安全空转（play_first 返回失败）",
        ),
        Err(error) => context.log.host_log(
            LogLevel::Warn,
            &format!("加载首个音频资产失败：{error}；音频 API 安全空转"),
        ),
    }

    audio_runtime
}
