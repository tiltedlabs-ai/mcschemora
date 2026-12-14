//! Native scene preparation and PNG, GLB, and wiki sprite rendering.

mod attachments;
mod cells;
mod entities;
mod fluids;
mod geometry;
pub mod glb;
mod models;
mod occlusion;
pub mod parts;
pub mod png;
mod special;
pub mod sprites;
mod view;

pub use view::View;

use models::Builder;
use occlusion::Occlusion;

use crate::{
    Result,
    model::{Position, Schematic},
};
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

/// Texture transparency handling shared by native renderers.
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub enum AlphaMode {
    /// Fully opaque pixels.
    Opaque,
    /// Cutout transparency with an alpha threshold.
    Mask,
    /// Partial transparency blended with the background.
    Blend,
}

/// An atlas-backed texture used by scene faces.
#[derive(Clone, Debug, Serialize)]
pub struct Texture {
    /// Namespaced texture identifier.
    pub name: String,
    /// Index of the containing atlas in PreparedScene.
    pub atlas: usize,
    /// Normalized atlas rectangle [u0, v0, u1, v1].
    pub uv: [f32; 4],
    /// Texture width and height in pixels.
    pub size: [u32; 2],
    /// Default alpha handling for faces using this texture.
    pub alpha: AlphaMode,
}

/// A face vertex with mesh-local position and texture-local UV coordinates.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Vertex {
    /// Position in mesh-local block units.
    pub position: [f32; 3],
    /// Normalized coordinates within the face texture.
    pub uv: [f32; 2],
}

/// A textured face with culling, tint, and shading metadata.
#[derive(Clone, Debug, Serialize)]
pub struct Quad {
    /// Four vertices in face winding order.
    pub vertices: [Vertex; 4],
    /// Mesh-local face normal.
    pub normal: [f32; 3],
    /// Index into the scene texture array.
    pub texture: usize,
    /// Optional Minecraft tint slot.
    pub tint_index: Option<i32>,
    /// Whether to apply directional lighting.
    pub shade: bool,
    /// RGBA tint channels, from 0 through 255.
    pub color: [u8; 4],
    /// Texture overrides, including cutout or translucent handling.
    pub texture_flags: Value,
    /// Optional cardinal neighbor direction used for face culling.
    pub cull_face: Option<Position>,
}

impl Quad {
    fn alpha(&self, texture: &Texture) -> AlphaMode {
        if self.texture_flags["force_translucent"].as_bool() == Some(true) {
            AlphaMode::Blend
        } else if self.texture_flags["force_cutout"].as_bool() == Some(true) {
            AlphaMode::Mask
        } else {
            texture.alpha
        }
    }
}

/// Reusable textured faces for a block or entity model.
#[derive(Clone, Debug, Serialize)]
pub struct Mesh {
    /// Faces in model-local coordinates.
    pub quads: Vec<Quad>,
    /// Whether the model can fully occlude neighboring block faces.
    pub occludes: bool,
}

/// A subset of one reusable mesh drawn by a scene instance.
#[derive(Clone, Debug, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct Draw {
    /// Index into the scene mesh array.
    pub mesh: usize,
    /// Indices of visible faces within the selected mesh.
    pub quads: Vec<usize>,
}

/// A block or entity placement referencing shared mesh geometry.
#[derive(Clone, Debug, Serialize)]
pub struct Instance {
    /// Whether this placement represents an entity.
    pub is_entity: bool,
    /// Schematic-global position in block units.
    pub position: [f64; 3],
    /// Unit quaternion [x, y, z, w] applied to mesh-local positions.
    pub rotation: [f32; 4],
    /// Minecraft identifier or block-state description.
    pub name: String,
    /// Mesh subsets visible at this placement.
    pub draws: Vec<Draw>,
}

impl Instance {
    fn validate_transform(&self) -> Result<()> {
        if !self.position.iter().all(|v| v.is_finite())
            || !self.rotation.iter().all(|v| v.is_finite())
            || (self.rotation.iter().map(|v| v * v).sum::<f32>() - 1.).abs() > 1e-4
        {
            return Err("Invalid scene instance transform".into());
        }
        Ok(())
    }
}

/// A located message describing a visual approximation or omitted detail.
#[derive(Clone, Debug, Serialize)]
pub struct Diagnostic {
    /// Region containing the affected content.
    pub region: String,
    /// Schematic-global cell position of the affected content.
    pub position: Position,
    /// Block or entity description associated with the message.
    pub block: String,
    /// Human-readable limitation or approximation.
    pub message: String,
}

