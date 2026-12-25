//! Locate the engine's packaged fonts and icons for the Luma UI atlas.
use hezhou_dfx::*;
pub use luma_retained::font_atlas::*;
pub fn get_font_atlas() -> &'static parking_lot::Mutex<FontAtlas> {
    luma_retained::icons::set_icons(crate::icons::ICONS);
    initialize_atlas(|| {
        let mut atlas = FontAtlas::new();

        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
            .unwrap_or_else(|| std::path::PathBuf::from("."));

        // 发行包的字体跟随可执行文件，Cargo 构建则使用仓库内的开发字体。
        let font_name = "fonts/HarmonyOS_Sans_SC.ttf";
        let font_paths = [
            exe_dir.join(font_name),
            exe_dir.join("runtime").join(font_name),
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join(font_name),
        ];
        let Some(font_index) = font_paths.iter().find_map(|path| {
            let data = std::fs::read(path).ok()?;
            atlas.try_add_font(&data)
        }) else {
            dfx_warn!("FontAtlas", "没有可用的 UI 字体，将跳过文字绘制");
            return atlas;
        };

        // Only pre-cache ASCII + basic symbols for fast startup.
        // All other characters (including CJK) will be rasterized on-demand.
        let ascii_chars = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!@#$%^&*()-_+=[]{}|;:,.<>?/~ _\"'\\";
        let sizes = [
            48.0, 36.0, 32.0, 28.0, 24.0, 22.0, 20.0, 18.0, 16.0, 15.0, 14.0, 13.0, 12.0,
        ];

        atlas.prerasterize_chars(font_index, ascii_chars, &sizes);

        // Load system emoji font as fallback (Windows: Segoe UI Emoji)
        let emoji_font_candidates = [
            "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf",
            "C:\\Windows\\Fonts\\seguiemj.ttf", // Segoe UI Emoji
            "C:\\Windows\\Fonts\\Segoe UI Emoji.ttf", // Alternative path
        ];

        for emoji_path in &emoji_font_candidates {
            if std::path::Path::new(emoji_path).exists() {
                if let Ok(emoji_data) = std::fs::read(emoji_path) {
                    let Some(emoji_idx) = atlas.try_add_font(&emoji_data) else {
                        continue;
                    };
                    dfx_info!(
                        "FontAtlas",
                        "Loaded emoji font (idx={}) from {}",
                        emoji_idx,
                        emoji_path
                    );
                    break;
                }
            }
        }

        dfx_info!(
            "FontAtlas",
            "Pre-rasterized {} ASCII chars at sizes {:?}",
            ascii_chars.len(),
            sizes
        );

        atlas
    })
}

/// Ensure all characters in `text` at `font_size` are rasterized in the atlas cache.
/// Call this before rendering text to guarantee all glyphs are available.
/// This is the key function that enables on-demand rasterization of any character,
/// including CJK characters that were not in the startup precache list.
pub fn ensure_chars_rasterized(font_index: usize, text: &str, font_size: f32) {
    get_font_atlas();
    luma_retained::font_atlas::ensure_chars_rasterized(font_index, text, font_size);
}
