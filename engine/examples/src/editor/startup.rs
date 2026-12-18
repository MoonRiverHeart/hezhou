use hezhou_dfx::*;
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

pub(super) fn setup_bundled_runtime() {
    let exe_dir = match std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
    {
        Some(d) => d,
        None => return,
    };
    let mono_root = exe_dir.join("runtime").join("mono");
    if !mono_root.exists() {
        return;
    }
    let bin = mono_root.join("bin");
    let assemblies = mono_root.join("lib").join("mono").join("4.5");
    let sep = if cfg!(windows) { ";" } else { ":" };
    let old_path = std::env::var("PATH").unwrap_or_default();
    if bin.exists() {
        std::env::set_var("PATH", format!("{}{}{}", bin.display(), sep, old_path));
    }
    if assemblies.exists() {
        std::env::set_var("MONO_PATH", assemblies.display().to_string());
        std::env::set_var("MONO_GAC_PREFIX", mono_root.display().to_string());
    }
    let cfg = mono_root.join("etc");
    if cfg.exists() {
        std::env::set_var("MONO_CFG_DIR", cfg.display().to_string());
    }
    // Mono derives its install prefix from the loaded runtime DLL; the bundled
    // layout keeps bin/, lib/mono/4.5/ and etc/ siblings under runtime/mono.
    dfx_info!("Demo", "Bundled Mono runtime: {}", mono_root.display());
}

pub(super) fn prepare_runtime_dir() -> io::Result<()> {
    let exe = std::env::current_exe()?;
    let install_dir = exe
        .parent()
        .ok_or_else(|| io::Error::other("缺少安装路径"))?;
    // Cargo builds run from the caller's working directory. A temporary file
    // probes writability without clobbering an existing file of the same name.
    if !install_dir.join("runtime/mono").is_dir() && NamedTempFile::new_in(install_dir).is_ok() {
        return Ok(());
    }

    let data_dir = std::env::var_os("LOCALAPPDATA")
        .map(|p| PathBuf::from(p).join("Hezhou/Editor"))
        .or_else(|| {
            std::env::var_os("XDG_DATA_HOME").map(|p| PathBuf::from(p).join("hezhou/editor"))
        })
        .or_else(|| {
            std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share/hezhou/editor"))
        })
        .ok_or_else(|| io::Error::other("缺少用户数据目录"))?;
    sync_payload(install_dir, &data_dir).map_err(|error| {
        io::Error::new(error.kind(), format!("{}: {error}", data_dir.display()))
    })?;
    std::env::set_current_dir(&data_dir)?;
    std::env::set_var("HEZHOU_INSTALL_DIR", install_dir);
    Ok(())
}

const PAYLOAD: [&str; 6] = [
    "scripts",
    "assets",
    "fonts",
    "templates",
    "packages",
    "plugins",
];
const MANIFEST: &str = ".hezhou_payload_files.json";
const VERSION: &str = ".hezhou_payload_version";
type Manifest = BTreeMap<PathBuf, u64>;

// A version marker alone cannot distinguish locally edited files or a rebuild
// of the same version. Never recursively remove anything from the user's tree.
fn sync_payload(install: &Path, data: &Path) -> io::Result<()> {
    fs::create_dir_all(data)?;
    let manifest = data.join(MANIFEST);
    let previous: Manifest = match fs::read(&manifest) {
        Ok(bytes) => serde_json::from_slice(&bytes)?,
        Err(err) if err.kind() == io::ErrorKind::NotFound => Manifest::new(),
        Err(err) => return Err(err),
    };
    let mut next = Manifest::new();
    for name in PAYLOAD {
        if install.join(name).try_exists()? {
            sync_directory(install, data, Path::new(name), &previous, &mut next)?;
        }
    }
    // A failed copy leaves the prior marker intact. On retry, already published
    // files match the new payload and the remaining files can be resumed.
    if previous != next || !manifest.try_exists()? {
        publish(&manifest, &serde_json::to_vec(&next)?, true)?;
    }
    let marker = data.join(VERSION);
    let version = env!("CARGO_PKG_VERSION");
    if fs::read_to_string(&marker).ok().as_deref() != Some(version) {
        publish(&marker, version.as_bytes(), true)?;
    }
    Ok(())
}