/// Shared geometry and decoded atlases consumed by PNG and GLB exporters.
#[derive(Clone, Debug, Serialize)]
pub struct PreparedScene {
    /// Paths to source atlas images.
    pub atlases: Vec<PathBuf>,
    /// Shared decoded RGBA atlas images.
    #[serde(skip)]
    pub atlas_images: std::sync::Arc<Vec<image::RgbaImage>>,
    /// Atlas texture descriptors.
    pub textures: Vec<Texture>,
    /// Reusable block and entity meshes.
    pub meshes: Vec<Mesh>,
    /// Schematic-global placements and visible mesh faces.
    pub instances: Vec<Instance>,
    /// Visual limitations detected while preparing the scene.
    pub diagnostics: Vec<Diagnostic>,
}

/// Region selection and inclusive schematic-global coordinate filters for visual exports.
#[derive(Clone, Debug, Default)]
pub struct SceneOptions {
    /// Named region to include; None includes all regions.
    pub region: Option<String>,
    /// Inclusive global X range; None keeps all X coordinates.
    pub x: Option<[i32; 2]>,
    /// Inclusive global Y range; None keeps all Y coordinates.
    pub y: Option<[i32; 2]>,
    /// Inclusive global Z range; None keeps all Z coordinates.
    pub z: Option<[i32; 2]>,
}

impl SceneOptions {
    pub(crate) fn validate(&self, schematic: &Schematic) -> Result<()> {
        for (axis, range) in ["X", "Y", "Z"].into_iter().zip([self.x, self.y, self.z]) {
            if range.is_some_and(|range| range[0] > range[1]) {
                return Err(format!("{axis} range start exceeds end"));
            }
        }
        if let Some(name) = &self.region {
            schematic.region(name)?;
        }
        Ok(())
    }

    pub(crate) fn contains(&self, position: [f64; 3]) -> bool {
        [self.x, self.y, self.z]
            .into_iter()
            .zip(position)
            .all(|(range, value)| {
                range.is_none_or(|range| {
                    value >= f64::from(range[0]) && value < f64::from(range[1]) + 1.
                })
            })
    }
}

/// Loaded texture atlases and models shared across native scene preparation.
#[derive(Debug)]
pub struct GeometryAssets {
    atlases: Vec<PathBuf>,
    atlas_images: std::sync::Arc<Vec<image::RgbaImage>>,
    textures: Vec<Texture>,
    texture_ids: BTreeMap<String, usize>,
    models: BTreeMap<String, Value>,
    states: BTreeMap<String, Value>,
}

fn read(path: &Path) -> Result<Value> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

impl GeometryAssets {
    fn vegetation_color(&self, texture: &str) -> Option<[u8; 4]> {
        let colormap = match texture {
            "minecraft:block/grass_block_top" | "minecraft:block/grass_block_side_overlay" => {
                "minecraft:colormap/grass"
            }
            "minecraft:block/oak_leaves"
            | "minecraft:block/jungle_leaves"
            | "minecraft:block/acacia_leaves"
            | "minecraft:block/dark_oak_leaves"
            | "minecraft:block/mangrove_leaves"
            | "minecraft:block/vine" => "minecraft:colormap/foliage",
            _ => return None,
        };
        let texture = &self.textures[*self.texture_ids.get(colormap)?];
        let atlas = &self.atlas_images[texture.atlas];
        let x = (texture.uv[0] * atlas.width() as f32).round() as u32
            + ((texture.size[0] - 1) as f32 * 0.2).round() as u32;
        let y = (texture.uv[1] * atlas.height() as f32).round() as u32
            + ((texture.size[1] - 1) as f32 * 0.68).round() as u32;
        Some(atlas.get_pixel(x, y).0)
    }

