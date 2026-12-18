//! The editor owns one mutable scene. Slots are snapshots. A document key is
//! an absolute path for the UI; the project persists only an asset-relative key.
use super::{editor_scene_mut, read_c_string, Scene, SceneManager};
use hezhou_core::{get_project, Project, ProjectError};
use hezhou_dfx::*;
use std::{
    cell::RefCell,
    ffi::{c_char, c_void, CString},
    path::Path,
};

#[derive(Default)]
struct Documents {
    slots: SceneManager,
    // A file explicitly reloaded over the active slot must win the next switch.
    reloaded: Option<String>,
}

thread_local! {
    static DOCUMENTS: RefCell<Documents> = RefCell::default();
}

pub(super) fn reset() {
    DOCUMENTS.with_borrow_mut(|docs| *docs = Documents::default());
}

/// Project tests open and remove a temporary project. Neither its path nor
/// its scene history should leak into the user's editor session.
pub(crate) fn with_startup_documents<T>(check: impl FnOnce() -> T) -> T {
    let previous = DOCUMENTS.take();
    let result = check();
    DOCUMENTS.set(previous);
    result
}

pub(super) fn read<T>(f: impl FnOnce(&SceneManager) -> T) -> T {
    DOCUMENTS.with_borrow(|docs| f(&docs.slots))
}

fn active_key(project: &Project) -> Option<String> {
    project
        .editing_document_path()
        .map(|path| path.to_string_lossy().replace('\\', "/"))
}

fn install_project(result: Result<Project, ProjectError>) -> bool {
    let project = match result {
        Ok(project) => project,
        Err(error) => {
            dfx_error!("Project", "工程操作失败，保留当前工程: {}", error);
            return false;
        }
    };
    if !activate_document_slots(&project) {
        return false;
    }
    *get_project().lock().unwrap() = project;
    true
}

pub(crate) fn activate_document_slots(project: &Project) -> bool {
    let mut docs = Documents::default();
    if let Some(key) = active_key(project) {
        docs.slots.load_scene_from_project(&key, project);
        if docs.slots.switch_to(&key).is_err() {
            return false;
        }
    }
    if let Err(error) = super::super::audio_asset_ffi::open_project_assets(project.get_path()) {
        dfx_error!("Project", "{}", error);
        return false;
    }
    DOCUMENTS.with_borrow_mut(|state| *state = docs);
    true
}

pub(crate) extern "C" fn project_create_new(name: *const c_char, parent: *const c_char) -> bool {
    let (Some(name), Some(parent)) = (read_c_string(name), read_c_string(parent)) else {
        return false;
    };
    let scene = editor_scene_mut();
    install_project(Project::create_with_scene(
        name,
        parent.into(),
        scene.as_deref(),
    ))
}

pub(crate) extern "C" fn project_load(path: *const c_char) -> bool {
    let Some(path) = read_c_string(path) else {
        return false;
    };
    install_project(Project::load(path.into()))
}

pub(crate) extern "C" fn scene_snapshot_json(scene: *const c_void) -> *mut c_char {
    let Some(scene) = (unsafe { scene.cast::<Scene>().as_ref() }) else {
        return std::ptr::null_mut();
    };
    get_project()
        .lock()
        .unwrap()
        .editing_snapshot(scene)
        .ok()
        .and_then(|s| CString::new(s).ok())
        .map_or(std::ptr::null_mut(), CString::into_raw)
}

pub(crate) extern "C" fn scene_restore_json(scene: *mut c_void, json: *const c_char) -> bool {
    let Some(scene) = (unsafe { scene.cast::<Scene>().as_mut() }) else {
        return false;
    };
    let Some(json) = read_c_string(json) else {
        return false;
    };
    let mut project = get_project().lock().unwrap();
    let previous = active_key(&project);
    if let Err(error) = project.restore_editing_snapshot(&json, scene) {
        dfx_error!("Project", "恢复场景文档失败: {}", error);
        return false;
    }
    let Some(key) = active_key(&project) else {
        return true;
    };
    if previous.as_deref() == Some(&key) {
        return true;
    }
    DOCUMENTS.with_borrow_mut(|docs| {
        docs.reloaded = None;
        docs.slots.load_scene_from_project_json(&key, &json).is_ok()
            && docs.slots.switch_to(&key).is_ok()
    })
}

pub(super) fn save_current(name: &str) -> i32 {
    let Some(scene) = editor_scene_mut() else {
        return -1;
    };
    DOCUMENTS.with_borrow_mut(|docs| {
        if let Err(error) = snapshot(&mut docs.slots, name, scene) {
            dfx_error!("SceneManager", "保存场景槽失败: {}", error);
            return -1;
        }
        if docs.slots.current_name().is_none()
            && !get_project().lock().unwrap().is_loaded()
            && docs.slots.switch_to(name).is_err()
        {
            return -1;
        }
        0
    })
}

fn snapshot(
    mgr: &mut SceneManager,
    name: &str,
    scene: &Scene,
) -> Result<(), hezhou_core::SceneError> {
    mgr.load_scene_from_project_json(name, &Project::snapshot_to_json(scene)?)
}

