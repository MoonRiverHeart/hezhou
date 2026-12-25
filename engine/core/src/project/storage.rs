//! Project document plus its active scene. The build entry is only an initial
//! choice for legacy documents: changing it must never redirect Ctrl+S.
use super::{Project, ProjectError, ProjectFile};
use crate::Scene;
use serde_json::Value;
use std::{
    collections::HashMap,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, ErrorKind, Write},
    path::{Component, Path, PathBuf},
};
use tempfile::NamedTempFile;

const DEFAULT_SCENE: &str = "scenes/main.scene";

// Process-local optimistic concurrency check. No fingerprint is serialized.
pub(super) fn revision(bytes: &[u8]) -> u64 {
    let mut hash = DefaultHasher::new();
    bytes.hash(&mut hash);
    hash.finish()
}

fn invalid(reason: &str) -> ProjectError {
    io::Error::new(ErrorKind::InvalidInput, reason).into()
}

fn valid_part(name: &str) -> bool {
    !name.trim().is_empty() && name != "." && name != ".." && !name.contains(['/', '\\', ':', '\0'])
}

fn check_scene_key(key: &str) -> Result<(), ProjectError> {
    let lower = key.to_ascii_lowercase();
    if !key.split('/').all(valid_part)
        || ![".scene", ".hzscene", ".hezhou"]
            .iter()
            .any(|suffix| lower.ends_with(suffix))
    {
        return Err(invalid("场景必须是 assets 目录内的相对场景路径"));
    }
    Ok(())
}

