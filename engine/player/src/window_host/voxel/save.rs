//! Separate authoring data, interactive saves and replay scratch space.
use crate::{builder::checksum_bytes, manifest::PlayerManifest, runtime::default_log_dir};
use hezhou_voxel::{Sandbox, SandboxData};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

const VERSION: u32 = 1;
const MAX_SAVE_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct Save {
    version: u32,
    scene: String,
    sandbox: SandboxData,
}

pub(super) struct Slot {
    pub path: PathBuf,
    scene: String,
    seed: u32,
}

impl Slot {
    pub fn new(manifest: &PlayerManifest, sandbox: &Sandbox, replay: bool) -> Self {
        // No raw manifest strings become path components. Moving the executable
        // keeps saves valid. Changing the initial world or scene isolates them.
        let initial = (
            &manifest.product_name,
            &manifest.start_scene,
            sandbox.data(),
        );
        let scene = checksum_bytes(&serde_json::to_vec(&initial).expect("serializable scene"))
            .replace(':', "-");
        let path = default_log_dir(&manifest.product_name)
            .with_file_name("saves")
            .join(&scene)
            .join(if replay { "replay.json" } else { "slot-1.json" });
        Self {
            path,
            scene,
            seed: sandbox.world.seed(),
        }
    }

    pub fn write(&self, sandbox: &Sandbox) -> Result<(), String> {
        let dir = self.path.parent().ok_or("无效的存档路径")?;
        if !dir.is_absolute() {
            return Err("用户数据目录必须为绝对路径".into());
        }
        let data = Save {
            version: VERSION,
            scene: self.scene.clone(),
            sandbox: sandbox.data(),
        };
        let bytes = serde_json::to_vec(&data).map_err(|e| e.to_string())?;
        if bytes.len() as u64 > MAX_SAVE_BYTES {
            return Err("世界数据过大".into());
        }
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let mut temp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
        temp.write_all(&bytes).map_err(|e| e.to_string())?;
        temp.as_file().sync_all().map_err(|e| e.to_string())?;
        temp.persist(&self.path).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn restore(&self, sandbox: &mut Sandbox) -> Result<(), String> {
        let data: Save = read_json(&self.path, MAX_SAVE_BYTES)?;
        if data.version != VERSION
            || data.scene != self.scene
            || data.sandbox.world.seed != self.seed
        {
            return Err("存档版本或场景不匹配".into());
        }
        data.sandbox.avatar.as_ref().ok_or("存档缺少角色")?;
        let restored = Sandbox::from_data(&data.sandbox)?;
        *sandbox = restored;
        Ok(())
    }
}

pub(super) fn read_json<T: serde::de::DeserializeOwned>(
    path: &Path,
    max_bytes: u64,
) -> Result<T, String> {
    use std::io::Read;
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("需要普通文件".into());
    }
    let mut bytes = Vec::new();
    file.take(max_bytes + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > max_bytes {
        return Err("文件过大".into());
    }
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_both_world_and_inventory_and_keeps_session_intact_on_error() {
        let dir = tempfile::tempdir().unwrap();
        let slot = Slot {
            path: dir.path().join("test.json"),
            scene: "demo".into(),
            seed: 3,
        };
        let mut sandbox = Sandbox::new(3);
        sandbox.world.set([1, 8, 1], 4);
        sandbox.avatar.inventory[4] = 13;
        slot.write(&sandbox).unwrap();
        sandbox.world.set([1, 8, 1], 0);
        sandbox.avatar.inventory[4] = 0;
        slot.restore(&mut sandbox).unwrap();
        assert_eq!(sandbox.world.get([1, 8, 1]), 4);
        assert_eq!(sandbox.avatar.inventory[4], 13);

        sandbox.avatar.inventory[4] = 17;
        let other = Slot {
            path: slot.path.clone(),
            scene: "different".into(),
            seed: 3,
        };
        assert!(other.restore(&mut sandbox).is_err());
        assert_eq!(sandbox.avatar.inventory[4], 17);
        fs::write(&slot.path, "{").unwrap();
        assert!(slot.restore(&mut sandbox).is_err());
        assert_eq!(sandbox.avatar.inventory[4], 17);
        slot.write(&sandbox).unwrap();
        slot.restore(&mut sandbox).unwrap();
        assert_eq!(sandbox.avatar.inventory[4], 17);
    }
}
