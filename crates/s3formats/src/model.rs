//! MODL / MLOD meshes with VRTF, VBUF, IBUF and MATD materials.

use std::collections::HashMap;

use crate::rcol::{ChunkRef, Rcol};
use crate::util::{Eof, R, Reader};
use s3pkg::{PackageSet, ResourceKey, types};

pub const P_DIFFUSE_MAP: u32 = 0x6CC0FD85;
pub const P_NORMAL_MAP: u32 = 0x6E56548A;
pub const P_SPECULAR_MAP: u32 = 0xAD528A60;
pub const P_ALPHA_MAP: u32 = 0xC3FAAC4F;
pub const P_MULTIPLY_MAP: u32 = 0xCD869A45;
pub const P_UV_SCALES: u32 = 0x420520E9;
pub const P_DIFFUSE: u32 = 0x637DAA05;
pub const P_ALPHA_THRESHOLD: u32 = 0xE77A2B60;
pub const P_TRANSPARENCY: u32 = 0x05D22FD3;

pub const SHADER_DROP_SHADOW: u32 = 0xC09C7582;
pub const SHADER_SHADOW_MAP: u32 = 0x21FE207D;
pub const SHADER_PHONG_ALPHA: u32 = 0xFC5FC212;
pub const SHADER_FOLIAGE: u32 = 0x4549E22E;
pub const SHADER_GLASS_OBJECTS: u32 = 0x492ECA7C;
pub const SHADER_GLASS_TRANSLUCENT: u32 = 0x849CF021;
pub const SHADER_GLASS_FENCES: u32 = 0x52986C62;
pub const SHADER_GLASS_PORTALS: u32 = 0x81DD204D;
pub const SHADER_GLASS_RABBIT: u32 = 0x265FFAA1;
pub const SHADER_SIM_GLASS: u32 = 0x5EDA9CDE;
pub const SHADER_SIM_HAIR: u32 = 0x84FD7152;
pub const SHADER_SIM_EYELASHES: u32 = 0x9D9DA161;
pub const SHADER_LOT_IMPOSTER: u32 = 0x68601DE3;
pub const SHADER_ADDITIVE: u32 = 0x5AF16731;

#[derive(Clone, Debug)]
pub enum ParamValue {
    Float(Vec<f32>),
    Int(i32),
    /// Texture as a resolved resource key.
    Texture(ResourceKey),
    Raw,
}

#[derive(Clone, Debug, Default)]
pub struct Material {
    pub shader: u32,
    pub params: HashMap<u32, ParamValue>,
}

impl Material {
    pub fn texture(&self, name: u32) -> Option<ResourceKey> {
        match self.params.get(&name) {
            Some(ParamValue::Texture(k)) => Some(*k),
            _ => None,
        }
    }

    pub fn floats(&self, name: u32) -> Option<&[f32]> {
        match self.params.get(&name) {
            Some(ParamValue::Float(v)) => Some(v),
            _ => None,
        }
    }

    pub fn is_shadow(&self) -> bool {
        matches!(self.shader, SHADER_DROP_SHADOW | SHADER_SHADOW_MAP)
    }

    pub fn is_alpha_blended(&self) -> bool {
        matches!(
            self.shader,
            SHADER_PHONG_ALPHA
                | SHADER_GLASS_OBJECTS
                | SHADER_GLASS_TRANSLUCENT
                | SHADER_GLASS_FENCES
                | SHADER_GLASS_PORTALS
                | SHADER_GLASS_RABBIT
                | SHADER_SIM_GLASS
                | SHADER_ADDITIVE
        )
    }

    pub fn is_alpha_tested(&self) -> bool {
        matches!(self.shader, SHADER_FOLIAGE | SHADER_SIM_HAIR | SHADER_SIM_EYELASHES)
            || self.params.contains_key(&P_ALPHA_THRESHOLD)
    }
}