impl Project {
    /// Save As prepares the current scene before publishing a new document.
    /// Never replace a pre-existing folder, legacy file or standalone JSON.
    pub fn create_with_scene(
        name: String,
        parent: PathBuf,
        scene: Option<&Scene>,
    ) -> Result<Self, ProjectError> {
        if !valid_part(&name) {
            return Err(invalid("工程名必须是单一的目录名"));
        }
        let parent = std::path::absolute(parent)?;
        let standalone = !parent.is_dir()
            && parent
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("json"));
        let mut project = if standalone {
            let dir = parent.parent().ok_or_else(|| invalid("工程路径无效"))?;
            fs::create_dir_all(dir)?;
            let mut project = Self::new(name, dir.to_owned());
            project.project_file_path = parent;
            project
        } else {
            fs::create_dir_all(&parent)?;
            let dir = parent.join(&name);
            fs::create_dir(&dir)?;
            for child in [
                "assets/textures",
                "assets/materials",
                "assets/meshes",
                "assets/scripts",
                "assets/scenes",
                "scripts",
                "settings",
            ] {
                fs::create_dir_all(dir.join(child))?;
            }
            Self::new(name, dir)
        };
        if !project.is_standalone() {
            project.file.active_scene = Some(DEFAULT_SCENE.into());
        }
        if let Some(scene) = scene {
            project.sync_from_scene(scene);
        }
        project.write_files()?;
        project.is_loaded = true;
        Ok(project)
    }

    pub(super) fn is_standalone(&self) -> bool {
        !matches!(
            self.project_file_path.file_name().and_then(|s| s.to_str()),
            Some("project.json" | "project.project.json")
        )
    }

    pub(super) fn resolve_active_scene(&mut self) -> Result<(), ProjectError> {
        // 独立快照保持单文件语义，避免把其他工程的场景链接带到新目录。
        if self.is_standalone() {
            self.file.active_scene = None;
            return Ok(());
        }
        let legacy = self.file.active_scene.is_none();
        if legacy {
            // 旧版 Ctrl+S 只保存 project.json。首次打开保留其中可能比资产新的编辑。
            let settings = self.project_path.join("build.settings.json");
            let key = if settings.try_exists()? {
                let build: Value = serde_json::from_slice(&fs::read(settings)?)?;
                build["start_scene"]
                    .as_str()
                    .unwrap_or_default()
                    .trim()
                    .to_owned()
            } else {
                String::new()
            };
            let key = if key.is_empty() {
                DEFAULT_SCENE.to_owned()
            } else {
                key
            };
            check_scene_key(&key)?;
            self.file.active_scene = Some(key);
        }
        if let Some(path) = self.active_scene_path_checked()? {
            if legacy && !path.try_exists()? {
                return Ok(());
            }
            let raw = fs::read(&path)?;
            let active: ProjectFile = serde_json::from_slice(&raw)?;
            active.validate_world()?;
            self.revisions.insert(path, revision(&raw));
            // Existing scene files are authoritative unless a legacy editor
            // has actually saved a newer snapshot in project.json.
            if !legacy || active.modified_at >= self.file.modified_at {
                self.file.entities = active.entities;
                self.file.pixel = active.pixel;
                self.file.voxel = active.voxel;
                self.file.current_state = active.current_state;
            }
        }
        Ok(())
    }

    /// Only a scene under the project's asset directory has a scene key.
    pub fn active_scene_path(&self) -> Option<PathBuf> {
        self.file
            .active_scene
            .as_ref()
            .map(|key| self.project_path.join("assets").join(key))
    }

    /// A standalone JSON is its own document until the user selects a scene.
    pub fn editing_document_path(&self) -> Option<PathBuf> {
        self.active_scene_path().or_else(|| {
            (self.is_loaded && self.is_standalone()).then(|| self.project_file_path.clone())
        })
    }

    /// Record a successfully parsed file, even when opening a non-active tab.
    pub fn observe_scene_file(&mut self, path: &Path, bytes: &[u8]) -> Result<(), ProjectError> {
        let key = self.scene_key(path)?;
        self.revisions
            .insert(self.project_path.join("assets").join(key), revision(bytes));
        Ok(())
    }

    pub fn select_scene_file(&mut self, path: &Path) -> Result<(), ProjectError> {
        self.file.active_scene = if self.is_standalone() && path == self.project_file_path {
            None
        } else {
            Some(self.scene_key(path)?)
        };
        Ok(())
    }

    pub fn scene_key(&self, path: &Path) -> Result<String, ProjectError> {
        let root = self.project_path.join("assets");
        let absolute = std::path::absolute(path)?;
        let relative = absolute
            .strip_prefix(&root)
            .map_err(|_| invalid("场景不属于当前工程"))?;
        let mut parts = Vec::new();
        for part in relative.components() {
            let Component::Normal(part) = part else {
                return Err(invalid("场景路径无效"));
            };
            parts.push(part.to_str().ok_or_else(|| invalid("场景路径不是 UTF-8"))?);
        }
        let key = parts.join("/");
        check_scene_key(&key)?;
        self.check_scene_location(&key)?;
        Ok(key)
    }

    fn active_scene_path_checked(&self) -> Result<Option<PathBuf>, ProjectError> {
        if let Some(key) = &self.file.active_scene {
            check_scene_key(key)?;
            self.check_scene_location(key)?;
        }
        Ok(self.active_scene_path())
    }

    fn check_scene_location(&self, key: &str) -> Result<(), ProjectError> {
        let mut path = self.project_path.clone();
        for part in std::iter::once("assets").chain(key.split('/')) {
            path.push(part);
            match fs::symlink_metadata(&path) {
                Ok(meta) if meta.file_type().is_symlink() => {
                    return Err(invalid("场景路径不能指向符号链接"))
                }
                Ok(_) => (),
                Err(e) if e.kind() == ErrorKind::NotFound => break,
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    }

    pub(super) fn write_files(&mut self) -> Result<(), ProjectError> {
        let scene_path = self.active_scene_path_checked()?;
        let modified = chrono::Utc::now();
        let mut data = serde_json::to_value(&self.file)?;
        data["modified_at"] = serde_json::to_value(modified)?;
        let prepare = |path: &Path, scene| {
            StagedFile::prepare(path, &data, self.revisions.get(path).copied(), scene)
        };
        // A standalone snapshot has no project index. Saving a different
        // document must never replace the snapshot originally opened.
        if let Some(path) = scene_path.as_ref().filter(|_| self.is_standalone()) {
            let scene = prepare(path, true)?;
            let revision = scene.revision;
            scene.commit()?;
            self.revisions.insert(path.clone(), revision);
            self.file.modified_at = modified;
            return Ok(());
        }
        let project = prepare(&self.project_file_path, false)?;
        let project_revision = project.revision;
        if let Some(path) = scene_path {
            let scene = prepare(&path, true)?;
            let scene_revision = scene.revision;
            publish(project, scene)?;
            self.revisions.insert(path, scene_revision);
        } else {
            project.commit()?;
        }
        self.revisions
            .insert(self.project_file_path.clone(), project_revision);
        self.file.modified_at = modified;
        Ok(())
    }
}

// Keep extension metadata, including unknown fields inside transforms, while
// using the new entity list (deleted entities must never be merged back).
fn preserve_extensions(new: &mut Value, old: &Value) {
    if let (Some(dst), Some(src)) = (new.as_object_mut(), old.as_object()) {
        for (key, value) in src {
            if let Some(child) = dst.get_mut(key) {
                preserve_extensions(child, value);
            } else {
                dst.insert(key.clone(), value.clone());
            }
        }
    }
}

fn document(mut data: Value, old: Option<&[u8]>, scene: bool) -> Result<Value, ProjectError> {
    if let Some(bytes) = old {
        let mut existing: Value = serde_json::from_slice(bytes)?;
        // This is an owned scene field, not an extension. Never resurrect a
        // detached world when preserving metadata from the previous document.
        if let Some(object) = existing.as_object_mut() {
            object.remove("pixel");
            object.remove("voxel");
        }
        let rows = existing["entities"]
            .as_array()
            .ok_or_else(|| invalid("目标不是场景或工程文档"))?;
        let previous: HashMap<_, _> = rows
            .iter()
            .filter_map(|row| Some((row["id"].as_u64()?, row)))
            .collect();
        // Entity IDs are local to a scene. Do not copy extension components
        // across different edited scenes that happen to use the same IDs.
        let same_scene = scene
            || existing["active_scene"].is_null()
            || existing["active_scene"] == data["active_scene"];
        if let Some(entities) = data["entities"].as_array_mut().filter(|_| same_scene) {
            for entity in entities {
                if let Some(row) = entity["id"].as_u64().and_then(|id| previous.get(&id)) {
                    preserve_extensions(entity, row);
                }
            }
        }
        if scene {
            // Preserve the scene's own title, settings, scripts and assets.
            let mut merged = existing;
            if let Some(pixel) = data.get_mut("pixel") {
                merged["pixel"] = pixel.take();
            }
            if let Some(voxel) = data.get_mut("voxel") {
                merged["voxel"] = voxel.take();
            }
            for key in ["entities", "current_state", "modified_at"] {
                preserve_extensions(&mut data[key], &merged[key]);
                merged[key] = data[key].take();
            }
            data = merged;
        } else {
            preserve_extensions(&mut data, &existing);
        }
    }
    if scene {
        data.as_object_mut().unwrap().remove("active_scene");
    }
    Ok(data)
}

struct StagedFile {
    path: PathBuf,
    temp: NamedTempFile,
    rollback: Option<NamedTempFile>,
    existed: bool,
    revision: u64,
}

fn stage(path: &Path, bytes: &[u8]) -> io::Result<NamedTempFile> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::from(ErrorKind::InvalidInput))?;
    fs::create_dir_all(dir)?;
    let mut temp = NamedTempFile::new_in(dir)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    Ok(temp)
}

