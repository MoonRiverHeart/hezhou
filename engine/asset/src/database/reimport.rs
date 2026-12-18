//! A locator describes this import. A UUID identifies an asset across imports.
//! Name matching takes precedence over content so an edit doesn't break a link.
use super::{
    AssetError, AssetId, AssetKind, AssetMeta, AssetResult, ImportedScene, LogicalPath,
    PendingSubAsset,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, BufWriter, Write};

type Pending = BTreeMap<String, PendingSubAsset>;

// Stream through a fixed-size buffer. A second JSON copy of all vertices or
// embedded texture bytes would significantly raise peak memory during import.
#[derive(Default)]
struct Digest(sha1_smol::Sha1);

impl Write for Digest {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.update(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn fingerprint(value: &impl Serialize) -> AssetResult<String> {
    let mut out = BufWriter::new(Digest::default());
    serde_json::to_writer(&mut out, value)?;
    out.flush()?;
    Ok(out.get_ref().0.digest().to_string())
}

// Hash the imported content without the display name. Include the targets
// behind local indices so a dependency reorder cannot produce a false match.
fn describe(parent: AssetId, scene: &ImportedScene) -> AssetResult<Pending> {
    let mut out = Pending::new();
    let mut add = |kind: AssetKind, i: usize, name: &Option<String>, hash: &str| {
        out.insert(
            format!("{}:{i}", kind.as_str()),
            PendingSubAsset {
                id: AssetId::nil(),
                kind,
                name: name.clone().filter(|n| !n.trim().is_empty()),
                content_hash: hash.to_owned(),
                deps: BTreeSet::from([parent]),
            },
        );
    };
    let mut textures = Vec::new();
    for (i, texture) in scene.textures.iter().enumerate() {
        let hash = fingerprint(&(texture.sampler, &texture.image))?;
        add(AssetKind::Texture, i, &texture.name, &hash);
        textures.push(hash);
    }
    let mut materials = Vec::new();
    for (i, material) in scene.materials.iter().enumerate() {
        let mut data = material.clone();
        data.name = None;
        let refs = [
            data.base_color_texture,
            data.metallic_roughness_texture,
            data.normal_texture,
            data.occlusion_texture,
            data.emissive_texture,
        ]
        .map(|r| r.and_then(|t| textures.get(t.texture)));
        let hash = fingerprint(&(data, refs))?;
        add(AssetKind::Material, i, &material.name, &hash);
        materials.push(hash);
    }
    let nodes = if scene.skeletons.is_empty() && scene.animations.is_empty() {
        None
    } else {
        Some(fingerprint(&scene.nodes)?)
    };
    let mut skeletons = Vec::new();
    for (i, skeleton) in scene.skeletons.iter().enumerate() {
        let hash = fingerprint(&(&skeleton.joints, skeleton.root_joint, &nodes))?;
        add(AssetKind::Skeleton, i, &skeleton.name, &hash);
        skeletons.push(hash);
    }
    for (i, mesh) in scene.meshes.iter().enumerate() {
        let refs: Vec<_> = mesh
            .primitives
            .iter()
            .map(|p| {
                (
                    p.material.and_then(|m| materials.get(m)),
                    p.skeleton.and_then(|s| skeletons.get(s)),
                )
            })
            .collect();
        let hash = fingerprint(&(&mesh.primitives, refs))?;
        add(AssetKind::Mesh, i, &mesh.name, &hash);
    }
    for (i, clip) in scene.animations.iter().enumerate() {
        let hash = fingerprint(&(&clip.channels, clip.duration, &nodes))?;
        add(AssetKind::Animation, i, &clip.name, &hash);
    }
    Ok(out)
}

// A duplicated key has no winner. Never select the first candidate by order.
#[derive(Default)]
struct Index<T> {
    names: BTreeMap<(AssetKind, String), Option<T>>,
    hashes: BTreeMap<(AssetKind, String), Option<T>>,
}

impl<T: Copy> Index<T> {
    fn record(&mut self, kind: AssetKind, name: Option<&str>, hash: Option<&str>, id: T) {
        for (map, value) in [(&mut self.names, name), (&mut self.hashes, hash)] {
            if let Some(value) = value.filter(|v| !v.trim().is_empty()) {
                map.entry((kind, value.to_owned()))
                    .and_modify(|entry| *entry = None)
                    .or_insert(Some(id));
            }
        }
    }
}

pub(super) fn match_assets(
    meta: &mut AssetMeta,
    logical: &LogicalPath,
    scene: &ImportedScene,
) -> AssetResult<(Pending, Vec<String>)> {
    let mut pending = describe(meta.uuid, scene)?;
    let mut old = Index::default();
    let mut incoming = Index::default();
    let mut remaining = BTreeMap::new();
    for (key, sub) in &meta.sub_assets {
        if sub.uuid.is_nil()
            || sub.uuid == meta.uuid
            || remaining.insert(sub.uuid, (key, sub)).is_some()
        {
            return Err(AssetError::Import(format!(
                "子资产 UUID 重复或无效: {logical}#{key}"
            )));
        }
        old.record(
            sub.kind,
            sub.name.as_deref(),
            sub.content_hash.as_deref(),
            sub.uuid,
        );
    }
    let mut identical = pending.len() == meta.sub_assets.len();
    for (key, sub) in &pending {
        incoming.record(sub.kind, sub.name.as_deref(), Some(&sub.content_hash), ());
        identical &= meta.sub_assets.get(key).is_some_and(|prev| {
            prev.kind == sub.kind
                && prev.name == sub.name
                && prev.content_hash.as_ref() == Some(&sub.content_hash)
        });
    }
    let mut warnings = Vec::new();
    // Reserve all unique names first. A digest match must not steal a UUID
    // from a named object whose contents were edited in the same export.
    for (key, sub) in &mut pending {
        let matched = if identical {
            Some(meta.sub_assets[key].uuid)
        } else {
            sub.name.as_ref().and_then(|name| {
                let tag = (sub.kind, name.clone());
                incoming.names.get(&tag).copied().flatten()?;
                old.names.get(&tag).copied().flatten()
            })
        };
        if let Some(id) = matched {
            remaining.remove(&id);
            sub.id = id;
        }
    }
    // A monotonic counter also keeps removed IDs retired after a later
    // re-add, including when the original slot and name are both reused.
    const NEXT: &str = "gltf_next_sub_asset_id";
    let mut next = meta.extra.get(NEXT).and_then(|v| v.as_u64()).unwrap_or(0);
    let mut reserved: BTreeSet<_> = meta.sub_assets.values().map(|sub| sub.uuid).collect();
    for (key, sub) in pending.iter_mut().filter(|(_, s)| s.id.is_nil()) {
        let tag = (sub.kind, sub.content_hash.clone());
        if let (Some(Some(id)), Some(Some(()))) =
            (old.hashes.get(&tag).copied(), incoming.hashes.get(&tag))
        {
            if let Some((previous, old_sub)) = remaining.remove(&id) {
                if old_sub.name != sub.name {
                    warnings.push(format!(
                        "{logical}#{previous} ({id}) 按唯一内容匹配至 {key}，名称 {:?} 改为 {:?}",
                        old_sub.name, sub.name
                    ));
                }
                sub.id = id;
                continue;
            }
        }
        loop {
            sub.id = meta
                .uuid
                .derive_child(sub.kind, &format!("gltf-v2:{next}:{}", sub.content_hash));
            next = next
                .checked_add(1)
                .ok_or_else(|| AssetError::Import("子资产序号溢出".into()))?;
            if reserved.insert(sub.id) {
                break;
            }
        }
    }
    meta.extra.insert(NEXT.into(), next.into());
    if !remaining.is_empty() {
        warnings.insert(
            0,
            format!(
                "{logical} 重导入后有 {} 个旧子资产引用失效",
                remaining.len()
            ),
        );
    }
    for (id, (key, sub)) in remaining {
        let name = sub.name.as_deref().unwrap_or("匿名");
        warnings.push(format!("{logical}#{key}「{name}」已删除或无法唯一识别，旧引用 {id} 已失效，请检查使用该资产的场景或预制体"));
    }
    Ok((pending, warnings))
}
