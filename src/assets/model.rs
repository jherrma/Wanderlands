//! Reading a creature's model before anything draws it.
//!
//! A model is a binary glTF 2.0 file: a tree of named parts, each with faces
//! made of triangles, and its texture inside the file. A file of a pack is
//! untrusted (`AGENTS.md` rules 28 and 35), so every length and index it
//! holds is checked here: a cut-off or damaged file, or one that needs
//! something the game does not read, is an error and never a crash.
//! Animations, skins, cameras and lights in the file are passed over.

use std::fmt;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use gltf::accessor::{DataType, Dimensions};
use gltf::{Gltf, Semantic};

use super::texture::decode_texture;

/// The bytes of the header of a binary glTF file; the length it states
/// counts them.
const HEADER: u32 = 12;

/// A model: its parts, each after the part it hangs on, and the looks their
/// faces show.
#[derive(Debug, Clone)]
pub struct Model {
    pub parts: Vec<ModelPart>,
    pub looks: Vec<ModelLook>,
}

/// One part of a model, such as a leg.
#[derive(Debug, Clone)]
pub struct ModelPart {
    /// The part's name, for moving it.
    pub name: Option<String>,
    /// The part it hangs on, as its place in [`Model::parts`]; `None` for a
    /// part that hangs on the model itself.
    pub parent: Option<usize>,
    /// Where it is, seen from the part it hangs on.
    pub place: Transform,
    /// Its faces, each group with its look, as its place in
    /// [`Model::looks`].
    pub faces: Vec<(Mesh, usize)>,
}

/// How a group of faces looks.
#[derive(Debug, Clone)]
pub struct ModelLook {
    /// The texture, drawn with sharp pixels.
    pub texture: Option<Image>,
    /// The colour the texture is multiplied by.
    pub colour: LinearRgba,
    /// The light it gives off by itself, and the texture of that, which it
    /// multiplies: eyes that glow.
    pub glow: LinearRgba,
    pub glow_texture: Option<Image>,
    /// Whether pixels are left out, partly seen through, or neither.
    pub alpha: AlphaMode,
    /// Whether the faces are seen from behind too.
    pub both_sides: bool,
}

/// Why a model cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ModelError(String);

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn wrong<T>(what: impl fmt::Display) -> Result<T, ModelError> {
    Err(ModelError(what.to_string()))
}

/// The model in the bytes of a binary glTF file.
pub(super) fn decode_model(bytes: &[u8]) -> Result<Model, ModelError> {
    if !bytes.starts_with(b"glTF") {
        return wrong("not a binary glTF file");
    }
    // The reader takes the header's length off the stated one without
    // looking.
    let stated = bytes.get(8..12).and_then(|raw| raw.try_into().ok());
    if stated.map_or(0, u32::from_le_bytes) < HEADER {
        return wrong("cut off or damaged: its header states no length");
    }
    let unread = |error: gltf::Error| ModelError(error.to_string());
    // The reader's own check of the file takes the numbers of a face to be
    // there without looking, so they are looked at first.
    let unchecked = Gltf::from_slice_without_validation(bytes).map_err(unread)?;
    let known = unchecked.as_json();
    let mut named = known
        .meshes
        .iter()
        .flat_map(|mesh| &mesh.primitives)
        .flat_map(|faces| faces.attributes.values());
    if named.any(|numbers| numbers.value() >= known.accessors.len()) {
        return wrong("a face names numbers that are not there");
    }
    let file = Gltf::from_slice(bytes).map_err(unread)?;
    let data = file.blob.as_deref().unwrap_or_default();

    let looks: Vec<ModelLook> = file
        .materials()
        .map(|material| read_look(&material, &file, data))
        .chain(std::iter::once(Ok(ModelLook {
            // The look of faces that name none.
            texture: None,
            colour: LinearRgba::WHITE,
            glow: LinearRgba::BLACK,
            glow_texture: None,
            alpha: AlphaMode::Opaque,
            both_sides: false,
        })))
        .collect::<Result<_, _>>()?;
    let meshes: Vec<Vec<(Mesh, usize)>> = file
        .meshes()
        .map(|mesh| {
            mesh.primitives()
                .map(|faces| {
                    let look = faces.material().index().unwrap_or(looks.len() - 1);
                    Ok((read_faces(&faces, data)?, look))
                })
                .collect()
        })
        .collect::<Result<_, ModelError>>()?;

    let Some(scene) = file.default_scene().or_else(|| file.scenes().next()) else {
        return wrong("it holds no scene");
    };
    let mut parts = Vec::new();
    let mut seen = vec![false; file.nodes().len()];
    let mut waiting: Vec<(gltf::Node, Option<usize>)> =
        scene.nodes().map(|node| (node, None)).collect();
    while let Some((node, parent)) = waiting.pop() {
        // A part hangs on one part at most, and never on itself.
        match seen.get_mut(node.index()) {
            Some(seen) if !*seen => *seen = true,
            _ => return wrong(format!("part {} hangs on two parts", node.index())),
        }
        let (move_by, turn, scale) = node.transform().decomposed();
        let place = Transform {
            translation: Vec3::from_array(move_by),
            rotation: Quat::from_array(turn).normalize(),
            scale: Vec3::from_array(scale),
        };
        if !place.is_finite() {
            return wrong(format!("part {} has no place", node.index()));
        }
        let faces = node
            .mesh()
            .and_then(|mesh| meshes.get(mesh.index()))
            .cloned()
            .unwrap_or_default();
        let at = parts.len();
        parts.push(ModelPart {
            name: node.name().map(str::to_owned),
            parent,
            place,
            faces,
        });
        waiting.extend(node.children().map(|child| (child, Some(at))));
    }
    if parts.iter().all(|part| part.faces.is_empty()) {
        return wrong("it has no faces");
    }
    Ok(Model { parts, looks })
}