pub(super) fn load_file(name: &str, path: &str) -> i32 {
    {
        let project = get_project().lock().unwrap();
        if project.is_loaded() {
            match (
                project.scene_key(Path::new(path)),
                project.scene_key(Path::new(name)),
            ) {
                (Ok(selected), Ok(key)) if selected == key => (),
                _ => {
                    dfx_error!("SceneManager", "只能打开当前工程 assets 内的场景: {}", path);
                    return -1;
                }
            }
        }
    }
    let json = match std::fs::read_to_string(path) {
        Ok(json) => json,
        Err(error) => {
            dfx_error!("SceneManager", "场景读取失败（{}）: {}", path, error);
            return -1;
        }
    };
    DOCUMENTS.with_borrow_mut(|docs| {
        if let Err(error) = docs.slots.load_scene_from_project_json(name, &json) {
            dfx_error!("SceneManager", "场景解析失败（{}）: {}", path, error);
            return -1;
        }
        let mut project = get_project().lock().unwrap();
        if project.is_loaded()
            && project
                .observe_scene_file(Path::new(path), json.as_bytes())
                .is_err()
        {
            return -1;
        }
        if docs.slots.current_name() == Some(name) {
            docs.reloaded = Some(name.to_owned());
        }
        0
    })
}

pub(super) fn switch(name: &str) -> i32 {
    let Some(scene) = editor_scene_mut() else {
        return -1;
    };
    let mut project = get_project().lock().unwrap();
    DOCUMENTS.with_borrow_mut(|docs| match docs.switch(name, scene, &mut project) {
        Ok(()) => 0,
        Err(error) => {
            dfx_error!("SceneManager", "切换场景失败（{}）: {}", name, error);
            -1
        }
    })
}

impl Documents {
    fn switch(
        &mut self,
        name: &str,
        scene: &mut Scene,
        project: &mut Project,
    ) -> Result<(), hezhou_core::SceneError> {
        let current = self.slots.current_name().map(str::to_owned);
        let replacing = self.reloaded.as_deref() == Some(name);
        if current.as_deref() == Some(name) && !replacing {
            return Ok(());
        }
        let target = self
            .slots
            .scene(name)
            .ok_or_else(|| hezhou_core::SceneError::NotFound(name.to_owned()))?;
        let json = Project::snapshot_to_json(target)?;
        if let Some(old) = current.as_deref().filter(|&key| key != name) {
            snapshot(&mut self.slots, old, scene)?;
        } else {
            // Keep an in-memory copy even on first load or explicit reload.
            let mut i = 1;
            loop {
                let backup = if project.is_loaded() {
                    project
                        .get_path()
                        .join(format!("assets/scenes/Recovered-{i}.scene"))
                } else {
                    format!("Recovered-{i}").into()
                };
                let key = backup.to_string_lossy().replace('\\', "/");
                if !self.slots.is_loaded(&key) && !backup.exists() {
                    snapshot(&mut self.slots, &key, scene)?;
                    break;
                }
                i += 1;
            }
        }
        if project.is_loaded() {
            project.select_scene_file(Path::new(name))?;
        }
        Project::restore_from_json(&json, scene)?;
        self.slots.switch_to(name)?;
        self.reloaded = None;
        Ok(())
    }
}

pub(super) fn unload(name: &str) -> i32 {
    DOCUMENTS.with_borrow_mut(|docs| {
        if docs.reloaded.as_deref() == Some(name) {
            docs.reloaded = None;
        }
        if docs.slots.unload_scene(name).is_ok() {
            0
        } else {
            -1
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named_cube(name: &str) -> Scene {
        let mut scene = Scene::new();
        let cube = scene.create_cube();
        scene.set_entity_name(cube, name.into());
        scene
    }

    fn cube_name(scene: &Scene) -> &str {
        scene.get_entity_name(scene.get_root_entities()[0]).unwrap()
    }

    #[test]
    fn first_load_and_same_slot_reload_keep_the_file_and_previous_edits_separate() {
        let mut project = Project::default();
        let mut docs = Documents::default();
        let mut scene = named_cube("previous");
        docs.slots.load_scene("main", named_cube("file"));
        docs.switch("main", &mut scene, &mut project).unwrap();
        assert_eq!(cube_name(&scene), "file");
        assert_eq!(
            cube_name(docs.slots.scene("Recovered-1").unwrap()),
            "previous"
        );
        docs.slots.load_scene("main", named_cube("new version"));
        docs.reloaded = Some("main".into());
        docs.switch("main", &mut scene, &mut project).unwrap();
        assert_eq!(cube_name(&scene), "new version");
        docs.switch("Recovered-2", &mut scene, &mut project)
            .unwrap();
        assert_eq!(cube_name(&scene), "file");
    }

    #[test]
    fn project_slot_switch_updates_the_destination_without_touching_the_entry_scene() {
        let tmp = tempfile::tempdir().unwrap();
        let mut scene = named_cube("start");
        let mut project =
            Project::create_with_scene("A".into(), tmp.path().into(), Some(&scene)).unwrap();
        let entry = project.active_scene_path().unwrap();
        let old = std::fs::read(&entry).unwrap();
        let mut docs = Documents::default();
        let first = active_key(&project).unwrap();
        docs.slots.load_scene_from_project(&first, &project);
        docs.slots.switch_to(&first).unwrap();
        let next = project.get_path().join("assets/B/main.scene");
        let key = next.to_str().unwrap();
        docs.slots.load_scene(key, named_cube("second"));
        docs.switch(key, &mut scene, &mut project).unwrap();
        project.sync_from_scene(&scene);
        project.save().unwrap();
        assert_eq!(project.active_scene_path().unwrap(), next);
        assert_eq!(std::fs::read(&entry).unwrap(), old);
        assert_eq!(cube_name(&scene), "second");
        docs.switch(&first, &mut scene, &mut project).unwrap();
        assert_eq!(cube_name(&scene), "start");
    }
}