/// Parses an MTNF/MTRL block. `tex` maps a raw texture reference word to a key.
pub fn parse_mtnf(d: &[u8], start: usize, tex: &dyn Fn(u32) -> Option<ResourceKey>) -> R<HashMap<u32, ParamValue>> {
    let mut r = Reader::at(d, start);
    let tag = r.fourcc()?;
    let _unk = r.u32()?;
    if &tag == b"MTNF" {
        let _size = r.u32()?;
    } else {
        let _a = r.u16()?;
        let _b = r.u16()?;
    }
    let n = r.i32()?.max(0) as usize;
    if n > 1024 {
        return Err(Eof);
    }
    let mut params = HashMap::new();
    for _ in 0..n {
        let name = r.u32()?;
        let dtype = r.u32()?;
        let words = r.i32()?.max(0) as usize;
        let offset = r.u32()? as usize;
        let mut v = Reader::at(d, start + offset);
        let value = match (dtype, words) {
            (1, 1..=16) => {
                let mut f = Vec::with_capacity(words);
                for _ in 0..words {
                    f.push(v.f32()?);
                }
                ParamValue::Float(f)
            }
            (2, _) => ParamValue::Int(v.i32()?),
            (4, 4) => match tex(v.u32()?) {
                Some(k) => ParamValue::Texture(k),
                None => ParamValue::Raw,
            },
            (4, 5) => {
                let i = v.u64()?;
                let t = v.u32()?;
                let g = v.u32()?;
                ParamValue::Texture(ResourceKey::new(t, g, i))
            }
            _ => ParamValue::Raw,
        };
        params.insert(name, value);
    }
    Ok(params)
}

fn parse_matd(rcol: &Rcol, d: &[u8]) -> R<Material> {
    let mut r = Reader::new(d);
    let tag = r.fourcc()?;
    if &tag != b"MATD" {
        return Err(Eof);
    }
    let version = r.u32()?;
    let _name = r.u32()?;
    let shader = r.u32()?;
    let _len = r.u32()?;
    if version >= 0x103 {
        let _video = r.u32()?;
        let _painting = r.u32()?;
    }
    let params = parse_mtnf(d, r.pos, &|raw| rcol.external_key(raw))?;
    Ok(Material { shader, params })
}

/// A material stored as a resource of its own (an RCOL holding one MATD).
pub fn load_matd_resource(pkgs: &PackageSet, key: &ResourceKey) -> Option<Material> {
    let data = pkgs.read(key).or_else(|| pkgs.read_ti(key.t, key.i))?;
    let rcol = Rcol::parse(&data).ok()?;
    let i = rcol.find_tag(b"MATD")?;
    parse_matd(&rcol, rcol.chunk_data(i)?).ok()
}

/// Resolves a material reference (MATD, or MTST -> default MATD).
/// A model's material sets (MTST): for each, its default material's chunk and its states'
/// (state hash, material chunk), for looking over (`MTST=<modl hex> s3bake --model-name x`).
pub fn material_sets(pkgs: &PackageSet, modl_key: &ResourceKey) -> Vec<(u32, Vec<(u32, u32)>)> {
    let Some(data) = pkgs.read(modl_key) else { return Vec::new() };
    let Ok(rcol) = Rcol::parse(&data) else { return Vec::new() };
    let mut out = Vec::new();
    for i in 0..rcol.chunks.len() {
        let Some(d) = rcol.chunk_data(i) else { continue };
        if d.get(0..4) != Some(b"MTST") {
            continue;
        }
        let mut r = Reader::new(d);
        let (Ok(_), Ok(_ver), Ok(_name), Ok(default), Ok(n)) = (r.u32(), r.u32(), r.u32(), r.u32(), r.u32()) else { continue };
        let entries = (0..n.min(32)).filter_map(|_| Some((r.u32().ok()?, r.u32().ok()?))).collect();
        out.push((default, entries));
    }
    out
}

/// A model's material sets' states' materials' textures (state hash, parameter, texture), for
/// looking over.
pub fn material_set_textures(pkgs: &PackageSet, modl_key: &ResourceKey) -> Vec<(u32, u32, ResourceKey)> {
    let Some(data) = pkgs.read(modl_key) else { return Vec::new() };
    let Ok(rcol) = Rcol::parse(&data) else { return Vec::new() };
    let mut out = Vec::new();
    for (_, states) in material_sets(pkgs, modl_key) {
        for (chunk, state) in states {
            if let Some(m) = resolve_material(&rcol, chunk, 1) {
                for (p, v) in &m.params {
                    if let ParamValue::Texture(k) = v {
                        out.push((state, *p, *k));
                    }
                }
            }
        }
    }
    out
}

fn resolve_material(rcol: &Rcol, raw: u32, depth: u32) -> Option<Material> {
    if depth > 4 {
        return None;
    }
    let (_, d) = rcol.resolve(raw)?;
    match &d[0..4] {
        b"MATD" => parse_matd(rcol, d).ok(),
        b"MTST" => {
            let mut r = Reader::new(d);
            r.skip(12).ok()?;
            let default = r.u32().ok()?;
            resolve_material(rcol, default, depth + 1)
        }
        _ => None,
    }
}

