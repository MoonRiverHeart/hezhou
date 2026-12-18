//! 把本次构建的全部产物校验完再交付。暂存区与最终目录在同一个卷上。
use std::{
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use super::rename_with_retry;

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

/// 独立的发布事务。只有本次创建的目录允许清理。
pub struct StagedBuild {
    root: PathBuf,
    stage: PathBuf,
    keep_backups: bool,
}

impl StagedBuild {
    pub fn new(root: &Path) -> io::Result<Self> {
        fs::create_dir_all(root)?;
        loop {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let stage = root.join(format!(".hezhou.staging-{}-{id}", std::process::id()));
            match fs::create_dir(&stage) {
                Ok(()) => {
                    return Ok(Self {
                        root: root.into(),
                        stage,
                        keep_backups: false,
                    })
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
    }

    /// 新构建的根路径。调用方把一组待交付的目录写到此处。
    pub fn path(&self) -> &Path {
        &self.stage
    }

    /// 先检查整组目标，拒绝替换未识别的目录、符号链接和普通文件。
    /// 失败时按相反顺序回滚。无法还原时保留备份，供用户恢复。
    pub fn publish(mut self, names: &[&OsStr], owns: impl Fn(&Path) -> bool) -> io::Result<()> {
        // 在独立目录中备份，不能与调用方提供的任一产物名互相覆盖。
        let backups = self.stage.join(".previous");
        let mut moves = Vec::new();
        for (index, name) in names.iter().copied().enumerate() {
            if Path::new(name).file_name() != Some(name) || names[..index].contains(&name) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "产物名称无效或重复",
                ));
            }
            let staged = self.stage.join(name);
            if !staged.symlink_metadata()?.is_dir() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "产物必须是目录",
                ));
            }
            let target = self.root.join(name);
            let backup = match target.symlink_metadata() {
                Ok(meta)
                    if meta.is_dir()
                        && (fs::read_dir(&target)?.next().is_none() || owns(&target)) =>
                {
                    Some(backups.join(index.to_string()))
                }
                Ok(_) => {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        format!(
                            "目标不是可替换的构建目录，请选择新位置：{}",
                            target.display()
                        ),
                    ))
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                Err(e) => return Err(e),
            };
            moves.push((staged, target, backup));
        }

        if moves.iter().any(|(_, _, backup)| backup.is_some()) {
            fs::create_dir(&backups)?;
        }
        let mut undo = Vec::new();
        let result = (|| {
            for (staged, target, backup) in &moves {
                if let Some(path) = backup {
                    rename_with_retry(target, path)?;
                    undo.push((path, target));
                }
                rename_with_retry(staged, target)?;
                undo.push((target, staged));
            }
            Ok(())
        })();
        if let Err(error) = result {
            let mut failed = None;
            for (from, to) in undo.into_iter().rev() {
                if let Err(e) = rename_with_retry(from, to) {
                    failed = Some(e);
                }
            }
            if let Some(restore) = failed {
                self.keep_backups = true;
                return Err(io::Error::other(format!(
                    "发布失败：{error}。还原失败：{restore}。备份保留在 {}",
                    self.stage.display()
                )));
            }
            return Err(error);
        }
        Ok(())
    }
}

impl Drop for StagedBuild {
    fn drop(&mut self) {
        if !self.keep_backups {
            let _ = fs::remove_dir_all(&self.stage);
        }
    }
}