/// The look a material of the file gives.
fn read_look(material: &gltf::Material, file: &Gltf, data: &[u8]) -> Result<ModelLook, ModelError> {
    let surface = material.pbr_metallic_roughness();
    let texture = |info: Option<gltf::texture::Info>| {
        info.map(|info| read_texture(&info, file, data)).transpose()
    };
    let [red, green, blue, alpha] = surface.base_color_factor();
    let colour = LinearRgba::new(red, green, blue, alpha);
    let [red, green, blue] = material.emissive_factor();
    let glow = LinearRgba::rgb(red, green, blue);
    if !colour.to_vec4().is_finite() || !glow.to_vec4().is_finite() {
        return wrong("a look has no colour");
    }
    Ok(ModelLook {
        texture: texture(surface.base_color_texture())?,
        colour,
        glow,
        glow_texture: texture(material.emissive_texture())?,
        alpha: match material.alpha_mode() {
            gltf::material::AlphaMode::Opaque => AlphaMode::Opaque,
            gltf::material::AlphaMode::Mask => {
                AlphaMode::Mask(material.alpha_cutoff().unwrap_or(0.5))
            }
            gltf::material::AlphaMode::Blend => AlphaMode::Blend,
        },
        both_sides: material.double_sided(),
    })
}

/// The texture `info` names, which has to be inside the file. It is found by
/// the file's own description: the reader's way to it takes an image that is
/// not described whole to be whole.
fn read_texture(info: &gltf::texture::Info, file: &Gltf, data: &[u8]) -> Result<Image, ModelError> {
    let image = info.texture().source().index();
    let view = file
        .as_json()
        .images
        .get(image)
        .and_then(|image| image.buffer_view)
        .and_then(|view| file.views().nth(view.value()));
    let Some(view) = view else {
        return wrong("a texture is not inside the file");
    };
    let bytes = part_of(data, view.offset(), view.length())?;
    decode_texture(bytes).map_err(|error| ModelError(error.to_string()))
}

/// The mesh of one group of faces.
fn read_faces(faces: &gltf::Primitive, data: &[u8]) -> Result<Mesh, ModelError> {
    if faces.mode() != gltf::mesh::Mode::Triangles {
        return wrong("its faces are not triangles");
    }
    let numbers = |what: &Semantic| match faces.get(what) {
        Some(found) => Ok(found),
        None => wrong(format!("its faces have no {what:?}")),
    };
    let positions = read_vectors::<3>(&numbers(&Semantic::Positions)?, data)?;
    let normals = read_vectors::<3>(&numbers(&Semantic::Normals)?, data)?;
    let uvs = read_vectors::<2>(&numbers(&Semantic::TexCoords(0))?, data)?;
    let corners = positions.len();
    if normals.len() != corners || uvs.len() != corners {
        return wrong("its faces do not have one normal and texture place for each corner");
    }
    let indices = match faces.indices() {
        Some(indices) => read_indices(&indices, data)?,
        None => (0..u32::try_from(corners).unwrap_or(u32::MAX)).collect(),
    };
    if !indices.len().is_multiple_of(3) || indices.iter().any(|&at| at as usize >= corners) {
        return wrong("a face has a corner that is not there");
    }
    Ok(Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices)))
}