#[derive(Clone, Copy, Debug)]
struct VElem {
    usage: u8,
    usage_index: u8,
    format: u8,
    offset: u8,
}

struct Vrtf {
    stride: usize,
    elems: Vec<VElem>,
}

fn parse_vrtf(d: &[u8]) -> R<Vrtf> {
    let mut r = Reader::new(d);
    let _tag = r.fourcc()?;
    let _ver = r.u32()?;
    let stride = r.i32()? as usize;
    let n = r.i32()?.max(0) as usize;
    let extended = r.u32()? != 0;
    let mut elems = Vec::with_capacity(n);
    for _ in 0..n {
        let e = if extended {
            VElem {
                usage: r.u32()? as u8,
                usage_index: r.u32()? as u8,
                format: r.u32()? as u8,
                offset: r.u32()? as u8,
            }
        } else {
            VElem { usage: r.u8()?, usage_index: r.u8()?, format: r.u8()?, offset: r.u8()? }
        };
        elems.push(e);
    }
    Ok(Vrtf { stride, elems })
}

fn decode_ibuf(d: &[u8]) -> R<Vec<u32>> {
    let mut r = Reader::new(d);
    let _tag = r.fourcc()?;
    let _ver = r.u32()?;
    let flags = r.u32()?;
    let _dl = r.u32()?;
    let delta = flags & 1 != 0;
    let wide = flags & 2 != 0;
    let mut out = Vec::new();
    let mut last: i64 = 0;
    if wide {
        while r.remaining() >= 4 {
            let v = r.i32()? as i64;
            let cur = if delta { last + v } else { v };
            out.push(cur as u32);
            last = cur;
        }
    } else {
        while r.remaining() >= 2 {
            let v = r.i16()? as i64;
            let cur = if delta { (last + v) & 0xFFFF } else { v & 0xFFFF };
            out.push(cur as u32);
            last = cur;
        }
    }
    Ok(out)
}

/// One drawable mesh group with decoded vertex attributes (game coordinates).
#[derive(Clone, Debug, Default)]
pub struct MeshData {
    pub name_hash: u32,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    /// Second texture coordinate set: the zw half of a float4 texcoord0, else texcoord1 (empty when absent).
    pub uvs1: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub material: Material,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    /// Geometry states (FNV-32 of the state's name, like a dish's `full`, `half` and `empty`),
    /// each its own run of the index buffer over the same vertices.
    pub states: Vec<(u32, Vec<u32>)>,
    /// The rig bones the mesh is skinned to (FNV-32 of their names; a fridge's door bone), and
    /// each vertex's four bones (indices into `joints`) and weights; empty when unskinned.
    pub joints: Vec<u32>,
    pub blend_indices: Vec<[u8; 4]>,
    pub blend_weights: Vec<[f32; 4]>,
    /// Its material's other states' looks (a toilet `Dirty`, `VeryDirty` or `Clogged`: see
    /// `STATE_*`): a texture of their own, or (`true`) a dirt overlay drawn over its own.
    pub state_textures: Vec<(u32, ResourceKey, bool)>,
    /// The MLOD mesh's flags (`MESH_*`: a basin's inside, a shadow caster...).
    pub flags: u32,
    /// Its skin controller's bones (SKIN): each bone's name hash and the inverse of where the
    /// mesh was made round it (a 4x3 matrix, by rows), which may differ from the rig's rest
    /// pose (a snake charming basket's lid made lying off it, its rig resting it on).
    pub skin: Vec<(u32, [f32; 12])>,
}

/// A skin controller (SKIN, 0x01D0E76B): its tag and version, its bones' name hashes, then a
/// 4x3 inverse bind matrix for each.
pub fn parse_skin(d: &[u8]) -> Option<Vec<(u32, [f32; 12])>> {
    let mut r = Reader::new(d);
    if &r.fourcc().ok()? != b"SKIN" {
        return None;
    }
    let _version = r.u32().ok()?;
    let n = r.u32().ok()? as usize;
    if n > 512 {
        return None;
    }
    let names: Vec<u32> = (0..n).map(|_| r.u32()).collect::<Result<_, _>>().ok()?;
    let mut out = Vec::with_capacity(n);
    for name in names {
        let mut f = [0.0f32; 12];
        for x in &mut f {
            *x = r.f32().ok()?;
        }
        out.push((name, f));
    }
    Some(out)
}

