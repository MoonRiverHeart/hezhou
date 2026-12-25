mod storage;

use std::path::PathBuf;
use std::collections::HashMap;
use std::fs;
use serde::{Serialize, Deserialize};
use chrono::{DateTime, Utc};
use crate::math::{Vec3, Quaternion};
use crate::ecs::{
    DirectionalLightComponent, Entity, EntityBundle, GameState, LocalTransform, PbrMaterial,
    RenderableComponent, Scene, ScriptBinding,
};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ProjectSettings {
    pub game_width: u32,
    pub game_height: u32,
    pub fps: u32,
}

impl Default for ProjectSettings {
    fn default() -> Self {
        Self {
            game_width: 1920,
            game_height: 1080,
            fps: 60,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ProjectEntityTransform {
    pub position: [f32; 3],
    pub rotation: [f32; 3],
    pub scale: [f32; 3],
}

impl Default for ProjectEntityTransform {
    fn default() -> Self {
        Self {
            position: [0.0, 0.0, 0.0],
            rotation: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ProjectScriptBinding {
    pub script_path: String,
    pub class_name: String,
    pub enabled: bool,
}

impl Default for ProjectScriptBinding {
    fn default() -> Self {
        Self {
            script_path: String::new(),
            class_name: String::new(),
            enabled: true,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ProjectLight {
    pub direction: [f32; 3],
    pub color: [f32; 3],
    pub intensity: f32,
}

impl Default for ProjectLight {
    fn default() -> Self {
        let light = DirectionalLightComponent::default();
        Self {
            direction: [light.direction.x, light.direction.y, light.direction.z],
            color: [light.color.x, light.color.y, light.color.z],
            intensity: light.intensity,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ProjectEntity {
    pub id: u64,
    pub name: String,
    pub transform: ProjectEntityTransform,
    /// "Cube"/"Sphere"...；方向光为 "DirectionalLight"；空实体为 "None"。
    pub mesh_type: String,
    pub scripts: Vec<ProjectScriptBinding>,
    pub components: HashMap<String, serde_json::Value>,
    #[serde(default = "default_visible")]
    pub visible: bool,
    /// 仅方向光实体使用；旧版工程文件缺少该字段时为 None。
    #[serde(default)]
    pub light: Option<ProjectLight>,
    /// 父实体的工程 ID；None 表示根实体。旧版工程默认 None。
    #[serde(default)]
    pub parent_id: Option<u64>,
    /// 渲染材质；None 表示未赋材质。旧版工程默认 None。
    #[serde(default)]
    pub material: Option<String>,
    #[serde(default)]
    pub texture_path: Option<String>,
    #[serde(default = "default_visible")]
    pub cast_shadow: bool,
    #[serde(default = "default_visible")]
    pub receive_shadow: bool,
    /// PBR 材质（0.2）；旧工程缺少该字段时为 None（兼容）。
    #[serde(default)]
    pub pbr_material: Option<PbrMaterial>,
}

fn default_visible() -> bool {
    true
}

impl From<&ProjectEntity> for EntityBundle {
    fn from(source: &ProjectEntity) -> Self {
        let [x, y, z] = source.transform.position;
        let [rx, ry, rz] = source.transform.rotation;
        let [sx, sy, sz] = source.transform.scale;
        let renderable = match source.mesh_type.as_str() {
            "DirectionalLight" | "None" | "" => None,
            mesh => Some(RenderableComponent {
                visible: source.visible,
                material_path: source.material.clone(),
                texture_path: source.texture_path.clone(),
                cast_shadow: source.cast_shadow,
                receive_shadow: source.receive_shadow,
                pbr_material: source.pbr_material.clone(),
                mesh_path: Project::mesh_type_to_path(mesh),
            }),
        };
        // 兼容旧工程仅以 mesh_type 表示灯光的写法，允许同一实体同时带灯光与网格。
        let light = source.light.as_ref().map(|light| {
            let [dx, dy, dz] = light.direction;
            let [r, g, b] = light.color;
            DirectionalLightComponent::new(Vec3::new(dx, dy, dz), Vec3::new(r, g, b), light.intensity)
        }).or_else(|| (source.mesh_type == "DirectionalLight").then(DirectionalLightComponent::default));

        Self {
            name: Some(source.name.clone()),
            transform: LocalTransform {
                position: Vec3::new(x, y, z),
                rotation: Quaternion::from_euler_degrees(rx, ry, rz),
                scale: Vec3::new(sx, sy, sz),
            },
            renderable,
            light,
            scripts: source.scripts.iter().map(|script| ScriptBinding {
                script_path: script.script_path.clone(),
                class_name: script.class_name.clone(),
                enabled: script.enabled,
                ..ScriptBinding::default()
            }).collect(),
        }
    }
}

impl Default for ProjectEntity {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            transform: ProjectEntityTransform::default(),
            mesh_type: "Cube".to_string(),
            scripts: Vec::new(),
            components: HashMap::new(),
            visible: true,
            light: None,
            parent_id: None,
            material: None,
            texture_path: None,
            cast_shadow: true,
            receive_shadow: true,
            pbr_material: None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub enum ProjectAssetType {
    Texture = 0,
    Material = 1,
    Mesh = 2,
    Script = 3,
}

impl Default for ProjectAssetType {
    fn default() -> Self {
        ProjectAssetType::Texture
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ProjectAsset {
    pub id: u64,
    pub name: String,
    pub asset_type: ProjectAssetType,
    pub path: String,
}

impl Default for ProjectAsset {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            asset_type: ProjectAssetType::Texture,
            path: String::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct EditorState {
    pub selected_entity_id: Option<u64>,
    pub camera_position: [f32; 3],
    pub camera_rotation: [f32; 3],
    pub game_state: String,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            selected_entity_id: None,
            camera_position: [10.0, 10.0, 10.0],
            camera_rotation: [-30.0, 45.0, 0.0],
            game_state: "Editing".to_string(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ProjectFile {
    pub version: String,
    pub name: String,
    pub path: String,
    pub created_at: DateTime<Utc>,
    pub modified_at: DateTime<Utc>,
    pub settings: ProjectSettings,
    pub entities: Vec<ProjectEntity>,
    pub assets: Vec<ProjectAsset>,
    pub scripts: Vec<String>,
    pub current_state: EditorState,
    /// 当前编辑的场景文档，相对于工程的 assets 目录。启动场景由构建设置独立决定。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_scene: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "read_voxel")]
    pub voxel: Option<hezhou_voxel::SandboxData>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "read_pixel")]
    pub pixel: Option<crate::pixel::Campaign>,
}

fn read_pixel<'de, D: serde::Deserializer<'de>>(reader: D) -> Result<Option<crate::pixel::Campaign>, D::Error> {
    let data = Option::<crate::pixel::Campaign>::deserialize(reader)?;
    if let Some(levels) = &data {
        levels.validate().map_err(serde::de::Error::custom)?;
    }
    Ok(data)
}

// Validate before replacing a live scene, including during undo and Player load.
fn read_voxel<'de, D: serde::Deserializer<'de>>(
    reader: D,
) -> Result<Option<hezhou_voxel::SandboxData>, D::Error> {
    let data = Option::<hezhou_voxel::SandboxData>::deserialize(reader)?;
    if let Some(data) = &data {
        hezhou_voxel::Sandbox::from_data(data).map_err(serde::de::Error::custom)?;
    }
    Ok(data)
}

impl ProjectFile {
    fn validate_world(&self) -> Result<(), ProjectError> {
        if self.voxel.is_some() && self.pixel.is_some() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData, "同一场景不能同时启用体素与 2D 关卡",
            ).into());
        }
        Ok(())
    }
}

impl Default for ProjectFile {
    fn default() -> Self {
        Self {
            version: "1.0".to_string(),
            name: String::new(),
            path: String::new(),
            created_at: Utc::now(),
            modified_at: Utc::now(),
            settings: ProjectSettings::default(),
            entities: Vec::new(),
            assets: Vec::new(),
            scripts: Vec::new(),
            current_state: EditorState::default(),
            active_scene: None,
            pixel: None,
            voxel: None,
        }
    }
}

pub struct Project {
    file: ProjectFile,
    /// 工程目录（用于展示、创建子目录）。
    project_path: PathBuf,
    /// 实际工程 JSON 文件路径。加载单个 .json 文件时可能不在工程目录下。
    project_file_path: PathBuf,
    /// Last observed bytes for each opened document, including inactive slots.
    revisions: HashMap<PathBuf, u64>,
    is_loaded: bool,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            file: ProjectFile::default(),
            project_path: PathBuf::new(),
            project_file_path: PathBuf::new(),
            revisions: HashMap::new(),
            is_loaded: false,
        }
    }
}

impl Project {
    pub fn new(name: String, project_path: PathBuf) -> Self {
        let now = Utc::now();
        let project_file_path = project_path.join("project.json");
        let file = ProjectFile {
            version: "1.0".to_string(),
            name,
            path: project_path.to_string_lossy().to_string(),
            created_at: now,
            modified_at: now,
            settings: ProjectSettings::default(),
            entities: Vec::new(),
            assets: Vec::new(),
            scripts: Vec::new(),
            current_state: EditorState::default(),
            active_scene: None,
            pixel: None,
            voxel: None,
        };
        
        Self {
            file,
            project_path,
            project_file_path,
            revisions: HashMap::new(),
            is_loaded: false,
        }
    }
    
    /// 在 parent_path 下创建以 name 命名的工程目录。
    /// 若调用方传入的是 .../*.json 文件路径，则直接以该文件作为工程文件，
    /// 工程目录取其父目录（兼容旧的“另存为”调用方式）。
    pub fn create_new(name: String, parent_path: PathBuf) -> Result<Self, ProjectError> {
        Self::create_with_scene(name, parent_path, None)
    }

    /// 加载工程。path 可以是工程目录（读取其中的 project.json），
    /// 也可以直接是 .json 文件路径。
    pub fn load(path: PathBuf) -> Result<Self, ProjectError> {
        let path = std::path::absolute(path)?;
        let (project_path, project_file_path) = if path.is_dir() {
            let file = path.join("project.json");
            // 兼容旧版本使用 project.project.json 作为文件名的工程。
            let file = if file.exists() {
                file
            } else {
                let legacy = path.join("project.project.json");
                if legacy.exists() { legacy } else { file }
            };
            (path, file)
        } else {
            let dir = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or_else(|| std::path::Path::new("."))
                .to_path_buf();
            (dir, path)
        };
        
        if !project_file_path.exists() {
            return Err(ProjectError::FileNotFound(project_file_path.to_string_lossy().to_string()));
        }
        
        let json = fs::read_to_string(&project_file_path)?;
        let file: ProjectFile = serde_json::from_str(&json)?;
        file.validate_world()?;
        
        let mut project = Project::new(file.name.clone(), project_path);
        project.file = file;
        project.revisions.insert(project_file_path.clone(), storage::revision(json.as_bytes()));
        project.project_file_path = project_file_path;
        project.resolve_active_scene()?;
        project.is_loaded = true;
        
        Ok(project)
    }
    
    pub fn save(&mut self) -> Result<(), ProjectError> {
        self.write_files()
    }

    pub fn get_name(&self) -> &str {
        &self.file.name
    }
    
    pub fn get_path(&self) -> &PathBuf {
        &self.project_path
    }
    
    pub fn get_entity_count(&self) -> usize {
        self.file.entities.len()
    }
    
    pub fn is_loaded(&self) -> bool {
        self.is_loaded
    }
    
    pub fn sync_to_scene(&self, scene: &mut Scene) {
        let voxel = self.file.voxel.as_ref().map(|data| {
            hezhou_voxel::Sandbox::from_data(data).expect("validated scene voxel data")
        });
        scene.clear();
        scene.set_voxel(voxel);
        scene.pixel = self.file.pixel.clone().map(crate::pixel::Stage::new);

        // 先恢复所有合法 ID，再为零或重复 ID 分配新实体，避免抢占后续合法 ID。
        // 记录每一行对应的实体；有歧义的父级引用只解析到第一次出现的合法 ID。
        let mut entities = Vec::with_capacity(self.file.entities.len());
        let mut by_id = HashMap::with_capacity(self.file.entities.len());
        for source in &self.file.entities {
            let entity = scene.spawn_with_id(source.id, source.into());
            if let Some(entity) = entity {
                by_id.insert(source.id, entity);
            }
            entities.push(entity);
        }

        for (source, entity) in self.file.entities.iter().zip(entities) {
            let entity = entity.unwrap_or_else(|| scene.spawn(source.into()));
            if let Some(parent) = source.parent_id.and_then(|id| by_id.get(&id)) {
                scene.world.set_parent(entity, Some(*parent));
            }
        }
        scene.sync_world_changes();
    }

    /// 将当前场景序列化为完整快照（含层级、组件、脚本绑定），用于撤销/重做。
    pub fn snapshot_to_json(scene: &Scene) -> Result<String, ProjectError> {
        Self::default().editing_snapshot(scene)
    }

    /// Undo/redo works across New Scene, so it must restore the document key too.
    pub fn editing_snapshot(&self, scene: &Scene) -> Result<String, ProjectError> {
        let mut snapshot = Project::new("__scene_snapshot__".to_string(), PathBuf::from("."));
        snapshot.file.active_scene.clone_from(&self.file.active_scene);
        snapshot.sync_from_scene(scene);
        Ok(serde_json::to_string(&snapshot.file)?)
    }

    pub fn restore_editing_snapshot(&mut self, json: &str, scene: &mut Scene) -> Result<(), ProjectError> {
        let file: ProjectFile = serde_json::from_str(json)?;
        file.validate_world()?;
        if let Some(key) = &file.active_scene {
            self.select_scene_file(&self.project_path.join("assets").join(key))?;
        } else if self.is_standalone() {
            self.file.active_scene = None;
        }
        let mut snapshot = Project::new(file.name.clone(), PathBuf::from("."));
        snapshot.file = file;
        snapshot.sync_to_scene(scene);
        Ok(())
    }

    /// 从快照恢复场景。替换已有实体并保留合法、唯一的实体 ID。
    /// 调用方需要重建 UI 树和脚本实例。
    pub fn restore_from_json(json: &str, scene: &mut Scene) -> Result<(), ProjectError> {
        let file: ProjectFile = serde_json::from_str(json)?;
        file.validate_world()?;
        let mut snapshot = Project::new(file.name.clone(), PathBuf::from("."));
        snapshot.file = file;
        snapshot.sync_to_scene(scene);
        Ok(())
    }

    pub fn sync_from_scene(&mut self, scene: &Scene) {
        self.file.pixel = scene.pixel.as_ref().map(|p| (*p.data).clone());
        self.file.voxel = scene.voxel().map(hezhou_voxel::Sandbox::authoring_data);
        self.file.entities.clear();
        
        for entity in scene.world.entities() {
            if let Some(name) = scene.get_entity_name(entity) {
                let transform = scene.world.get_component_ref::<LocalTransform>(entity);
                let renderable = scene.world.get_component_ref::<RenderableComponent>(entity);
                let light = scene.world.get_component_ref::<DirectionalLightComponent>(entity);
                
                let project_entity = ProjectEntity {
                    id: entity.id,
                    name: name.clone(),
                    transform: if let Some(t) = transform {
                        ProjectEntityTransform {
                            position: [t.position.x, t.position.y, t.position.z],
                            rotation: t.rotation.to_euler_degrees(),
                            scale: [t.scale.x, t.scale.y, t.scale.z],
                        }
                    } else {
                        ProjectEntityTransform::default()
                    },
                    mesh_type: if let Some(r) = renderable {
                        Self::path_to_mesh_type(&r.mesh_path)
                    } else if light.is_some() {
                        "DirectionalLight".to_string()
                    } else {
                        "None".to_string()
                    },
                    scripts: Self::collect_scripts(scene, entity),
                    components: HashMap::new(),
                    visible: renderable.map(|r| r.visible).unwrap_or(true),
                    light: light.map(|l| ProjectLight {
                        direction: [l.direction.x, l.direction.y, l.direction.z],
                        color: [l.color.x, l.color.y, l.color.z],
                        intensity: l.intensity,
                    }),
                    parent_id: scene.get_parent(entity).map(|p| p.id),
                    material: renderable.and_then(|r| r.material_path.clone()),
                    texture_path: renderable.and_then(|r| r.texture_path.clone()),
                    cast_shadow: renderable.map_or(true, |r| r.cast_shadow),
                    receive_shadow: renderable.map_or(true, |r| r.receive_shadow),
                    pbr_material: renderable.and_then(|r| r.pbr_material.clone()),
                };
                
                self.file.entities.push(project_entity);
            }
        }
        
        self.file.current_state.selected_entity_id = scene.selected_entities.first().map(|e| e.id);
        self.file.current_state.game_state = match scene.state {
            GameState::Editing => "Editing",
            GameState::Running => "Running",
            GameState::Paused => "Paused",
        }.to_string();
    }
    
    fn mesh_type_to_path(mesh_type: &str) -> String {
        match mesh_type {
            "Cube" => "builtin://cube",
            "Sphere" => "builtin://sphere",
            "Plane" => "builtin://plane",
            "Cylinder" => "builtin://cylinder",
            "Cone" => "builtin://cone",
            "Bunny" => "builtin://bunny",
            "CornellBox" => "builtin://cornell_box",
            _ => mesh_type,
        }.to_string()
    }
    
    fn path_to_mesh_type(path: &str) -> String {
        match path {
            "builtin://cube" => "Cube",
            "builtin://sphere" => "Sphere",
            "builtin://plane" => "Plane",
            "builtin://cylinder" => "Cylinder",
            "builtin://cone" => "Cone",
            "builtin://bunny" => "Bunny",
            "builtin://cornell_box" => "CornellBox",
            _ => path,
        }.to_string()
    }
    
    fn collect_scripts(scene: &Scene, entity: Entity) -> Vec<ProjectScriptBinding> {
        let bindings = scene.entity_bindings.get(&entity.id);
        if let Some(bindings) = bindings {
            bindings.iter().map(|b| ProjectScriptBinding {
                script_path: b.script_path.clone(),
                class_name: b.class_name.clone(),
                enabled: b.enabled,
            }).collect()
        } else {
            Vec::new()
        }
    }
    
    pub fn add_entity(&mut self, entity: ProjectEntity) {
        self.file.entities.push(entity);
    }
    
    pub fn remove_entity(&mut self, entity_id: u64) {
        self.file.entities.retain(|e| e.id != entity_id);
    }
    
    pub fn get_entity(&self, entity_id: u64) -> Option<&ProjectEntity> {
        self.file.entities.iter().find(|e| e.id == entity_id)
    }
    
    pub fn update_entity(&mut self, entity_id: u64, update_fn: impl FnOnce(&mut ProjectEntity)) {
        if let Some(entity) = self.file.entities.iter_mut().find(|e| e.id == entity_id) {
            update_fn(entity);
        }
    }
    
    pub fn add_asset(&mut self, asset: ProjectAsset) {
        self.file.assets.push(asset);
    }
    
    pub fn add_script(&mut self, script_path: String) {
        if !self.file.scripts.contains(&script_path) {
            self.file.scripts.push(script_path);
        }
    }
    
    pub fn get_settings(&self) -> &ProjectSettings {
        &self.file.settings
    }
    
    pub fn set_settings(&mut self, settings: ProjectSettings) {
        self.file.settings = settings;
    }
}

#[derive(Debug)]
pub enum ProjectError {
    FileNotFound(String),
    IoError(std::io::Error),
    JsonError(serde_json::Error),
}

impl From<std::io::Error> for ProjectError {
    fn from(err: std::io::Error) -> Self {
        ProjectError::IoError(err)
    }
}

impl From<serde_json::Error> for ProjectError {
    fn from(err: serde_json::Error) -> Self {
        ProjectError::JsonError(err)
    }
}

impl std::fmt::Display for ProjectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProjectError::FileNotFound(path) => write!(f, "Project file not found: {}", path),
            ProjectError::IoError(err) => write!(f, "IO error: {}", err),
            ProjectError::JsonError(err) => write!(f, "JSON error: {}", err),
        }
    }
}

pub static PROJECT_INSTANCE: std::sync::OnceLock<std::sync::Mutex<Project>> = std::sync::OnceLock::new();

pub fn get_project() -> &'static std::sync::Mutex<Project> {
    PROJECT_INSTANCE.get_or_init(|| std::sync::Mutex::new(Project::default()))
}
