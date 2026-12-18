//! Main-thread editor operations shared by both MCP bridges.
use anyhow::{ensure, Context, Result};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateProject {
    /// A single new folder under HEZHOU_MCP_WORKSPACE.
    pub name: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenProject {
    pub name: String,
    /// Set true to explicitly discard the current working scene.
    pub discard_changes: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoArgs {}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TemplateProject {
    pub name: String,
    /// Bundled IDs include empty-3d, third-person, action-sandbox and voxel-sandbox.
    pub template_id: String,
    pub discard_changes: bool,
}

type TemplateFactory = fn(&str, &str, &Path) -> Result<(), String>;
static TEMPLATE_FACTORY: std::sync::OnceLock<TemplateFactory> = std::sync::OnceLock::new();

/// Register the host's filesystem-only factory. Called on the main thread
/// with (template_id, project_name, exact_new_destination).
pub fn set_template_factory(factory: TemplateFactory) {
    let _ = TEMPLATE_FACTORY.set(factory);
}

pub(crate) fn templates_enabled() -> bool {
    TEMPLATE_FACTORY.get().is_some()
}

pub enum ProjectAction {
    Create(String),
    Open(String),
    Template { name: String, template_id: String },
    Save,
    Build,
}

// The editor polls MCP on the owning scene thread. Keep only managed handle
// identifiers here; the host releases them after the native scene borrow ends.
thread_local! {
    static RETIRED: std::cell::RefCell<Vec<(String, u64)>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub fn take_retired_instance() -> Option<(String, u64)> {
    RETIRED.with_borrow_mut(Vec::pop)
}

static SWITCH_GUARD: std::sync::OnceLock<fn() -> bool> = std::sync::OnceLock::new();
static CAMERA: Mutex<Option<[f32; 6]>> = Mutex::new(None);

/// The guard may consult managed script text. Never run it while borrowing
/// the scene, holding a project lock or polling an idle editor.
pub fn set_project_switch_guard(guard: fn() -> bool) {
    let _ = SWITCH_GUARD.set(guard);
}

pub(crate) fn check_switch(action: &ProjectAction) -> Result<()> {
    if matches!(
        action,
        ProjectAction::Create(_) | ProjectAction::Open(_) | ProjectAction::Template { .. }
    ) {
        ensure!(
            SWITCH_GUARD.get().map_or(true, |can_switch| can_switch()),
            "Save the unsaved script in the editor before switching projects"
        );
    }
    Ok(())
}

/// The managed viewport owns the orbit parameters. Applying these via its
/// normal camera path prevents the next frame from restoring an old orbit.
pub fn take_camera() -> Option<[f32; 6]> {
    CAMERA.lock().unwrap().take()
}

static PROJECT_CHANGED: AtomicBool = AtomicBool::new(false);
static SCENE_CHANGED: AtomicBool = AtomicBool::new(false);
static VOXEL_CHANGED: AtomicBool = AtomicBool::new(false);

pub(crate) fn refresh_scene() {
    SCENE_CHANGED.store(true, Ordering::Release);
}
pub(crate) fn refresh_voxel() {
    VOXEL_CHANGED.store(true, Ordering::Release);
}
pub fn take_project_refresh() -> bool {
    PROJECT_CHANGED.swap(false, Ordering::AcqRel)
}
pub fn take_scene_refresh() -> bool {
    SCENE_CHANGED.swap(false, Ordering::AcqRel)
}
pub fn take_voxel_refresh() -> bool {
    VOXEL_CHANGED.swap(false, Ordering::AcqRel)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BuildState {
    Idle,
    Queued,
    Building,
    Succeeded,
    Failed,
}

#[derive(Clone, Debug, Serialize, JsonSchema)]
pub struct BuildStatus {
    pub status: BuildState,
    pub summary: String,
}

impl BuildStatus {
    fn busy(&self) -> bool {
        matches!(self.status, BuildState::Queued | BuildState::Building)
    }

    fn start(&mut self) -> bool {
        if self.status != BuildState::Queued {
            return false;
        }
        self.status = BuildState::Building;
        true
    }
}

static BUILD: Mutex<BuildStatus> = Mutex::new(BuildStatus {
    status: BuildState::Idle,
    summary: String::new(),
});

pub(crate) fn build_status() -> BuildStatus {
    BUILD.lock().unwrap().clone()
}

pub fn take_build_request() -> bool {
    BUILD.lock().unwrap().start()
}

pub fn finish_build(success: bool, summary: String) {
    let mut build = BUILD.lock().unwrap();
    if build.status == BuildState::Building {
        build.status = if success {
            BuildState::Succeeded
        } else {
            BuildState::Failed
        };
        build.summary = summary;
    }
}

pub(crate) fn root() -> Result<PathBuf> {
    let root = std::env::var_os("HEZHOU_MCP_WORKSPACE")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(".hezhou-mcp"));
    ensure!(!root.is_symlink(), "Refusing linked HEZHOU_MCP_WORKSPACE");
    std::fs::create_dir_all(&root).context("Cannot create HEZHOU_MCP_WORKSPACE")?;
    Ok(root.canonicalize()?)
}

fn validate_name(name: &str) -> Result<()> {
    ensure!(
        !name.is_empty()
            && name.len() <= 128
            && name.trim() == name
            && !name.starts_with('.')
            && !name.ends_with('.')
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || " .-_".contains(c)),
        "Use a single workspace name without path separators or leading dots"
    );
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    ensure!(
        !matches!(stem.as_str(), "CON" | "AUX" | "NUL" | "PRN")
            && !["COM", "LPT"].iter().any(|prefix| stem
                .strip_prefix(prefix)
                .is_some_and(|tail| tail.len() == 1 && tail.as_bytes()[0].is_ascii_digit())),
        "Reserved device name"
    );
    Ok(())
}

/// Capture to a fresh file, then publish it only if the requested name is free.
pub(crate) fn screenshot(
    root: &Path,
    name: &str,
    capture: impl FnOnce(&str) -> Result<String>,
) -> Result<String> {
    validate_name(name)?;
    ensure!(
        name.ends_with(".png"),
        "Use a fresh PNG filename under HEZHOU_MCP_WORKSPACE"
    );
    let target = root.join(name);
    ensure!(
        !target.is_symlink() && !target.try_exists()?,
        "Screenshot already exists, use a new filename"
    );
    let temporary = tempfile::Builder::new().suffix(".png").tempfile_in(root)?;
    capture(
        temporary
            .path()
            .to_str()
            .context("Non-UTF8 workspace path")?,
    )?;
    ensure!(
        temporary.as_file().metadata()?.len() > 0,
        "Renderer returned no image"
    );
    temporary.persist_noclobber(&target)?;
    Ok(target.to_string_lossy().into_owned())
}

#[cfg(any(feature = "rust-bridge", feature = "ffi-bridge"))]
mod editor {
    use super::*;
    use crate::bridge::{ProjectInfo, SchemaUsize};
    use hezhou_core::{ecs::GameState, Project, Scene};

    type ProjectValidator = fn(&Project) -> Result<(), String>;
    static VALIDATOR: std::sync::OnceLock<ProjectValidator> = std::sync::OnceLock::new();

    pub fn set_project_validator(validator: ProjectValidator) {
        let _ = VALIDATOR.set(validator);
    }

    pub(crate) fn retire_bindings<'a>(
        bindings: impl Iterator<Item = &'a hezhou_core::ecs::ScriptBinding>,
    ) {
        if VALIDATOR.get().is_none() {
            return;
        }
        RETIRED.with_borrow_mut(|retired| {
            retired.extend(
                bindings
                    .filter(|binding| binding.instance_id != 0)
                    .map(|binding| (binding.class_name.clone(), binding.instance_id)),
            );
        });
    }

    pub(crate) fn require_editing(scene: &Scene) -> Result<()> {
        ensure!(
            scene.state == GameState::Editing && !scene.voxel().is_some_and(|s| s.is_playing()),
            "Stop the editor preview or use voxel_play reset before editing"
        );
        ensure!(
            !build_status().busy(),
            "A build is already pending, poll project_build_status"
        );
        Ok(())
    }

    pub(crate) fn require_plain_scene(scene: &Scene) -> Result<()> {
        ensure!(
            scene.voxel().is_none(),
            "A voxel scene requires voxel_play begin, step and reset instead of set_game_state"
        );
        ensure!(
            !build_status().busy(),
            "A build is pending, poll project_build_status"
        );
        Ok(())
    }

    #[cfg(feature = "ffi-bridge")]
    pub(crate) fn queue_camera(scene: &Scene, params: [f32; 6]) -> Result<()> {
        require_editing(scene)?;
        let [_, pitch, distance, ..] = params;
        ensure!(
            params.iter().all(|v| v.is_finite())
                && pitch.abs() <= std::f32::consts::FRAC_PI_2
                && (0.3..=80.0).contains(&distance),
            "Expected finite values, pitch in [-pi/2, pi/2] and distance in [0.3, 80]"
        );
        *CAMERA.lock().unwrap() = Some(params);
        Ok(())
    }

    pub(crate) fn info(project: &Project) -> ProjectInfo {
        ProjectInfo {
            name: project.get_name().to_owned(),
            path: project.get_path().to_string_lossy().into_owned(),
            is_loaded: project.is_loaded(),
            entity_count: SchemaUsize(project.get_entity_count()),
        }
    }

    pub(super) fn validate_directory(root: &Path, path: &Path) -> Result<()> {
        ensure!(
            !path.is_symlink()
                && path.is_dir()
                && path.canonicalize()?.parent() == Some(root)
                && path.parent().and_then(|p| p.canonicalize().ok()).as_deref() == Some(root),
            "Project must be a direct, non-linked child of HEZHOU_MCP_WORKSPACE"
        );
        for name in [
            "project.json",
            "project.project.json",
            "build.settings.json",
            "assets",
            "scripts",
            "exports",
        ] {
            let file = path.join(name);
            ensure!(!file.is_symlink(), "Refusing linked project entry {name}");
        }
        Ok(())
    }

    pub(crate) fn with_project<T>(
        project: Option<&mut Project>,
        f: impl FnOnce(&mut Project) -> Result<T>,
    ) -> Result<T> {
        if let Some(project) = project {
            f(project)
        } else {
            let mut active = hezhou_core::get_project()
                .lock()
                .map_err(|_| anyhow::anyhow!("Project state unavailable"))?;
            f(&mut active)
        }
    }

    pub(crate) fn apply(
        root: &Path,
        scene: &mut Scene,
        project: Option<&mut Project>,
        action: ProjectAction,
    ) -> Result<ProjectInfo> {
        require_editing(scene)?;
        // A host callback must never execute with the active project locked.
        let action = if let ProjectAction::Template { name, template_id } = action {
            validate_name(&name)?;
            ensure!(
                !template_id.is_empty()
                    && template_id.len() <= 128
                    && template_id
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'),
                "Expected a template ID, not a path"
            );
            let destination = root.join(&name);
            ensure!(
                !destination.is_symlink() && !destination.try_exists()?,
                "Use a fresh project name"
            );
            let factory = TEMPLATE_FACTORY
                .get()
                .context("The editor template factory is unavailable")?;
            factory(&template_id, &name, &destination).map_err(anyhow::Error::msg)?;
            ProjectAction::Open(name)
        } else {
            action
        };

        let (loaded, replace_scene) = match action {
            ProjectAction::Template { .. } => unreachable!(),
            ProjectAction::Create(name) => {
                validate_name(&name)?;
                let created = Project::create_with_scene(name, root.to_owned(), Some(scene))
                    .map_err(|e| anyhow::anyhow!("Create failed: {e}"))?;
                (created, false)
            }
            ProjectAction::Open(name) => {
                validate_name(&name)?;
                let path = root.join(name);
                validate_directory(root, &path)?;
                let loaded =
                    Project::load(path).map_err(|e| anyhow::anyhow!("Open failed: {e}"))?;
                (loaded, true)
            }
            ProjectAction::Save | ProjectAction::Build => {
                return with_project(project, |project| {
                    ensure!(
                        project.is_loaded(),
                        "No active project. Use project_create or project_open first"
                    );
                    validate_directory(root, project.get_path())?;
                    if matches!(action, ProjectAction::Build) {
                        *BUILD.lock().unwrap() = BuildStatus {
                            status: BuildState::Queued,
                            summary: project.get_path().to_string_lossy().into_owned(),
                        };
                    } else {
                        project.sync_from_scene(scene);
                        project
                            .save()
                            .map_err(|e| anyhow::anyhow!("Save failed: {e}"))?;
                    }
                    Ok(info(project))
                });
            }
        };
        // Resolve the new document slots and assets before clearing the old
        // scene. The host validator runs outside the active project mutex.
        if let Some(validate) = VALIDATOR.get() {
            validate(&loaded).map_err(anyhow::Error::msg)?;
        }
        with_project(project, |project| {
            if replace_scene {
                // Standalone bridges have no managed callback or retirement queue.
                // Save As keeps the original scene and all live handles.
                retire_bindings(scene.entity_bindings.values().flatten());
                loaded.sync_to_scene(scene);
            }
            *project = loaded;
            let _ = take_camera();
            PROJECT_CHANGED.store(true, Ordering::Release);
            Ok(info(project))
        })
    }
}

#[cfg(any(feature = "rust-bridge", feature = "ffi-bridge"))]
pub use editor::set_project_validator;
#[cfg(any(feature = "rust-bridge", feature = "ffi-bridge"))]
pub(crate) use editor::{apply, require_editing, require_plain_scene};
#[cfg(feature = "rust-bridge")]
pub(crate) use editor::{info, with_project};
#[cfg(feature = "ffi-bridge")]
pub(crate) use editor::{queue_camera, retire_bindings};

/// Re-check the selected project when the editor consumes a queued request.
/// Switching projects between the MCP poll and the export invalidates it.
#[cfg(any(feature = "rust-bridge", feature = "ffi-bridge"))]
pub fn build_allowed(path: &Path) -> bool {
    let Ok(workspace) = root() else { return false };
    if editor::validate_directory(&workspace, path).is_err() {
        return false;
    }
    let active = build_status();
    !active.busy()
        || matches!(
            (path.canonicalize(), Path::new(&active.summary).canonicalize()),
            (Ok(current), Ok(queued)) if current == queued
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_new_local_png_names_can_be_published() {
        let root = tempfile::tempdir().unwrap();
        for name in [
            "",
            "..",
            "../x",
            "/other.png",
            r"a\b.png",
            "NUL.png",
            "x.png:stream",
            "project.json",
        ] {
            assert!(screenshot(root.path(), name, |_| panic!(
                "invalid request reached renderer"
            ))
            .is_err());
        }
        let filename = screenshot(root.path(), "图 1.png", |name| {
            std::fs::write(name, b"test")?;
            Ok(name.to_string())
        })
        .unwrap();
        assert!(screenshot(root.path(), "图 1.png", |_| panic!()).is_err());
        assert_eq!(std::fs::read(filename).unwrap(), b"test");
    }

    #[cfg(all(unix, any(feature = "rust-bridge", feature = "ffi-bridge")))]
    #[test]
    fn linked_projects_and_outputs_are_refused_before_writing() {
        use std::os::unix::fs::symlink;
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().canonicalize().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let project = root.join("alias");
        symlink(outside.path(), &project).unwrap();
        assert!(editor::validate_directory(&root, &project).is_err());
        symlink(outside.path().join("result.png"), root.join("out.png")).unwrap();
        assert!(screenshot(&root, "out.png", |_| panic!("capture should be blocked")).is_err());
        let real = root.join("real");
        std::fs::create_dir(&real).unwrap();
        symlink(outside.path(), real.join("exports")).unwrap();
        assert!(editor::validate_directory(&root, &real).is_err());
    }

    #[cfg(feature = "ffi-bridge")]
    #[test]
    fn camera_request_is_consumed_once_and_blocked_during_previews() {
        use hezhou_core::{ecs::GameState, Scene};
        use serde_json::json;
        let mut scene = Scene::new();
        let orbit = [0.6, 0.45, 12., -1., 7., 0.];
        queue_camera(&scene, orbit).unwrap();
        for (index, invalid) in [
            (0, f32::NAN),
            (1, 2.),
            (2, 0.1),
            (2, 81.),
            (5, f32::INFINITY),
        ] {
            let mut params = orbit;
            params[index] = invalid;
            assert!(queue_camera(&scene, params).is_err());
        }
        assert_eq!(take_camera(), Some(orbit));
        assert_eq!(take_camera(), None);
        let state = scene
            .voxel_command(json!({"op":"create","seed":1}))
            .unwrap();
        let preview = scene
            .voxel_command(json!({"op":"begin","expected_revision":state["revision"]}))
            .unwrap();
        assert!(queue_camera(&scene, orbit).is_err());
        scene.set_state(GameState::Running);
        for op in ["reset", "step"] {
            let request = json!({"op":op,"expected_revision":preview["revision"]});
            assert!(crate::voxel::dispatch(&mut scene, request).is_err());
        }
        let inspected = crate::voxel::dispatch(&mut scene, json!({"op":"inspect"})).unwrap();
        assert_eq!(inspected["revision"], preview["revision"]);
        assert_eq!(take_camera(), None);
    }

    #[test]
    fn build_is_dispatched_once() {
        let mut status = BuildStatus {
            status: BuildState::Queued,
            summary: String::new(),
        };
        assert!(status.start());
        assert!(status.busy());
        assert!(!status.start());
    }
}