/// A mesh that's the inside of a basin (a sink's bowl), the game drawing it through the counter
/// it's set in (MLOD `MeshFlags.BasinInterior`).
pub const MESH_BASIN_INTERIOR: u32 = 0x01;

/// Material states (the MTST's), as the game's `SetMaterial` names them.
pub const STATE_DIRTY: u32 = 0xEEAB4327;
pub const STATE_VERY_DIRTY: u32 = 0x2E5DF9BB;
pub const STATE_CLOGGED: u32 = 0x257FB026;
pub const STATE_BURNT: u32 = 0xC3867C32;
/// A board breaker's board as one of its kinds (`Board.GetMaterialStateName`: foam, balsa wood,
/// oak, thin stone).
pub const STATE_FOAM: u32 = state_hash("Foam");
pub const STATE_BALSA: u32 = state_hash("Balsa");
pub const STATE_OAK: u32 = state_hash("Oak");
pub const STATE_STONE: u32 = state_hash("Stone");
/// A nectar maker's fruit once it's squished (`NectarMaker.UpdateVisualState`).
pub const STATE_FRUIT_SQUISHED: u32 = state_hash("fruitSquished");
/// The picket signs' pictures, as city hall's protest has them (`CityHall.mPicketSignFileNames`,
/// the sign's `SetMaterial`).
pub const PICKET_SIGNS: [&str; 15] = [
    "SignPicketAtoms",
    "SignPicketClown",
    "SignPicketComputer",
    "SignPicketHandcuffs",
    "SignPicketNoAstronauts",
    "SignPicketNoBeetles",
    "SignPicketNoJellyfish",
    "SignPicketNoLamas",
    "SignPicketNoLochNessMonster",
    "SignPicketNoMasks",
    "SignPicketNoRings",
    "SignPicketNoUnicorn",
    "SignPicketPoliceCar",
    "SignPicketRadioactive",
    "SignPicketYeti",
];

/// Whether a material state's one whose look is kept (those above).
fn kept_state(state: u32) -> bool {
    matches!(state, STATE_DIRTY | STATE_VERY_DIRTY | STATE_CLOGGED | STATE_BURNT | STATE_FOAM | STATE_BALSA | STATE_OAK | STATE_STONE | STATE_FRUIT_SQUISHED)
        || PICKET_SIGNS.iter().any(|n| state_hash(n) == state)
}

/// A material state's name hashed as `SetMaterial` hashes it (the lower-case FNV-32).
pub const fn state_hash(name: &str) -> u32 {
    let b = name.as_bytes();
    let mut h: u32 = 0x811C9DC5;
    let mut i = 0;
    while i < b.len() {
        h = h.wrapping_mul(0x01000193);
        h ^= b[i].to_ascii_lowercase() as u32;
        i += 1;
    }
    h
}

/// A dirty material's dirt, drawn over its diffuse (an RGBA mask in the object's UV space).
pub const P_DIRT_OVERLAY: u32 = 0x48372E62;

/// A material set's states' looks (those of `STATE_*`): their own diffuse where it differs from
/// the default's, or the dirt overlay drawn over it.
fn state_textures(rcol: &Rcol, raw: u32, default: &Material) -> Vec<(u32, ResourceKey, bool)> {
    let Some((_, d)) = rcol.resolve(raw) else { return Vec::new() };
    if d.get(0..4) != Some(b"MTST") {
        return Vec::new();
    }
    let mut r = Reader::new(d);
    let (Ok(_), Ok(_), Ok(_), Ok(_), Ok(n)) = (r.u32(), r.u32(), r.u32(), r.u32(), r.u32()) else { return Vec::new() };
    let base = default.texture(P_DIFFUSE_MAP);
    (0..n.min(32))
        .filter_map(|_| Some((r.u32().ok()?, r.u32().ok()?)))
        .filter(|(_, state)| kept_state(*state))
        .filter_map(|(chunk, state)| {
            let m = resolve_material(rcol, chunk, 1)?;
            match m.texture(P_DIFFUSE_MAP) {
                Some(t) if Some(t) != base => Some((state, t, false)),
                _ => m.texture(P_DIRT_OVERLAY).map(|o| (state, o, true)),
            }
        })
        .collect()
}

fn color_ubyte4_vec(e: &[u8]) -> [f32; 3] {
    let f = |c: u8| if c == 0 { -1.0 } else { (c as f32 + 1.0) / 128.0 - 1.0 };
    [f(e[2]), f(e[1]), f(e[0])]
}