/// The `length` bytes of the file's data from `offset` on.
fn part_of(data: &[u8], offset: usize, length: usize) -> Result<&[u8], ModelError> {
    offset
        .checked_add(length)
        .and_then(|end| data.get(offset..end))
        .ok_or_else(|| ModelError("cut off: it names data beyond its end".to_owned()))
}

/// The bytes of each element of `accessor`, each `size` bytes long.
fn elements<'a>(
    accessor: &gltf::Accessor,
    data: &'a [u8],
    size: usize,
) -> Result<Vec<&'a [u8]>, ModelError> {
    let Some(view) = accessor.view().filter(|_| accessor.sparse().is_none()) else {
        return wrong("it stores its numbers in a way the game does not read");
    };
    let bytes = part_of(data, view.offset(), view.length())?;
    let step = view.stride().unwrap_or(size);
    let mut found = Vec::new();
    // Every element takes at least one step of the view, so the count is
    // checked against the bytes before anything is kept.
    if step == 0 || accessor.count() > bytes.len() / step + 1 {
        return wrong("it names more numbers than it holds");
    }
    for index in 0..accessor.count() {
        let element = index
            .checked_mul(step)
            .and_then(|at| at.checked_add(accessor.offset()))
            .ok_or_else(|| ModelError("it names data beyond its end".to_owned()))?;
        found.push(part_of(bytes, element, size)?);
    }
    Ok(found)
}

/// The vectors of `N` numbers in `accessor`.
fn read_vectors<const N: usize>(
    accessor: &gltf::Accessor,
    data: &[u8],
) -> Result<Vec<[f32; N]>, ModelError> {
    if accessor.data_type() != DataType::F32 || accessor.dimensions().multiplicity() != N {
        return wrong(format!("a corner is not given by {N} float numbers"));
    }
    let mut vectors = Vec::new();
    for element in elements(accessor, data, N * 4)? {
        let mut vector = [0.0; N];
        for (number, raw) in vector.iter_mut().zip(element.as_chunks().0) {
            *number = f32::from_le_bytes(*raw);
        }
        if vector.iter().any(|number| !number.is_finite()) {
            return wrong("a corner is not a number");
        }
        vectors.push(vector);
    }
    Ok(vectors)
}