impl StagedFile {
    fn prepare(
        path: &Path,
        data: &Value,
        expected: Option<u64>,
        scene: bool,
    ) -> Result<Self, ProjectError> {
        let previous = match fs::symlink_metadata(path) {
            Ok(_) if expected.is_none() => {
                return Err(io::Error::from(ErrorKind::AlreadyExists).into())
            }
            Ok(meta) if !meta.is_file() || meta.permissions().readonly() => {
                return Err(invalid("保存目标不是可写文件"))
            }
            Ok(_) => Some(fs::read(path)?),
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        };
        if previous.as_deref().map(revision) != expected {
            return Err(invalid("文件在外部已更改，请重新加载或另存为"));
        }
        let merged = document(data.clone(), previous.as_deref(), scene)?;
        let bytes = serde_json::to_vec_pretty(&merged)?;
        let temp = stage(path, &bytes)?;
        let rollback = if scene {
            previous
                .as_deref()
                .map(|bytes| stage(path, bytes))
                .transpose()?
        } else {
            None
        };
        Ok(Self {
            path: path.into(),
            temp,
            rollback,
            existed: previous.is_some(),
            revision: revision(&bytes),
        })
    }

    fn commit(self) -> io::Result<()> {
        if self.existed {
            self.temp.persist(&self.path)?;
        } else {
            self.temp.persist_noclobber(&self.path)?;
        }
        Ok(())
    }
}

// Both payloads and any rollback copy are completely written before replacing
// either target. The project is the final commit point.
fn publish(project: StagedFile, mut scene: StagedFile) -> io::Result<()> {
    let previous = scene.rollback.take();
    let path = scene.path.clone();
    scene.commit()?;
    if let Err(error) = project.commit() {
        if let Some(rollback) = previous {
            if let Err(failed) = rollback.persist(&path) {
                let location = failed.file.path().display().to_string();
                let _ = failed.file.keep();
                return Err(io::Error::other(format!(
                    "工程保存失败，旧场景备份位于 {location}: {}",
                    failed.error
                )));
            }
        } else {
            fs::remove_file(path)?;
        }
        return Err(error);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_second_publish_restores_exact_scene_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("main.scene");
        let project_path = dir.path().join("project.json");
        let original = b"{ \"name\":\"stays unchanged\", \"entities\":[] }\n";
        fs::write(&path, original).unwrap();
        let doc = serde_json::to_value(ProjectFile::default()).unwrap();
        let project = StagedFile::prepare(&project_path, &doc, None, false).unwrap();
        let scene = StagedFile::prepare(&path, &doc, Some(revision(original)), true).unwrap();
        // Simulate another save-as claiming our name after staging.
        fs::write(&project_path, b"other project").unwrap();
        assert!(publish(project, scene).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(fs::read(&project_path).unwrap(), b"other project");
        assert_eq!(dir.path().read_dir().unwrap().count(), 2);
    }
}