/// Decodes every mesh in an MLOD chunk of `rcol`.
pub fn decode_mlod(rcol: &Rcol, mlod: &[u8]) -> R<Vec<MeshData>> {
    let mut r = Reader::new(mlod);
    let tag = r.fourcc()?;
    if &tag != b"MLOD" {
        return Err(Eof);
    }
    let version = r.u32()?;
    let count = r.i32()?.max(0) as usize;
    let mut ibuf_cache: HashMap<usize, Vec<u32>> = HashMap::new();
    let mut out = Vec::new();
    for _ in 0..count {
        let size = r.u32()? as usize;
        let start = r.pos;
        let name_hash = r.u32()?;
        let material_ref = r.u32()?;
        let vrtf_ref = r.u32()?;
        let vbuf_ref = r.u32()?;
        let ibuf_ref = r.u32()?;
        let prim_flags = r.u32()?;
        let prim = prim_flags & 0xFF;
        let stream_offset = r.u32()? as usize;
        let _start_vertex = r.i32()?;
        let start_index = r.i32()?.max(0) as usize;
        let _min_vertex = r.i32()?;
        let vertex_count = r.i32()?.max(0) as usize;
        let prim_count = r.i32()?.max(0) as usize;
        let bmin = r.vec3()?;
        let bmax = r.vec3()?;
        // Skin controller, joints, scale offset, then the geometry states.
        let mut states_raw: Vec<(u32, usize, usize)> = Vec::new();
        let mut joint_refs: Vec<u32> = Vec::new();
        let skin_ref = r.u32().unwrap_or(0);
        if let Ok(joints) = r.u32()
            && (0..joints.min(256)).all(|_| r.u32().map(|j| joint_refs.push(j)).is_ok())
            && r.u32().is_ok()
            && let Ok(n) = r.u32()
        {
            for _ in 0..n.min(64) {
                let (Ok(name), Ok(si), Ok(_), Ok(_), Ok(pc)) = (r.u32(), r.i32(), r.i32(), r.i32(), r.i32()) else { break };
                states_raw.push((name, si.max(0) as usize, pc.max(0) as usize));
            }
        }
        let _ = version;
        r.pos = start + size;

        if prim != 3 || vrtf_ref == 0 {
            continue;
        }
        let material = resolve_material(rcol, material_ref, 0).unwrap_or_default();
        if material.is_shadow() {
            continue;
        }
        let Some((_, vrtf_d)) = rcol.resolve(vrtf_ref) else { continue };
        let Some((vbuf_i, vbuf_d)) = rcol.resolve(vbuf_ref) else { continue };
        let Some((ibuf_i, ibuf_d)) = rcol.resolve(ibuf_ref) else { continue };
        if rcol.chunks[vbuf_i].key.t == 0x0229684B {
            continue;
        }
        let vrtf = parse_vrtf(vrtf_d)?;
        let vdata = vbuf_d.get(16..).ok_or(Eof)?;
        if !ibuf_cache.contains_key(&ibuf_i) {
            ibuf_cache.insert(ibuf_i, decode_ibuf(ibuf_d)?);
        }
        let all_idx = &ibuf_cache[&ibuf_i];
        let uv_scales = material.floats(P_UV_SCALES).map(|v| v.to_vec()).unwrap_or_default();

        let mut m = MeshData {
            name_hash,
            bounds_min: bmin,
            bounds_max: bmax,
            joints: joint_refs,
            flags: prim_flags >> 8,
            skin: if skin_ref != 0 { rcol.resolve(skin_ref).and_then(|(_, d)| parse_skin(d)).unwrap_or_default() } else { Vec::new() },
            ..Default::default()
        };
        let skinned = !m.joints.is_empty() && vrtf.elems.iter().any(|e| e.usage == 3);
        m.positions.reserve(vertex_count);
        let mut has_normal = false;
        let mut has_uv = false;
        for v in 0..vertex_count {
            let base = stream_offset + v * vrtf.stride;
            let Some(vert) = vdata.get(base..base + vrtf.stride) else { return Err(Eof) };
            let mut pos = [0.0f32; 3];
            let mut nrm = [0.0, 1.0, 0.0];
            let mut uv = [0.0f32; 2];
            let mut uv1 = None;
            let mut uv0_zw = None;
            let mut bones = [0u8; 4];
            let mut weights = [1.0f32, 0.0, 0.0, 0.0];
            for e in &vrtf.elems {
                let o = e.offset as usize;
                let b = &vert[o.min(vert.len())..];
                let f32_at = |i: usize| f32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap());
                let i16_at = |i: usize| i16::from_le_bytes(b[i * 2..i * 2 + 2].try_into().unwrap());
                let u16_at = |i: usize| u16::from_le_bytes(b[i * 2..i * 2 + 2].try_into().unwrap());
                match e.usage {
                    0 => {
                        pos = match e.format {
                            2 | 3 if b.len() >= 12 => [f32_at(0), f32_at(1), f32_at(2)],
                            7 | 12 if b.len() >= 8 => {
                                let mut s = u16_at(3) as f32;
                                if s == 0.0 {
                                    s = if e.format == 7 { 32767.0 } else { 512.0 };
                                }
                                [i16_at(0) as f32 / s, i16_at(1) as f32 / s, i16_at(2) as f32 / s]
                            }
                            _ => pos,
                        }
                    }
                    1 if e.format == 5 && b.len() >= 4 => {
                        nrm = color_ubyte4_vec(b);
                        has_normal = true;
                    }
                    1 if (e.format == 2 || e.format == 3) && b.len() >= 12 => {
                        nrm = [f32_at(0), f32_at(1), f32_at(2)];
                        has_normal = true;
                    }
                    2 if e.usage_index <= 1 => {
                        let scale = uv_scales
                            .get(e.usage_index as usize)
                            .copied()
                            .filter(|s| *s != 0.0)
                            .or_else(|| uv_scales.first().copied())
                            .unwrap_or(1.0 / 32767.0);
                        if e.format == 3 && e.usage_index == 0 && b.len() >= 16 {
                            // Float4 texcoord: a second, differently-scaled UV pair (road overlays).
                            uv0_zw = Some([f32_at(2), f32_at(3)]);
                        }
                        let t = match e.format {
                            1 | 3 if b.len() >= 8 => [f32_at(0), f32_at(1)],
                            6 if b.len() >= 4 => [i16_at(0) as f32 * scale, i16_at(1) as f32 * scale],
                            7 if b.len() >= 4 => [i16_at(0) as f32 / 32767.0, i16_at(1) as f32 / 32767.0],
                            _ => [0.0; 2],
                        };
                        if e.usage_index == 0 {
                            uv = t;
                            has_uv = true;
                        } else {
                            uv1 = Some(t);
                        }
                    }
                    // Blend indices (UByte4) and weights (ColorUByte4, stored BGRA like the
                    // normals; or UByte4N; or floats).
                    3 if b.len() >= 4 => bones = [b[0], b[1], b[2], b[3]],
                    4 => {
                        weights = match e.format {
                            5 if b.len() >= 4 => [b[2] as f32 / 255.0, b[1] as f32 / 255.0, b[0] as f32 / 255.0, b[3] as f32 / 255.0],
                            8 | 4 if b.len() >= 4 => [b[0] as f32 / 255.0, b[1] as f32 / 255.0, b[2] as f32 / 255.0, b[3] as f32 / 255.0],
                            3 if b.len() >= 16 => [f32_at(0), f32_at(1), f32_at(2), f32_at(3)],
                            _ => weights,
                        }
                    }
                    _ => {}
                }
            }
            if skinned {
                m.blend_indices.push(bones);
                m.blend_weights.push(weights);
            }
            let l = (nrm[0] * nrm[0] + nrm[1] * nrm[1] + nrm[2] * nrm[2]).sqrt();
            if l > 1e-6 {
                nrm = [nrm[0] / l, nrm[1] / l, nrm[2] / l];
            }
            m.positions.push(pos);
            m.normals.push(nrm);
            m.uvs.push(uv);
            if let Some(t) = uv0_zw.or(uv1) {
                m.uvs1.push(t);
            }
        }
        let _ = (has_normal, has_uv);
        let end = start_index + prim_count * 3;
        let Some(idx) = all_idx.get(start_index..end) else { continue };
        m.indices = idx.iter().map(|&i| i.min(vertex_count.saturating_sub(1) as u32)).collect();
        for (name, si, pc) in states_raw {
            if let Some(s) = all_idx.get(si..si + pc * 3) {
                m.states.push((name, s.iter().map(|&i| i.min(vertex_count.saturating_sub(1) as u32)).collect()));
            }
        }
        m.state_textures = state_textures(rcol, material_ref, &material);
        m.material = material;
        out.push(m);
    }
    Ok(out)
}

