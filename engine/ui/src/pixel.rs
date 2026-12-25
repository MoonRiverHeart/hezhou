//! 2D 共享视口。图块在低分辨率画布上绘制，文字与交互动效保持窗口原生分辨率。
mod art;
use hezhou_core::pixel::{Stage, BAR};
use luma_ui::{
    moments::{InkSwitch, RockerSwitch},
    Context, Event, MotionMode, Pixmap, Rect, Text, Ui,
};

pub struct PixelView {
    ctx: Context,
    grid: InkSwitch,
    colliders: RockerSwitch,
    art: art::Art,
    frame: Pixmap,
    header: Pixmap,
    hover: Option<[i32; 2]>,
    playing: bool,
    dirty: bool,
    revision: Option<u64>,
}
impl Default for PixelView {
    fn default() -> Self {
        let dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_owned()))
            .unwrap_or_default();
        let font = "fonts/HarmonyOS_Sans_SC.ttf";
        let mut ctx = [
            dir.join(font),
            dir.join("runtime").join(font),
            std::path::PathBuf::from(font),
        ]
        .into_iter()
        .find_map(|p| Context::with_font(std::fs::read(p).ok()?))
        .unwrap_or_default()
        .with_motion_mode(MotionMode::Expressive);
        let mut style = ctx.style();
        style.light = luma_ui::Theme {
            background: 0x151c32,
            surface: 0x253450,
            soft: 0x34435f,
            border: 0x576887,
            text: 0x70edcf,
            muted: 0xa6bad1,
            accent: 0x65e1c5,
            hover: 0x89ead5,
            pressed: 0x3cbdab,
        };
        ctx.set_style(style);
        let mut grid = InkSwitch::default();
        grid.on = true;
        Self {
            ctx,
            grid,
            colliders: Default::default(),
            art: Default::default(),
            frame: Pixmap::new(1, 1).unwrap(),
            header: Pixmap::new(1, BAR).unwrap(),
            hover: None,
            playing: false,
            dirty: true,
            revision: None,
        }
    }
}
impl PixelView {
    /// 只接受通过控件树命中检测的预览内容坐标，弹出菜单不会穿透。
    pub fn pointer(&mut self, uv: Option<[f32; 2]>, edge: Option<bool>) {
        let point = uv.map(|[u, v]| {
            [
                (u * self.frame.width() as f32) as i32,
                (v * self.frame.height() as f32) as i32,
            ]
        });
        if point != self.hover || edge.is_some() {
            self.hover = point;
            self.dirty = true;
            if let Some([x, y]) = point {
                self.ctx.event(Event::Move(x as f32, y as f32));
            } else {
                self.ctx.event(Event::Leave);
            }
            match edge {
                Some(true) if point.is_some() => {
                    self.ctx.event(Event::Down);
                }
                Some(false) => {
                    self.ctx.event(Event::Up);
                }
                _ => {}
            }
        }
    }
    /// 闲置的编辑视口复用显存中的画面。弹簧仍在过渡时继续提交帧。
    pub fn draw(
        &mut self,
        stage: &Stage,
        w: u32,
        h: u32,
        force: bool,
    ) -> Result<Option<&[u8]>, String> {
        if !force
            && !self.dirty
            && self.revision == Some(stage.revision())
            && !self.playing
            && stage.game.is_none()
            && self.frame.width() == w
            && self.frame.height() == h
        {
            return Ok(None);
        }
        self.revision = Some(stage.revision());
        let g = stage.game.as_ref();
        if self.frame.width() != w || self.frame.height() != h {
            self.frame = Pixmap::new(w, h).ok_or("无法分配像素视口")?;
            self.header = Pixmap::new(w, BAR).ok_or("无法分配像素工具栏")?;
            self.dirty = true;
        }
        if self.playing != g.is_some() {
            self.playing = g.is_some();
            self.ctx.reset_page();
        }
        let idx = stage.level_index();
        let level = stage.level();
        let grid = &mut self.grid;
        let collision = &mut self.colliders;
        let width = w as f32;
        let header = &mut self.header;
        let wake = self.ctx.render(header, 1., |ui| {
            let label = |ui: &mut Ui, x: f32, max: f32, s: &str, c: u32| {
                ui.paint.text(
                    Rect::new(x, 0., max.max(0.), BAR as f32),
                    s,
                    Text::new(14., c).bold(),
                )
            };
            let title = format!(
                "{:02}  /  {:02}    {}",
                idx + 1,
                stage.data.levels.len(),
                level.name
            );
            if let Some(g) = g {
                if g.won || stage.paused {
                    let txt = if g.won {
                        "全部通关！   R 重新挑战"
                    } else {
                        "已暂停"
                    };
                    ui.paint.text(
                        Rect::new(0., 0., width, BAR as f32),
                        txt,
                        Text::new(18., 0xffd878).bold().center(),
                    );
                } else {
                    label(ui, 14., width - 216., &title, 0xf3f7ff);
                    if width > 560. {
                        label(
                            ui,
                            220.,
                            width - 438.,
                            if g.locked > 0 {
                                "还需收齐星晶"
                            } else {
                                "A / D 移动    空格 跳跃    R 重试"
                            },
                            0xb6c8df,
                        );
                    }
                    label(
                        ui,
                        width - 196.,
                        190.,
                        &format!(
                            "星晶  {} / {}     复活  {}",
                            g.gems.len(),
                            level.gems(),
                            g.deaths
                        ),
                        0xffdf7e,
                    );
                }
            } else {
                let wide = width >= 400.;
                label(
                    ui,
                    12.,
                    width - if wide { 230. } else { 110. },
                    &title,
                    0xe9f4ff,
                );
                if wide {
                    label(ui, width - 191., 65., "碰撞层", 0xb8d6dd);
                    collision.show(ui, Rect::new(width - 163., 2., 76., 38.));
                }
                label(ui, width - 88., 38., "网格", 0xb8d6dd);
                grid.show(ui, Rect::new(width - 71., -1., 85., 44.));
            }
        });
        let ticks = g.map_or(0, |g| (g.ticks % 100000) as i32);
        self.art.draw(
            &mut self.frame,
            stage,
            grid.on,
            collision.on,
            self.hover,
            ticks,
        );
        let len = self.frame.data().len().min(header.data().len());
        self.frame.data_mut()[..len].copy_from_slice(&header.data()[..len]);
        self.dirty = wake || self.ctx.redraw_after().is_some();
        Ok(Some(self.frame.data()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hezhou_core::pixel::{Campaign, Level, ROWS};
    #[test]
    fn moments_switches_animate_and_idle_frames_reuse_the_texture() {
        let mut tiles = vec!["................".to_owned(); ROWS];
        tiles[10] = ".P............F.".into();
        tiles[11] = "################".into();
        let mut stage = Stage::new(Campaign {
            levels: vec![Level {
                name: "Pixel".into(),
                tiles,
            }],
            selected: 0,
            speed: 6,
            jump: 12,
        });
        let mut view = PixelView::default();
        let draw = |v: &mut PixelView| v.draw(&stage, 540, 380, false).unwrap().is_some();
        assert!(draw(&mut view));
        for x in [511., 415.] {
            let uv = Some([x / 540., 21. / 380.]);
            view.pointer(uv, Some(true));
            assert!(draw(&mut view));
            view.pointer(uv, Some(false));
            assert!(draw(&mut view));
            assert!(view.dirty);
        }
        assert!(!view.grid.on && view.colliders.on);
        view.pointer(None, None);
        for _ in 0..150 {
            if !draw(&mut view) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        assert!(!draw(&mut view));
        assert!(view.draw(&stage, 540, 380, true).unwrap().is_some());
        stage.start(false);
        assert_eq!(
            view.draw(&stage, 640, 360, false).unwrap().unwrap().len(),
            640 * 360 * 4
        );
    }
}
