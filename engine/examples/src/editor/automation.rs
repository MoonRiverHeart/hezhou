//! 自动化由宿主处理启动参数与退出条件，帧内截图统一在提交之后执行。
use std::{fs, path::PathBuf, time::Duration};

pub(super) enum Mode {
    Interactive,
    Test(PathBuf),
    Capture { output: String, delay: Duration },
}

impl Mode {
    pub fn from_args() -> Result<Self, String> {
        let args: Vec<_> = std::env::args().collect();
        let flag = |name: &str| args.iter().any(|v| v == name);
        let value = |name: &str| {
            args.iter()
                .position(|v| v == name)
                .and_then(|i| args.get(i + 1))
        };
        if flag("--ai") {
            if !cfg!(feature = "mcp") {
                return Err("当前编辑器没有启用 mcp 功能".into());
            }
            std::env::set_var("HEZHOU_MCP", "1");
            std::env::set_var("HEZHOU_MCP_TRANSPORT", "http");
            if flag("--ai-workspace") {
                let dir = value("--ai-workspace")
                    .filter(|v| !v.starts_with("--") && !v.is_empty())
                    .ok_or("请为 --ai-workspace 指定工作目录")?;
                std::env::set_var("HEZHOU_MCP_WORKSPACE", dir);
            }
            if flag("--ai-port") {
                let port = value("--ai-port")
                    .and_then(|s| s.parse::<u16>().ok())
                    .filter(|n| *n > 0)
                    .ok_or("请指定有效的 --ai-port 端口")?;
                std::env::set_var("HEZHOU_MCP_PORT", port.to_string());
            }
        }
        let auto = std::env::var("HEZHOU_AUTOTEST")
            .is_ok_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
        if flag("--auto-test") || auto {
            std::env::set_var("HEZHOU_AUTOTEST", "1");
            let dir = std::env::var_os("HEZHOU_AUTOTEST_DIR").unwrap_or_else(|| "autotest".into());
            let done = PathBuf::from(dir).join("DONE");
            match fs::remove_file(&done) {
                Ok(_) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("无法清理上一次测试的完成标记 {e}")),
            }
            return Ok(Self::Test(done));
        }
        if flag("--screenshot") {
            let output = value("--output")
                .cloned()
                .unwrap_or_else(|| "screenshots/mono_editor_demo.png".into());
            let delay = value("--delay")
                .map_or(Some(3.0), |s| s.parse().ok())
                .and_then(|s| Duration::try_from_secs_f64(s).ok())
                .ok_or("--delay 参数无效")?;
            if let Some(parent) = std::path::Path::new(&output).parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            // 由托管入口直接进入默认工程，避免依赖分辨率和对话框按钮位置。
            std::env::set_var("HEZHOU_SCREENSHOT", "1");
            return Ok(Self::Capture { output, delay });
        }
        Ok(Self::Interactive)
    }

    pub fn ready(&self, elapsed: Duration) -> Result<bool, String> {
        match self {
            Self::Test(done) => match fs::read_to_string(done) {
                Ok(value) if value.trim() == "pass" => Ok(true),
                Ok(value) if value.trim().is_empty() => Ok(false),
                Ok(value) => Err(format!("自动测试未通过 {}", value.trim())),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
                Err(e) => Err(format!("读取完成标记失败 {e}")),
            },
            Self::Capture { delay, .. } => Ok(elapsed >= *delay),
            Self::Interactive => Ok(false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_and_test_finish_only_on_their_own_signals() {
        let capture = Mode::Capture {
            output: "capture.png".into(),
            delay: Duration::from_secs(2),
        };
        assert!(!capture.ready(Duration::from_millis(1999)).unwrap());
        assert!(capture.ready(Duration::from_secs(2)).unwrap());
        let path = std::env::temp_dir().join(format!("hezhou-{}-DONE", std::process::id()));
        let mode = Mode::Test(path.clone());
        fs::write(&path, "fail").unwrap();
        assert!(mode.ready(Duration::ZERO).is_err());
        fs::write(&path, "pass\n").unwrap();
        assert!(mode.ready(Duration::ZERO).unwrap());
        fs::remove_file(path).unwrap();
        assert!(!mode.ready(Duration::from_secs(20)).unwrap());
    }
}