/// LOD entry of a MODL.
#[derive(Clone, Copy, Debug)]
pub struct LodEntry {
    pub reference: u32,
    pub lod_id: u32,
}

pub fn parse_modl(d: &[u8]) -> R<(Vec<LodEntry>, [f32; 3], [f32; 3])> {
    let mut r = Reader::new(d);
    let tag = r.fourcc()?;
    if &tag != b"MODL" {
        return Err(Eof);
    }
    let version = r.u32()?;
    let n = r.i32()?.max(0) as usize;
    let bmin = r.vec3()?;
    let bmax = r.vec3()?;
    if version >= 258 {
        let extra = r.i32()?.max(0) as usize;
        r.skip(extra * 24)?;
        r.skip(8)?;
    }
    let mut lods = Vec::with_capacity(n);
    for _ in 0..n {
        let reference = r.u32()?;
        let _flags = r.u32()?;
        let lod_id = r.u32()?;
        let _minz = r.f32()?;
        let _maxz = r.f32()?;
        lods.push(LodEntry { reference, lod_id });
    }
    Ok((lods, bmin, bmax))
}

/// Loads the highest-detail meshes of a MODL resource (following external MLODs).
pub fn load_model(pkgs: &PackageSet, modl_key: &ResourceKey) -> Option<Vec<MeshData>> {
    let data = pkgs.read(modl_key)?;
    let rcol = Rcol::parse(&data).ok()?;
    let mi = rcol.find_tag(b"MODL")?;
    let (lods, _, _) = parse_modl(rcol.chunk_data(mi)?).ok()?;
    let lod = lods
        .iter()
        .filter(|l| l.lod_id & 0x10000 == 0)
        .min_by_key(|l| l.lod_id)?;
    match rcol.decode_ref(lod.reference) {
        ChunkRef::Chunk(i) => decode_mlod(&rcol, rcol.chunk_data(i)?).ok().map(contain_tub_water),
        ChunkRef::External(i) => {
            let key = *rcol.external.get(i)?;
            load_mlod_resource(pkgs, &key)
        }
        ChunkRef::Null => None,
    }
}

