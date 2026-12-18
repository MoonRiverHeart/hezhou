//! 同一帧中的光栅和光追共享源路径解析，按工程或 Player 资产清单定位。
use std::{
    collections::HashMap,
    path::{Component, Path, PathBuf},
    time::SystemTime,
};

#[derive(Default)]
pub struct AssetSources {
    root: PathBuf,
    packaged: Option<HashMap<String, String>>,
}

impl AssetSources {
    pub fn project(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            packaged: None,
        }
    }

    pub fn packaged(root: &Path, outputs: HashMap<String, String>) -> Self {
        Self {
            root: root.to_owned(),
            packaged: Some(outputs),
        }
    }

    pub fn project_root(&self) -> Option<&Path> {
        self.packaged.is_none().then_some(&self.root)
    }

    pub fn resolve(&self, key: &str) -> Result<PathBuf, String> {
        let key = key
            .strip_prefix("asset://")
            .or_else(|| key.strip_prefix("custom://"))
            .unwrap_or(key)
            .replace('\\', "/");
        let Some(outputs) = &self.packaged else {
            return Ok(self.root.join(key));
        };
        // 包内禁止回退到编辑器绝对路径或通过符号链接跳出资产目录。
        let relative = key.strip_prefix("assets/").unwrap_or(&key);
        let output = outputs.get(&key).or_else(|| {
            if relative == key {
                outputs.get(&format!("assets/{relative}"))
            } else {
                outputs.get(relative)
            }
        });
        let path = output.map(String::as_str).unwrap_or(relative);
        if !Path::new(path)
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
        {
            return Err("包内资源必须使用资产相对路径".into());
        }
        let root = self.root.canonicalize().map_err(|e| e.to_string())?;
        let file = root.join(path).canonicalize().map_err(|e| e.to_string())?;
        if !file.starts_with(root) {
            return Err("资源位于包外".into());
        }
        Ok(file)
    }
}

/// 文件被替换时即使纹理路径没有改变，也要重新采样并清除累积。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AssetVersion {
    path: PathBuf,
    modified: Option<SystemTime>,
    size: u64,
}

impl AssetVersion {
    pub fn new(path: PathBuf) -> Self {
        let metadata = std::fs::metadata(&path).ok();
        Self {
            path,
            modified: metadata.as_ref().and_then(|m| m.modified().ok()),
            size: metadata.map_or(0, |m| m.len()),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn changed(&self) -> bool {
        let Ok(meta) = std::fs::metadata(&self.path) else {
            return true;
        };
        meta.len() != self.size || meta.modified().ok() != self.modified
    }
}