/// The corners each triangle names, in `accessor`.
fn read_indices(accessor: &gltf::Accessor, data: &[u8]) -> Result<Vec<u32>, ModelError> {
    let size = accessor.data_type().size();
    let whole = matches!(
        accessor.data_type(),
        DataType::U8 | DataType::U16 | DataType::U32
    );
    if !whole || accessor.dimensions() != Dimensions::Scalar {
        return wrong("its faces do not name their corners by whole numbers");
    }
    let read = |raw: &[u8]| {
        raw.iter()
            .rev()
            .fold(0, |number: u32, &byte| number << 8 | u32::from(byte))
    };
    let found = elements(accessor, data, size)?;
    Ok(found.into_iter().map(read).collect())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A picture of one pixel, as every texture in a model is stored: PNG.
    fn one_pixel() -> Vec<u8> {
        super::super::built_in::BuiltIn::find("wanderlands:block/dirt")
            .unwrap_or_default()
            .to_vec()
    }

    /// A binary glTF file of the description `json` and the data `data`.
    fn file(json: &str, data: &[u8]) -> Vec<u8> {
        let mut json = json.as_bytes().to_vec();
        json.resize(json.len().next_multiple_of(4), b' ');
        let mut data = data.to_vec();
        data.resize(data.len().next_multiple_of(4), 0);
        let mut out = b"glTF".to_vec();
        let length = 12 + 8 + json.len() + 8 + data.len();
        out.extend_from_slice(&2_u32.to_le_bytes());
        out.extend_from_slice(&(length as u32).to_le_bytes());
        for (kind, chunk) in [(b"JSON", &json), (b"BIN\0", &data)] {
            out.extend_from_slice(&(chunk.len() as u32).to_le_bytes());
            out.extend_from_slice(kind);
            out.extend_from_slice(chunk);
        }
        out
    }

    /// The nodes of [`small_model`]: a body with a head on it.
    const BODY_AND_HEAD: &str = r#"[
        { "name": "body", "mesh": 0, "children": [1] },
        { "name": "head", "mesh": 0, "translation": [0, 1, -0.5] }
    ]"#;

    /// A model of one triangle for each node of `nodes` that shows it, whose
    /// second corner is the corner number `second`.
    fn small_model(nodes: &str, second: u16) -> Vec<u8> {
        let mut data = Vec::new();
        for number in [
            0.0_f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, // positions
            0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, // normals
            0.0, 0.0, 1.0, 0.0, 0.0, 1.0, // texture places
        ] {
            data.extend_from_slice(&number.to_le_bytes());
        }
        for corner in [0, second, 2, 0] {
            data.extend_from_slice(&corner.to_le_bytes());
        }
        let picture = one_pixel();
        let json = format!(
            r#"{{
            "asset": {{ "version": "2.0" }}, "scene": 0, "scenes": [{{ "nodes": [0] }}],
            "nodes": {nodes},
            "meshes": [{{ "primitives": [{{ "attributes":
                {{ "POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2 }}, "indices": 3, "material": 0 }}] }}],
            "materials": [{{ "pbrMetallicRoughness": {{ "baseColorTexture": {{ "index": 0 }} }} }}],
            "textures": [{{ "source": 0 }}],
            "images": [{{ "bufferView": 4, "mimeType": "image/png" }}],
            "accessors": [
                {{ "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                   "min": [0, 0, 0], "max": [1, 1, 0] }},
                {{ "bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC3" }},
                {{ "bufferView": 2, "componentType": 5126, "count": 3, "type": "VEC2" }},
                {{ "bufferView": 3, "componentType": 5123, "count": 3, "type": "SCALAR" }}
            ],
            "bufferViews": [
                {{ "buffer": 0, "byteOffset": 0, "byteLength": 36 }},
                {{ "buffer": 0, "byteOffset": 36, "byteLength": 36 }},
                {{ "buffer": 0, "byteOffset": 72, "byteLength": 24 }},
                {{ "buffer": 0, "byteOffset": 96, "byteLength": 6 }},
                {{ "buffer": 0, "byteOffset": 104, "byteLength": {} }}
            ],
            "buffers": [{{ "byteLength": {} }}] }}"#,
            picture.len(),
            104 + picture.len(),
        );
        data.extend_from_slice(&picture);
        file(&json, &data)
    }

    /// A whole, small model for the tests of other files.
    pub(crate) fn body_and_head() -> Vec<u8> {
        small_model(BODY_AND_HEAD, 1)
    }

    #[test]
    fn a_model_gives_its_named_parts_with_their_faces_and_texture() {
        let model = decode_model(&body_and_head());
        assert!(model.is_ok(), "{model:?}");
        let Ok(model) = model else { return };
        let parts: Vec<_> = model
            .parts
            .iter()
            .map(|part| (part.name.as_deref(), part.parent, part.place.translation))
            .collect();
        assert_eq!(
            parts,
            [
                (Some("body"), None, Vec3::ZERO),
                (Some("head"), Some(0), Vec3::new(0.0, 1.0, -0.5)),
            ]
        );
        for part in &model.parts {
            assert_eq!(part.faces.len(), 1);
            let (mesh, look) = &part.faces[0];
            assert_eq!(mesh.count_vertices(), 3);
            assert!(model.looks[*look].texture.is_some(), "it has its texture");
        }
    }

    #[test]
    fn a_face_with_a_corner_that_is_not_there_is_an_error() {
        assert!(decode_model(&small_model(BODY_AND_HEAD, 3)).is_err());
    }

    #[test]
    fn a_part_that_hangs_on_itself_is_an_error() {
        let ring = r#"[{ "children": [1], "mesh": 0 }, { "children": [0] }]"#;
        assert!(decode_model(&small_model(ring, 1)).is_err());
    }

    #[test]
    fn a_cut_off_model_is_an_error_and_a_damaged_one_never_crashes() {
        let whole = body_and_head();
        for end in (0..whole.len()).step_by(7) {
            assert!(decode_model(&whole[..end]).is_err(), "cut off at {end}");
        }
        // Damage may leave a model that still reads, such as one with another
        // colour; it only must not crash.
        for at in 0..whole.len() {
            for byte in [0, b'9', b'x', 0xff] {
                let mut damaged = whole.clone();
                damaged[at] = byte;
                let _ = decode_model(&damaged);
            }
        }
    }
}