/// fnv32 of the bone a bathtub's water hangs from (raised by the bath's clips).
const TUB_WATER_BONE: u32 = 0x8501_3389;

/// A bathtub's water is a plane a little wider than the tub, the game drawing only what's
/// inside its basin: kept within the tub's own sides (so none of it shows outside them, nor on
/// the floor round the tub while it's empty).
fn contain_tub_water(mut meshes: Vec<MeshData>) -> Vec<MeshData> {
    let water = |m: &MeshData| m.joints.contains(&TUB_WATER_BONE) && m.joints.len() == 1;
    if !meshes.iter().any(water) {
        return meshes;
    }
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for m in meshes.iter().filter(|m| !water(m)) {
        lo = [lo[0].min(m.bounds_min[0]), lo[1].min(m.bounds_min[2])];
        hi = [hi[0].max(m.bounds_max[0]), hi[1].max(m.bounds_max[2])];
    }
    if lo[0] >= hi[0] {
        return meshes;
    }
    let inset = 0.03;
    for m in meshes.iter_mut().filter(|m| water(m)) {
        for p in m.positions.iter_mut() {
            p[0] = p[0].clamp(lo[0] + inset, hi[0] - inset);
            p[2] = p[2].clamp(lo[1] + inset, hi[1] - inset);
        }
        // (Its bounds with it.)
        for a in [0, 2] {
            m.bounds_min[a] = m.positions.iter().map(|p| p[a]).fold(f32::MAX, f32::min);
            m.bounds_max[a] = m.positions.iter().map(|p| p[a]).fold(f32::MIN, f32::max);
        }
    }
    meshes
}

pub fn load_mlod_resource(pkgs: &PackageSet, key: &ResourceKey) -> Option<Vec<MeshData>> {
    let data = pkgs.read(key).or_else(|| pkgs.read_ti(key.t, key.i))?;
    let rcol = Rcol::parse(&data).ok()?;
    let mi = rcol.find_tag(b"MLOD")?;
    decode_mlod(&rcol, rcol.chunk_data(mi)?).ok().map(contain_tub_water)
}

/// Finds the MODL keys referenced by a VPXY resource.
pub fn vpxy_models(d: &[u8]) -> Vec<ResourceKey> {
    let keys = vpxy_keys(d);
    let mut models: Vec<ResourceKey> = keys.iter().filter(|k| k.t == types::MODL).copied().collect();
    if models.is_empty() {
        models = keys.iter().filter(|k| k.t == types::MLOD).copied().collect();
    }
    models
}

