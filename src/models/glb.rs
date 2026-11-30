//! The binary glTF subset `models/blender/shipvivor_glb.py` reads and writes: one triangle-list
//! mesh per model, named by its key, in game coordinates. Nodes and materials are ignored.

use super::Model;
use serde_json::{Value, json};

const MAGIC: u32 = 0x4654_6C67;
const JSON_CHUNK: u32 = 0x4E4F_534A;
const BIN_CHUNK: u32 = 0x004E_4942;
const LFS_POINTER: &[u8] = b"version https://git-lfs";

fn u32_at(bytes: &[u8], at: usize) -> Result<u32, String> {
    bytes
        .get(at..at + 4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
        .ok_or_else(|| "truncated file".to_owned())
}

pub(super) fn read(bytes: &[u8]) -> Result<Vec<Model>, String> {
    if bytes.starts_with(LFS_POINTER) {
        return Err("a Git LFS pointer, not the model file (run `git lfs pull`)".into());
    }
    if u32_at(bytes, 0)? != MAGIC {
        return Err("not a binary glTF file".into());
    }
    let (mut at, mut doc, mut blob) = (12, None, &[][..]);
    while at + 8 <= bytes.len() {
        let (size, kind) = (u32_at(bytes, at)? as usize, u32_at(bytes, at + 4)?);
        let chunk = bytes.get(at + 8..at + 8 + size).ok_or("truncated chunk")?;
        match kind {
            JSON_CHUNK => {
                doc = Some(serde_json::from_slice::<Value>(chunk).map_err(|e| e.to_string())?)
            }
            BIN_CHUNK => blob = chunk,
            _ => {}
        }
        at += 8 + size;
    }
    let doc = doc.ok_or("no JSON chunk")?;
    let accessor = |index: &Value| -> Result<Vec<Vec<f32>>, String> {
        let acc = &doc["accessors"][index.as_u64().ok_or("bad accessor index")? as usize];
        let view = &doc["bufferViews"][acc["bufferView"]
            .as_u64()
            .ok_or("accessor without a view")? as usize];
        let width = match acc["type"].as_str() {
            Some("SCALAR") => 1,
            Some("VEC2") => 2,
            Some("VEC3") => 3,
            Some("VEC4") => 4,
            other => return Err(format!("accessor type {other:?}")),
        };
        let component = acc["componentType"].as_u64().unwrap_or(0);
        let size = match component {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            5125 | 5126 => 4,
            other => return Err(format!("component type {other}")),
        };
        let normalized = acc["normalized"].as_bool().unwrap_or(false);
        let stride = view["byteStride"]
            .as_u64()
            .map_or(size * width, |s| s as usize);
        let start = view["byteOffset"].as_u64().unwrap_or(0) as usize
            + acc["byteOffset"].as_u64().unwrap_or(0) as usize;
        let count = acc["count"].as_u64().unwrap_or(0) as usize;
        let mut rows = Vec::with_capacity(count);
        for i in 0..count {
            let mut row = Vec::with_capacity(width);
            for k in 0..width {
                let at = start + i * stride + k * size;
                let raw = blob
                    .get(at..at + size)
                    .ok_or("accessor runs past the buffer")?;
                let value = match component {
                    5126 => f32::from_le_bytes(raw.try_into().unwrap()),
                    5125 => u32::from_le_bytes(raw.try_into().unwrap()) as f32,
                    5123 => {
                        let v = u16::from_le_bytes(raw.try_into().unwrap()) as f32;
                        if normalized { v / 65535. } else { v }
                    }
                    5122 => {
                        let v = i16::from_le_bytes(raw.try_into().unwrap()) as f32;
                        if normalized { (v / 32767.).max(-1.) } else { v }
                    }
                    5121 => {
                        let v = raw[0] as f32;
                        if normalized { v / 255. } else { v }
                    }
                    _ => {
                        let v = raw[0] as i8 as f32;
                        if normalized { (v / 127.).max(-1.) } else { v }
                    }
                };
                row.push(value);
            }
            rows.push(row);
        }
        Ok(rows)
    };
    let mut models = Vec::new();
    for mesh in doc["meshes"].as_array().into_iter().flatten() {
        let key = mesh["name"]
            .as_str()
            .ok_or("a mesh without a name")?
            .to_owned();
        let mut model = Model {
            key,
            positions: Vec::new(),
            normals: Some(Vec::new()),
            colors: Some(Vec::new()),
            uvs: Some(Vec::new()),
            group: None,
            code_hash: mesh["extras"]["code_hash"].as_str().map(str::to_owned),
        };
        for prim in mesh["primitives"].as_array().into_iter().flatten() {
            if prim["mode"].as_u64().unwrap_or(4) != 4 {
                continue;
            }
            let attrs = &prim["attributes"];
            let get = |name: &str| {
                (!attrs[name].is_null())
                    .then(|| accessor(&attrs[name]))
                    .transpose()
            };
            let p = get("POSITION")?.ok_or("a primitive without positions")?;
            let (n, c, t) = (get("NORMAL")?, get("COLOR_0")?, get("TEXCOORD_0")?);
            let order: Vec<usize> = match prim.get("indices") {
                Some(i) => accessor(i)?.into_iter().map(|r| r[0] as usize).collect(),
                None => (0..p.len()).collect(),
            };
            for i in order {
                let row = |rows: &Vec<Vec<f32>>| rows.get(i).cloned().ok_or("index out of range");
                let pos = row(&p)?;
                model.positions.push([pos[0], pos[1], pos[2]]);
                match (&n, &mut model.normals) {
                    (Some(n), Some(out)) => {
                        let v = row(n)?;
                        out.push([v[0], v[1], v[2]]);
                    }
                    _ => model.normals = None,
                }
                match (&c, &mut model.colors) {
                    (Some(c), Some(out)) => {
                        let v = row(c)?;
                        out.push([v[0], v[1], v[2], v.get(3).copied().unwrap_or(1.)]);
                    }
                    _ => model.colors = None,
                }
                match (&t, &mut model.uvs) {
                    (Some(t), Some(out)) => {
                        let v = row(t)?;
                        out.push([v[0], v[1]]);
                    }
                    _ => model.uvs = None,
                }
            }
        }
        if model.positions.len() % 3 != 0 || model.positions.is_empty() {
            return Err(format!("{}: not a whole number of triangles", model.key));
        }
        models.push(model);
    }
    Ok(models)
}

pub(super) fn write(models: &[&Model]) -> Vec<u8> {
    let mut blob: Vec<u8> = Vec::new();
    let (mut views, mut accessors, mut meshes, mut nodes) = (vec![], vec![], vec![], vec![]);
    let mut push = |rows: &mut dyn Iterator<Item = &[f32]>, kind: &str, bounds: bool| -> usize {
        let start = blob.len();
        let (mut count, mut lo, mut hi) = (0, vec![f32::MAX; 4], vec![f32::MIN; 4]);
        let mut width = 0;
        for row in rows {
            width = row.len();
            for (k, v) in row.iter().enumerate() {
                blob.extend(v.to_le_bytes());
                lo[k] = lo[k].min(*v);
                hi[k] = hi[k].max(*v);
            }
            count += 1;
        }
        views.push(json!({"buffer": 0, "byteOffset": start, "byteLength": blob.len() - start}));
        let mut acc = json!({"bufferView": views.len() - 1, "componentType": 5126, "count": count, "type": kind});
        if bounds && count > 0 {
            acc["min"] = json!(lo[..width]);
            acc["max"] = json!(hi[..width]);
        }
        accessors.push(acc);
        accessors.len() - 1
    };
    for model in models {
        let mut attrs = json!({
            "POSITION": push(&mut model.positions.iter().map(|v| &v[..]), "VEC3", true),
        });
        if let Some(n) = &model.normals {
            attrs["NORMAL"] = json!(push(&mut n.iter().map(|v| &v[..]), "VEC3", false));
        }
        if let Some(c) = &model.colors {
            attrs["COLOR_0"] = json!(push(&mut c.iter().map(|v| &v[..]), "VEC4", false));
        }
        if let Some(t) = &model.uvs {
            attrs["TEXCOORD_0"] = json!(push(&mut t.iter().map(|v| &v[..]), "VEC2", false));
        }
        meshes.push(json!({
            "name": model.key,
            "primitives": [{"attributes": attrs, "mode": 4}],
            "extras": {"group": model.group, "code_hash": model.code_hash},
        }));
        nodes.push(json!({"name": model.key, "mesh": meshes.len() - 1}));
    }
    let mut doc = json!({"asset": {"version": "2.0", "generator": "shipvivor --export-models"}});
    if !meshes.is_empty() {
        doc["scene"] = json!(0);
        doc["scenes"] = json!([{"nodes": (0..nodes.len()).collect::<Vec<_>>()}]);
        doc["nodes"] = json!(nodes);
        doc["meshes"] = json!(meshes);
        doc["accessors"] = json!(accessors);
        doc["bufferViews"] = json!(views);
        doc["buffers"] = json!([{"byteLength": blob.len()}]);
    }
    let mut text = serde_json::to_vec(&doc).expect("JSON serialises");
    while text.len() % 4 != 0 {
        text.push(b' ');
    }
    let mut body = Vec::new();
    body.extend((text.len() as u32).to_le_bytes());
    body.extend(JSON_CHUNK.to_le_bytes());
    body.extend(text);
    if !meshes.is_empty() {
        body.extend((blob.len() as u32).to_le_bytes());
        body.extend(BIN_CHUNK.to_le_bytes());
        body.extend(&blob);
    }
    let mut out = Vec::with_capacity(12 + body.len());
    out.extend(MAGIC.to_le_bytes());
    out.extend(2u32.to_le_bytes());
    out.extend((12 + body.len() as u32).to_le_bytes());
    out.extend(body);
    out
}