fn sync_directory(
    install: &Path,
    data: &Path,
    relative: &Path,
    previous: &Manifest,
    next: &mut Manifest,
) -> io::Result<()> {
    let dir = data.join(relative);
    fs::create_dir_all(&dir)?;
    if !fs::symlink_metadata(&dir)?.is_dir() {
        return Err(io::Error::other(format!(
            "运行时目录不能是符号链接 {}",
            dir.display()
        )));
    }
    for entry in fs::read_dir(install.join(relative))? {
        let entry = entry?;
        let name = relative.join(entry.file_name());
        let ty = entry.file_type()?;
        if ty.is_dir() {
            sync_directory(install, data, &name, previous, next)?;
            continue;
        }
        if !ty.is_file() {
            return Err(io::Error::other(format!(
                "无效的安装文件 {}",
                name.display()
            )));
        }
        let target = data.join(&name);
        let bytes = fs::read(entry.path())?;
        let hash = hezhou_asset::fnv1a64(&bytes);
        match fs::symlink_metadata(&target) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => publish(&target, &bytes, false)?,
            Err(err) => return Err(err),
            Ok(meta) if !meta.is_file() => {
                return Err(io::Error::other(format!(
                    "运行时文件路径冲突 {}",
                    target.display()
                )));
            }
            Ok(_) => {
                let local = fs::read(&target)?;
                if local != bytes {
                    if previous.get(&name) != Some(&hezhou_asset::fnv1a64(&local)) {
                        // Legacy installs have no trustworthy baseline either.
                        eprintln!("保留本地修改的文件 {}", target.display());
                        continue;
                    }
                    publish(&target, &bytes, true)?;
                }
            }
        }
        next.insert(name, hash);
    }
    Ok(())
}

fn publish(path: &Path, bytes: &[u8], replace: bool) -> io::Result<()> {
    let mut file = NamedTempFile::new_in(path.parent().unwrap())?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    if replace {
        file.persist(path)?;
    } else {
        file.persist_noclobber(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upgrade_preserves_untracked_and_modified_files_including_legacy_installs() {
        let install = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let (src, dst) = (install.path(), data.path());
        for folder in PAYLOAD {
            fs::create_dir(src.join(folder)).unwrap();
            fs::write(src.join(folder).join("example"), "v1").unwrap();
        }
        fs::create_dir_all(dst.join("assets/prefabs")).unwrap();
        fs::create_dir(dst.join("scripts")).unwrap();
        fs::write(dst.join("assets/prefabs/custom"), "user").unwrap();
        fs::write(dst.join("scripts/example"), "legacy edit").unwrap();
        fs::write(dst.join(VERSION), "0.1.0").unwrap();
        sync_payload(src, dst).unwrap();
        assert_eq!(
            fs::read_to_string(dst.join(VERSION)).unwrap(),
            env!("CARGO_PKG_VERSION")
        );
        for folder in PAYLOAD {
            assert!(dst.join(folder).join("example").is_file());
            fs::write(src.join(folder).join("example"), "v2").unwrap();
        }
        fs::write(dst.join("assets/example"), "customized").unwrap();
        fs::write(src.join("scripts/new.cs"), "new").unwrap();
        // Rebuild without bumping the package version.
        sync_payload(src, dst).unwrap();
        sync_payload(src, dst).unwrap();
        let read = |file: &str| fs::read_to_string(dst.join(file)).unwrap();
        assert_eq!(read("assets/prefabs/custom"), "user");
        assert_eq!(read("scripts/example"), "legacy edit");
        assert_eq!(read("assets/example"), "customized");
        assert_eq!(read("scripts/new.cs"), "new");
        assert_eq!(read("templates/example"), "v2");
    }

    #[test]
    fn failed_sync_keeps_metadata_and_retries() {
        let install = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let (src, dst) = (install.path(), data.path());
        fs::create_dir(src.join("scripts")).unwrap();
        fs::write(src.join("scripts/a.cs"), "a").unwrap();
        sync_payload(src, dst).unwrap();
        let old = fs::read(dst.join(MANIFEST)).unwrap();
        fs::write(dst.join(VERSION), "previous").unwrap();
        fs::write(src.join("scripts/a.cs"), "b").unwrap();
        fs::create_dir(src.join("plugins")).unwrap();
        fs::write(dst.join("plugins"), "existing file").unwrap();
        assert!(sync_payload(src, dst).is_err());
        assert_eq!(fs::read_to_string(dst.join(VERSION)).unwrap(), "previous");
        assert_eq!(fs::read(dst.join(MANIFEST)).unwrap(), old);
        assert_eq!(
            fs::read_to_string(dst.join("plugins")).unwrap(),
            "existing file"
        );
        fs::rename(dst.join("plugins"), dst.join("other")).unwrap();
        sync_payload(src, dst).unwrap();
        assert_eq!(fs::read_to_string(dst.join("scripts/a.cs")).unwrap(), "b");
        assert_eq!(
            fs::read_to_string(dst.join(VERSION)).unwrap(),
            env!("CARGO_PKG_VERSION")
        );
    }
}
