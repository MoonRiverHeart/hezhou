use hezhou_core::ecs::primitives::IndexedMesh;
use std::sync::Arc;

/// CPU 侧与拾取、光追共享的索引网格。
pub struct ObjMeshData {
    pub mesh: Arc<IndexedMesh>,
    pub name: String,
}

impl std::ops::Deref for ObjMeshData {
    type Target = IndexedMesh;

    fn deref(&self) -> &Self::Target {
        &self.mesh
    }
}

pub fn load_obj_file(path: &str) -> Result<ObjMeshData, String> {
    let (name, mesh) = hezhou_render_pipeline::scene_draw::load_obj_mesh(path)?;
    Ok(ObjMeshData { name, mesh })
}

/// 解析mesh_path获取自定义mesh路径
/// "asset://path/to/model.obj" → "path/to/model.obj"
/// "builtin://cube" 等 → None (使用primitive)
pub fn extract_custom_mesh_path(mesh_path: &str) -> Option<String> {
    if mesh_path.starts_with("asset://") {
        Some(mesh_path[8..].to_string())
    } else {
        None
    }
}

/// 判断mesh_path是否是自定义mesh
pub fn is_custom_mesh(mesh_path: &str) -> bool {
    mesh_path.starts_with("asset://")
}