    /// Loads a prepared visual bundle directory and validates its atlases and textures.
    pub fn load(path: &Path) -> Result<Self> {
        let manifest = read(&path.join("manifest.json"))?;
        let mut atlases = Vec::new();
        let mut images = Vec::new();
        for atlas in manifest["atlases"]
            .as_array()
            .ok_or("Missing visual atlases")?
        {
            let file = atlas["file"].as_str().ok_or("Missing atlas filename")?;
            crate::catalog::source::safe_path(file)?;
            let file = path.join(file);
            images.push(
                image::open(&file)
                    .map_err(|e| format!("{}: {e}", file.display()))?
                    .into_rgba8(),
            );
            atlases.push(file);
        }
        let sprites = read(&path.join("textures.json"))?;
        let mut textures = Vec::new();
        let mut texture_ids = BTreeMap::new();
        for (name, sprite) in sprites.as_object().ok_or("Invalid prepared textures")? {
            let atlas = sprite["atlas"].as_u64().ok_or("Invalid texture atlas")? as usize;
            let rect: [u32; 4] =
                serde_json::from_value(sprite["rect"].clone()).map_err(|e| e.to_string())?;
            let uv = serde_json::from_value(sprite["uv"].clone()).map_err(|e| e.to_string())?;
            let image = images.get(atlas).ok_or("Texture atlas outside bundle")?;
            if rect[2] == 0
                || rect[3] == 0
                || rect[0]
                    .checked_add(rect[2])
                    .is_none_or(|n| n > image.width())
                || rect[1]
                    .checked_add(rect[3])
                    .is_none_or(|n| n > image.height())
            {
                return Err("Texture rectangle outside atlas".into());
            }
            let mut alpha = AlphaMode::Opaque;
            for y in rect[1]..rect[1] + rect[3] {
                for x in rect[0]..rect[0] + rect[2] {
                    match image.get_pixel(x, y)[3] {
                        0 if alpha != AlphaMode::Blend => alpha = AlphaMode::Mask,
                        1..=254 => alpha = AlphaMode::Blend,
                        _ => (),
                    }
                }
            }
            texture_ids.insert(name.clone(), textures.len());
            textures.push(Texture {
                name: name.clone(),
                atlas,
                uv,
                size: [rect[2], rect[3]],
                alpha,
            });
        }
        if !texture_ids.contains_key("minecraft:missingno") {
            return Err("Visual bundle has no missing texture".into());
        }
        Ok(Self {
            atlases,
            atlas_images: std::sync::Arc::new(images),
            textures,
            texture_ids,
            models: serde_json::from_value(read(&path.join("models.json"))?)
                .map_err(|e| e.to_string())?,
            states: serde_json::from_value(read(&path.join("blockstates.json"))?)
                .map_err(|e| e.to_string())?,
        })
    }