pub const T_RSLT: u32 = 0xD3044521;

/// One of an object's slots: where a Sim stands to use it (routing), where things go on it
/// (container) or where an effect plays (effect). Model space, relative to its bone.
#[derive(Clone, Copy, Debug)]
pub struct Slot {
    pub name: u32,
    pub bone: u32,
    /// A container slot's flags (what fits in it; 0 for the rest).
    pub flags: u32,
    pub pos: [f32; 3],
    /// Rotation rows.
    pub rot: [[f32; 3]; 3],
}

#[derive(Clone, Debug, Default)]
pub struct Slots {
    pub routing: Vec<Slot>,
    pub containers: Vec<Slot>,
    pub effects: Vec<Slot>,
}

/// An RSLT (0xD3044521): `u32 version; u32 counts[5]` (routing, container, effect, IK, cone),
/// then for each kind with any: the names, the bones, (containers: flags), a 3x4 row-major
/// matrix each (translation in the last column), and a counted list of slot offsets
/// (`u32 slot; f32 position[3]; f32 rotation[3]`, 28 bytes; not applied here).
pub fn parse_rslt(d: &[u8]) -> Option<Slots> {
    let rcol = Rcol::parse(d).ok()?;
    let c = rcol.chunk_data(rcol.find_tag(b"RSLT")?)?;
    let mut r = Reader::at(c, 4);
    let _ver = r.u32().ok()?;
    let counts: Vec<usize> = (0..5).map(|_| r.u32().map(|v| v as usize)).collect::<Result<_, _>>().ok()?;
    if counts.iter().any(|&n| n > 256) {
        return None;
    }
    let mut section = |n: usize, flags: bool| -> Option<Vec<Slot>> {
        if n == 0 {
            return Some(Vec::new());
        }
        let names: Vec<u32> = (0..n).map(|_| r.u32()).collect::<Result<_, _>>().ok()?;
        let bones: Vec<u32> = (0..n).map(|_| r.u32()).collect::<Result<_, _>>().ok()?;
        let flag_list: Vec<u32> = if flags { (0..n).map(|_| r.u32()).collect::<Result<_, _>>().ok()? } else { vec![0; n] };
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let m: Vec<f32> = (0..12).map(|_| r.f32()).collect::<Result<_, _>>().ok()?;
            out.push(Slot { name: names[i], bone: bones[i], flags: flag_list[i], pos: [m[3], m[7], m[11]], rot: [[m[0], m[1], m[2]], [m[4], m[5], m[6]], [m[8], m[9], m[10]]] });
        }
        let offsets = r.u32().ok()? as usize;
        if offsets > 256 {
            return None;
        }
        for _ in 0..offsets * 7 {
            r.u32().ok()?;
        }
        Some(out)
    };
    let routing = section(counts[0], false)?;
    let containers = section(counts[1], true)?;
    let effects = section(counts[2], false)?;
    Some(Slots { routing, containers, effects })
}

/// Every resource a VPXY refers to (models, lights, materials...).
pub fn vpxy_keys(d: &[u8]) -> Vec<ResourceKey> {
    let Ok(rcol) = Rcol::parse(d) else { return Vec::new() };
    let Some(i) = rcol.find_tag(b"VPXY") else { return Vec::new() };
    let Some(c) = rcol.chunk_data(i) else { return Vec::new() };
    tgi_table_at(c, 8).unwrap_or_default()
}

/// Reads a relative TGI table whose offset field is at `off_pos` ("TGI" order: type, group, instance).
pub fn tgi_table_at(d: &[u8], off_pos: usize) -> R<Vec<ResourceKey>> {
    let mut r = Reader::at(d, off_pos);
    let rel = r.u32()? as usize;
    let mut t = Reader::at(d, off_pos + 4 + rel);
    let n = t.i32()?.max(0) as usize;
    if n > 4096 {
        return Err(Eof);
    }
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let ty = t.u32()?;
        let g = t.u32()?;
        let i = t.u64()?;
        out.push(ResourceKey::new(ty, g, i));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_states_are_hashed_as_the_game_names_them() {
        assert_eq!(state_hash("Dirty"), STATE_DIRTY);
        assert_eq!(state_hash("VeryDirty"), STATE_VERY_DIRTY);
        assert_eq!(state_hash("Burnt"), STATE_BURNT);
        // (The yeti picket sign's state, its picture `signsPicket_yeti`.)
        assert_eq!(state_hash("SignPicketYeti"), 0x3E9F_1889);
    }
}