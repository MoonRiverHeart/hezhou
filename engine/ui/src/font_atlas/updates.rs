//! 图集写入和上传的边界。字形与图标只在真正写入像素后标记更新。

use super::FontAtlas;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AtlasRegion {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl AtlasRegion {
    const FULL: Self = Self {
        x: 0,
        y: 0,
        width: FontAtlas::SIZE,
        height: FontAtlas::SIZE,
    };

    fn union(self, other: Self) -> Self {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Self {
            x,
            y,
            width: (self.x + self.width).max(other.x + other.width) - x,
            height: (self.y + self.height).max(other.y + other.height) - y,
        }
    }
}

pub(super) struct Updates {
    revision: u64,
    uploaded: u64,
    region: Option<AtlasRegion>,
}

impl Updates {
    pub(super) fn new() -> Self {
        Self {
            revision: 1,
            uploaded: 0,
            region: Some(AtlasRegion::FULL),
        }
    }

    fn write(&mut self, region: AtlasRegion) {
        if region.width != 0 && region.height != 0 {
            self.revision += 1;
            self.region = Some(self.region.map_or(region, |old| old.union(region)));
        }
    }

    fn since(&self, previous: Option<u64>) -> Option<AtlasRegion> {
        match previous {
            Some(v) if v == self.revision => None,
            Some(v) if v == self.uploaded => self.region,
            // 新设备或其他窗口已提交过中间版本，不能遗漏上次增量。
            _ => Some(AtlasRegion::FULL),
        }
    }

    fn clear(&mut self) {
        self.uploaded = self.revision;
        self.region = None;
    }
}

impl FontAtlas {
    pub const SIZE: u32 = 8192;

    pub fn revision(&self) -> u64 {
        self.updates.revision
    }

    pub fn changes_since(&self, revision: Option<u64>) -> Option<AtlasRegion> {
        self.updates.since(revision)
    }

    pub fn is_atlas_dirty(&self) -> bool {
        self.updates.region.is_some()
    }

    pub fn clear_atlas_dirty(&mut self) {
        self.updates.clear();
    }

    pub(super) fn mark_written(&mut self, width: u32, height: u32) {
        self.updates.write(AtlasRegion {
            x: self.current_x,
            y: self.current_y,
            width,
            height,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_devices_get_full_atlas_and_existing_ones_get_changed_pixels() {
        let mut changes = Updates::new();
        assert_eq!(changes.since(None), Some(AtlasRegion::FULL));
        changes.clear();
        let previous = Some(changes.revision);
        changes.write(AtlasRegion {
            x: 4,
            y: 3,
            width: 0,
            height: 8,
        });
        assert_eq!(changes.since(previous), None);
        changes.write(AtlasRegion {
            x: 16,
            y: 2,
            width: 7,
            height: 5,
        });
        changes.write(AtlasRegion {
            x: 5,
            y: 11,
            width: 4,
            height: 10,
        });
        assert_eq!(
            changes.since(previous),
            Some(AtlasRegion {
                x: 5,
                y: 2,
                width: 18,
                height: 19
            })
        );
        changes.clear();
        assert_eq!(changes.since(Some(changes.revision)), None);
        assert_eq!(changes.since(previous), Some(AtlasRegion::FULL));
    }
}