    /// Prepares selected schematic-global geometry without changing the schematic.
    ///
    /// Collects diagnostics for unavailable models and visual approximations.
    pub fn prepare(&self, schematic: &Schematic, options: &SceneOptions) -> Result<PreparedScene> {
        if schematic.edition != "java" {
            return Err("Geometry preparation requires Java Edition visuals".into());
        }
        options.validate(schematic)?;
        let cells = cells::Cells::new(schematic, options)?;
        let visual_registry = schematic.data.registry(crate::catalog::VISUAL_VERSION)?;
        let palettes: Vec<_> = cells
            .regions
            .iter()
            .map(|(_, region)| {
                crate::convert::palette(
                    schematic.catalog.clone(),
                    visual_registry.clone(),
                    (0..region.blocks.palette_len())
                        .map(|index| region.blocks.palette_entry(index as u32)),
                )
            })
            .collect();
        let mut selected_entities = Vec::new();
        let mut diagnostics = Vec::new();
        for &(name, region) in &cells.regions {
            for entity in &region.entities {
                let position: [f64; 3] =
                    std::array::from_fn(|i| entity.position[i] + f64::from(region.origin[i]));
                if !position.iter().all(|v| v.is_finite()) {
                    return Err("Non-finite entity position".into());
                }
                if options.contains(position) {
                    selected_entities.push((name, entity, position));
                }
            }
        }
        let mut builder = Builder {
            assets: self,
            meshes: Vec::new(),
            applications: BTreeMap::new(),
            states: BTreeMap::new(),
        };
        let mut instances = Vec::new();
        let mut states: Vec<Vec<Option<std::sync::Arc<models::StateGeometry>>>> = cells
            .regions
            .iter()
            .map(|(_, region)| vec![None; region.blocks.palette_len()])
            .collect();
        let mut decorated = BTreeMap::new();
        let mut occlusion = Occlusion::new(cells.entries.iter().map(|cell| cell.position));
        let mut tinted = BTreeSet::new();
        let mut attached: BTreeMap<
            (crate::model::Block, String),
            std::sync::Arc<models::StateGeometry>,
        > = BTreeMap::new();
        for cell in &cells.entries {
            let position = &cell.position;
            let source_block = cells.block(cell);
            let rendering = &palettes[cell.region][cell.palette as usize];
            let block = rendering.as_ref().unwrap_or(source_block);
            let (region, _) = cells.regions[cell.region];
            if matches!(
                block.id.as_str(),
                "minecraft:barrier" | "minecraft:light" | "minecraft:structure_void"
            ) {
                continue;
            }
            if fluids::is_fluid(block) {
                continue;
            }
            let mut state = states[cell.region][cell.palette as usize]
                .get_or_insert_with(|| match rendering {
                    Ok(block) => builder.state(block),
                    Err(message) => builder.missing_state(source_block, message.clone()),
                })
                .clone();
            let data = cells.block_entity(cell);
            if rendering.is_ok()
                && ((data.is_some() && attachments::supported(block))
                    || block.id == "minecraft:spawner")
            {
                let key = (
                    block.clone(),
                    data.map(fastsnbt::to_string)
                        .transpose()
                        .map_err(|e| e.to_string())?
                        .unwrap_or_default(),
                );
                if let Some(cached) = attached.get(&key) {
                    state = cached.clone();
                } else {
                    let modified = std::sync::Arc::make_mut(&mut state);
                    if let Some(data) = data {
                        for choices in &mut modified.parts {
                            for (mesh, _) in choices {
                                let mut geometry = builder.meshes[*mesh].clone();
                                if let Err(message) =
                                    attachments::decorate(self, block, data, &mut geometry)
                                {
                                    modified.messages.push(message);
                                }
                                *mesh = builder.meshes.len();
                                builder.meshes.push(geometry);
                            }
                        }
                    }
                    match attachments::contents(&mut builder, block, data, &visual_registry) {
                        Ok(mesh) if !mesh.quads.is_empty() => {
                            if block.id == "minecraft:moving_piston" {
                                modified.parts.clear();
                            }
                            let index = builder.meshes.len();
                            builder.meshes.push(mesh);
                            modified.parts.push(vec![(index, 1)]);
                        }
                        Err(message) => modified.messages.push(message),
                        _ => (),
                    }
                    modified.refresh_metadata(&builder.meshes);
                    attached.insert(key, state.clone());
                }
                decorated.insert(*position, state.clone());
            }
            let text = &state.name;
            if state.tinted && tinted.insert(block) {
                diagnostics.push(Diagnostic {
                    region: region.clone(),
                    position: *position,
                    block: text.clone(),
                    message: "Tint indices are preserved; tint colors are not evaluated".into(),
                });
            }
            for message in &state.messages {
                diagnostics.push(Diagnostic {
                    region: region.clone(),
                    position: *position,
                    block: text.clone(),
                    message: message.clone(),
                });
            }
            if state
                .selected_meshes(*position)
                .any(|mesh| builder.meshes[mesh].occludes)
            {
                occlusion.insert(*position);
            }
        }
        for cell in &cells.entries {
            let position = cell.position;
            let Some(state) = decorated
                .get(&position)
                .or(states[cell.region][cell.palette as usize].as_ref())
            else {
                continue;
            };
            if state.fully_cullable && occlusion.encloses(position) {
                continue;
            }
            let block = cells.block(cell);
            let display = matches!(
                block.id.as_str(),
                "minecraft:spawner" | "minecraft:trial_spawner"
            ) && state.parts.len() > 1;
            let mut draws = Vec::new();
            for (part, draw) in state
                .draws(position, &builder.meshes, &occlusion)
                .enumerate()
            {
                if draw.quads.is_empty() {
                    continue;
                }
                if display && part == state.parts.len() - 1 {
                    instances.push(Instance {
                        is_entity: true,
                        position: position.map(f64::from),
                        rotation: [0., 0., 0., 1.],
                        name: format!("{} display", state.name),
                        draws: vec![draw],
                    });
                } else {
                    draws.push(draw);
                }
            }
            if !draws.is_empty() {
                instances.push(Instance {
                    is_entity: false,
                    position: position.map(f64::from),
                    rotation: [0., 0., 0., 1.],
                    name: state.name.clone(),
                    draws,
                });
            }
        }
        fluids::append(
            self,
            &cells,
            &occlusion,
            &mut builder.meshes,
            &mut instances,
        )?;
        let mut entity_meshes: BTreeMap<String, Result<usize>> = BTreeMap::new();
        for (region, entity, position) in selected_entities {
            let result = entities::facing(entity).and_then(|rotation| {
                let mesh = entity_meshes
                    .entry(entities::id(entity).into())
                    .or_insert_with(|| {
                        let mesh = entities::bake(self, entities::id(entity))?;
                        let id = builder.meshes.len();
                        builder.meshes.push(mesh);
                        Ok(id)
                    })
                    .clone()?;
                Ok(entities::instance(
                    entities::id(entity),
                    position,
                    rotation,
                    mesh,
                    builder.meshes[mesh].quads.len(),
                ))
            });
            match result {
                Ok(instance) => instances.push(instance),
                Err(message) => diagnostics.push(Diagnostic {
                    region: region.clone(),
                    position: position.map(|v| v.floor() as i32),
                    block: entities::id(entity).into(),
                    message,
                }),
            }
        }
        Ok(PreparedScene {
            atlases: self.atlases.clone(),
            atlas_images: self.atlas_images.clone(),
            textures: self.textures.clone(),
            meshes: builder.meshes,
            instances,
            diagnostics,
        })
    }
}

pub fn encode(
    schematic: &Schematic,
    options: SceneOptions,
    encode: impl FnOnce(&PreparedScene) -> Result<Vec<u8>>,
) -> Result<(Vec<u8>, Vec<String>)> {
    let assets = schematic.data.geometry_assets(&schematic.version)?;
    let scene = assets.prepare(schematic, &options)?;
    let bytes = encode(&scene)?;
    let diagnostics = scene
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{} at {:?} in region {:?}: {}",
                d.block, d.position, d.region, d.message
            )
        })
        .collect();
    Ok((bytes, diagnostics))
}
