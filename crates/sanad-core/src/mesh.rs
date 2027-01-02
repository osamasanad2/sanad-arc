//! SA-033 mesh editing (3ds Max / Rhino style, clean-room): a stored
//! vertex/face mesh element, core-built primitives (box / plane /
//! cylinder), sub-object (vertex / edge / face) transforms, face
//! extrude / inset / bevel, and midpoint subdivision.
//!
//! Vertices are world coordinates in metres (x, y plan, z elevation).
//! Faces are index loops with outward winding for solids. Validation
//! rejects structurally broken meshes (bad indices, degenerate faces,
//! non-finite coordinates); manifold quality (boundary edges,
//! non-manifold edges, inconsistent winding, unused vertices) is
//! reported as computed *warnings*, never silently "fixed" — an open
//! plane is a legitimate mesh. Self-intersection is not checked in v1.
//! All geometry math is deterministic core code; the UI only picks
//! sub-objects and dispatches typed commands.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::bim::ElementKind;
use crate::model::{ElementId, Project};
use crate::units::{Length, Quantity};

/// One stored mesh vertex, world metres.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MeshVertex {
    pub x: Quantity<Length>,
    pub y: Quantity<Length>,
    pub z: Quantity<Length>,
}

impl MeshVertex {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, String> {
        Ok(Self {
            x: Quantity::try_new(x)?,
            y: Quantity::try_new(y)?,
            z: Quantity::try_new(z)?,
        })
    }
    pub fn to_array(&self) -> [f64; 3] {
        [self.x.value(), self.y.value(), self.z.value()]
    }
    pub fn from_array(a: [f64; 3]) -> Result<Self, String> {
        Self::new(a[0], a[1], a[2])
    }
}

/// Core-built primitive payloads for `CreateMeshPrimitive`. `origin`
/// is the minimum corner for box/plane and the base centre for
/// cylinder; all dimensions in metres.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "primitive", rename_all = "snake_case")]
pub enum MeshPrimitive {
    Box {
        origin: MeshVertex,
        size: [f64; 3],
    },
    Plane {
        origin: MeshVertex,
        width: f64,
        depth: f64,
    },
    Cylinder {
        origin: MeshVertex,
        radius: f64,
        height: f64,
        segments: u32,
    },
    /// SA-036 toposurface: deterministic height field over a grid.
    Terrain {
        origin: MeshVertex,
        width: f64,
        depth: f64,
        segments: u32,
        amplitude: f64,
        seed: u32,
    },
    /// SA-072 freeform mass: box cage subdivided into control points
    /// (segments per axis) so vertex/edge/face drag sculpts a
    /// Zaha-style mass; smooth subdivision rounds it.
    MassBox {
        origin: MeshVertex,
        size: [f64; 3],
        segments: u32,
    },
    /// SA-072 freeform mass: UV sphere (origin = centre).
    Sphere {
        origin: MeshVertex,
        radius: f64,
        segments: u32,
        rings: u32,
    },
    /// SA-072 loft: superellipse profiles stacked with twist and
    /// top scaling (origin = base centre).
    Loft {
        origin: MeshVertex,
        width: f64,
        depth: f64,
        height: f64,
        twist_rad: f64,
        top_scale: f64,
        segments: u32,
        rings: u32,
    },
    /// SA-072 sweep: circular profile swept along an S-curve path
    /// rising by `rise` (origin = path start centre).
    Sweep {
        origin: MeshVertex,
        length: f64,
        radius: f64,
        rise: f64,
        segments: u32,
        rings: u32,
    },
    /// SA-080 sketched profile extruded vertically (mass / mesh
    /// sketch finish). Profile is a closed plan ring in metres,
    /// validated by `crate::sketch::validate_closed_loop`.
    ExtrudedProfile {
        profile: Vec<[f64; 2]>,
        base_z: f64,
        height: f64,
    },
}

/// Sub-object selection mode (3ds Max / Rhino selection levels).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubObjectMode {
    Vertex,
    Edge,
    Face,
}

/// A sub-object selection. Edge indices refer to the derived edge
/// list in [`MeshComputed::edges`] (unique undirected edges sorted
/// lexicographically), so UI and core agree without storing edges.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubSelection {
    pub mode: SubObjectMode,
    pub indices: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeshAxis {
    X,
    Y,
    Z,
}

/// Transform applied to the vertices of a sub-object selection.
/// `pivot: None` uses the selection centroid (core-computed).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "transform", rename_all = "snake_case")]
pub enum MeshTransform {
    Translate {
        delta: MeshVertex,
    },
    Rotate {
        axis: MeshAxis,
        angle_rad: f64,
        pivot: Option<MeshVertex>,
    },
    Scale {
        factors: [f64; 3],
        pivot: Option<MeshVertex>,
    },
}

/// One mesh edit operation (`EditMesh` command payload).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case")]
pub enum MeshOperation {
    TransformSubObject {
        selection: SubSelection,
        transform: MeshTransform,
    },
    /// Move a face along its normal, adding side walls. A boundary
    /// face (open shell) keeps a reversed cap, so extruding a plane
    /// yields a closed box.
    ExtrudeFace { face: u32, distance: f64 },
    /// Shrink a face toward its centroid by `amount` metres, adding
    /// a ring of quads (3ds Max Inset).
    InsetFace { face: u32, amount: f64 },
    /// Basic bevel: inset ring plus the inner face raised along the
    /// normal by `amount`, producing a chamfer band.
    BevelFace { face: u32, amount: f64 },
    /// Midpoint subdivision: every face becomes quads through edge
    /// midpoints and the face centroid (no smoothing in v1).
    Subdivide,
    // SA-039 modifiers (Blender/3ds Max style, applied via stack UI).
    /// Duplicate mirrored across a centroid plane (axis), reversed winding.
    Mirror { axis: MeshAxis },
    /// Linear array: `count` total copies stepped by delta.
    Array { count: u32, delta: MeshVertex },
    /// Twist around Z through centroid, angle proportional to height.
    Twist { angle_rad: f64 },
    /// Bend around X axis: z curvature by `angle_rad` over height.
    Bend { angle_rad: f64 },
    /// Taper: XY scale from 1 at base to `factor` at top.
    Taper { factor: f64 },
    /// Lattice-ish free-form scale about centroid.
    Lattice { factors: [f64; 3] },
    /// Laplacian smoothing iterations.
    Smooth { iterations: u32, lambda: f64 },
    /// Solidify an open shell: offset copy + rim walls (closed result).
    Solidify { thickness: f64 },
    /// Decimate approximation: weld vertices closer than `tolerance`.
    Decimate { tolerance: f64 },
    /// Wireframe: each edge becomes a square-section beam.
    Wireframe { thickness: f64 },
    /// SA-072 smooth subdivision: midpoint subdivision then
    /// Laplacian smoothing, `iterations` times (Catmull-Clark-like
    /// rounding, not exact CC limit surface).
    SubdivideSmooth { iterations: u32 },
    /// SA-072 facade panelization: split every quad face into a
    /// u x v grid of panels (non-quad faces subdivided once).
    Panelize { u: u32, v: u32 },
    /// SA-108 mesh refinement: midpoint subdivision `iterations`
    /// (1..=2) preserving shape exactly (new vertices lie on edges /
    /// face centroids, so planar faces keep their area and closed
    /// solids keep their volume), optionally followed each iteration
    /// by Laplacian smoothing with factor `smooth_lambda` (0 = off,
    /// shape-preserving). Refused with `mesh.refine_too_large` when
    /// the result would exceed the mesh vertex/face caps.
    Refine { iterations: u32, smooth_lambda: f64 },
}

const EPS: f64 = 1e-9;
pub const MAX_MESH_VERTICES: usize = 20_000;
pub const MAX_MESH_FACES: usize = 20_000;

fn err(prefix: &str, detail: impl std::fmt::Display) -> String {
    format!("{prefix}: {detail}")
}

type V3 = [f64; 3];
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn scale(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}

/// Newell normal (magnitude = 2 × face area) for a face loop.
fn face_newell(vertices: &[MeshVertex], face: &[u32]) -> V3 {
    let mut n = [0.0; 3];
    for i in 0..face.len() {
        let a = vertices[face[i] as usize].to_array();
        let b = vertices[face[(i + 1) % face.len()] as usize].to_array();
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    n
}

pub fn face_area(vertices: &[MeshVertex], face: &[u32]) -> f64 {
    norm(face_newell(vertices, face)) / 2.0
}

pub fn face_centroid(vertices: &[MeshVertex], face: &[u32]) -> V3 {
    let mut c = [0.0; 3];
    for &i in face {
        c = add(c, vertices[i as usize].to_array());
    }
    scale(c, 1.0 / face.len().max(1) as f64)
}

/// Unique undirected edges, sorted — the canonical edge indexing.
pub fn mesh_edges(faces: &[Vec<u32>]) -> Vec<[u32; 2]> {
    let mut set = std::collections::BTreeSet::new();
    for face in faces {
        for i in 0..face.len() {
            let a = face[i];
            let b = face[(i + 1) % face.len()];
            set.insert([a.min(b), a.max(b)]);
        }
    }
    set.into_iter().collect()
}

/// Structural validation shared by `Project::validate`. Manifold
/// quality is *not* enforced here (see [`MeshComputed::warnings`]).
pub fn validate_mesh(vertices: &[MeshVertex], faces: &[Vec<u32>]) -> Result<(), String> {
    if vertices.len() < 3 {
        return Err(err(
            "mesh.too_few_vertices",
            format!("mesh needs >= 3 vertices, got {}", vertices.len()),
        ));
    }
    if vertices.len() > MAX_MESH_VERTICES || faces.len() > MAX_MESH_FACES {
        return Err(err(
            "mesh.too_large",
            format!("mesh exceeds {MAX_MESH_VERTICES} vertices / {MAX_MESH_FACES} faces"),
        ));
    }
    if faces.is_empty() {
        return Err(err("mesh.no_faces", "mesh needs >= 1 face"));
    }
    for (i, v) in vertices.iter().enumerate() {
        if !v.x.is_finite() || !v.y.is_finite() || !v.z.is_finite() {
            return Err(err(
                "mesh.vertex_not_finite",
                format!("vertex {i} must be finite"),
            ));
        }
    }
    for (fi, face) in faces.iter().enumerate() {
        if face.len() < 3 {
            return Err(err(
                "mesh.face_too_few_vertices",
                format!("face {fi} needs >= 3 vertices, got {}", face.len()),
            ));
        }
        let mut seen = HashSet::new();
        for &index in face {
            if index as usize >= vertices.len() {
                return Err(err(
                    "mesh.face_index_out_of_range",
                    format!("face {fi} references vertex {index} of {}", vertices.len()),
                ));
            }
            if !seen.insert(index) {
                return Err(err(
                    "mesh.face_repeated_vertex",
                    format!("face {fi} repeats vertex {index}"),
                ));
            }
        }
        if face_area(vertices, face) <= 1e-9 {
            return Err(err(
                "mesh.face_degenerate",
                format!("face {fi} area must be > 1e-9 m2"),
            ));
        }
    }
    Ok(())
}

/// Derived mesh values + manifold warnings, computed on read.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MeshComputed {
    pub element_id: ElementId,
    pub vertex_count: usize,
    pub face_count: usize,
    pub edge_count: usize,
    /// Canonical edge list (sub-object edge selection indices).
    pub edges: Vec<[u32; 2]>,
    pub surface_area_m2: f64,
    /// Enclosed volume; 0 for open shells (see `is_closed`).
    pub volume_m3: f64,
    /// Signed volume from the divergence theorem (sign = winding).
    pub signed_volume_m3: f64,
    pub is_closed: bool,
    /// Vertex-average centroid, world metres.
    pub centroid: MeshVertex,
    pub bounds_min: MeshVertex,
    pub bounds_max: MeshVertex,
    /// Stable-coded manifold-quality warnings, e.g.
    /// `"mesh.boundary_edges: 4"`. Empty for a clean closed solid.
    pub warnings: Vec<String>,
    /// SA-072 per-face curvature proxy: mean angle (rad) between
    /// this face normal and neighbouring face normals; 0 = flat.
    pub face_curvature: Vec<f64>,
}

/// SA-072 mean dihedral deviation per face (rad).
fn face_curvatures(vertices: &[MeshVertex], faces: &[Vec<u32>]) -> Vec<f64> {
    let normals: Vec<V3> = faces.iter().map(|f| {
        let n = face_newell(vertices, f);
        let l = norm(n);
        if l < EPS { [0.0, 0.0, 1.0] } else { scale(n, 1.0 / l) }
    }).collect();
    let mut edge_faces: BTreeMap<[u32; 2], Vec<usize>> = BTreeMap::new();
    for (fi, f) in faces.iter().enumerate() {
        for i in 0..f.len() {
            let (a, b) = (f[i], f[(i + 1) % f.len()]);
            edge_faces.entry([a.min(b), a.max(b)]).or_default().push(fi);
        }
    }
    let mut sums = vec![0.0f64; faces.len()];
    let mut counts = vec![0usize; faces.len()];
    for fis in edge_faces.values() {
        if fis.len() == 2 {
            let d = dot(normals[fis[0]], normals[fis[1]]).clamp(-1.0, 1.0);
            let ang = d.acos();
            for &fi in fis { sums[fi] += ang; counts[fi] += 1; }
        }
    }
    (0..faces.len()).map(|i| if counts[i] > 0 { sums[i] / counts[i] as f64 } else { 0.0 }).collect()
}

pub fn mesh_computed(
    element_id: ElementId,
    vertices: &[MeshVertex],
    faces: &[Vec<u32>],
) -> MeshComputed {
    let edges = mesh_edges(faces);
    // Directed edge use counts: boundary (1), manifold (2 opposite),
    // non-manifold (>2), inconsistent winding (2 same direction).
    let mut directed: BTreeMap<[u32; 2], usize> = BTreeMap::new();
    for face in faces {
        for i in 0..face.len() {
            *directed
                .entry([face[i], face[(i + 1) % face.len()]])
                .or_default() += 1;
        }
    }
    let mut boundary = 0usize;
    let mut non_manifold = 0usize;
    let mut inconsistent = 0usize;
    for edge in &edges {
        let fwd = directed.get(edge).copied().unwrap_or(0);
        let rev = directed.get(&[edge[1], edge[0]]).copied().unwrap_or(0);
        match fwd + rev {
            1 => boundary += 1,
            2 if fwd == 2 || rev == 2 => inconsistent += 1,
            2 => {}
            _ => non_manifold += 1,
        }
    }
    let used: HashSet<u32> = faces.iter().flatten().copied().collect();
    let unused = vertices.len() - used.len();
    let mut warnings = Vec::new();
    if boundary > 0 {
        warnings.push(format!("mesh.boundary_edges: {boundary}"));
    }
    if non_manifold > 0 {
        warnings.push(format!("mesh.non_manifold_edges: {non_manifold}"));
    }
    if inconsistent > 0 {
        warnings.push(format!("mesh.inconsistent_winding: {inconsistent}"));
    }
    if unused > 0 {
        warnings.push(format!("mesh.unused_vertices: {unused}"));
    }
    let is_closed = boundary == 0 && non_manifold == 0 && !faces.is_empty();

    let surface_area_m2: f64 = faces.iter().map(|f| face_area(vertices, f)).sum();
    // Signed volume via fan triangulation + divergence theorem.
    let mut signed_volume_m3 = 0.0;
    for face in faces {
        let a = vertices[face[0] as usize].to_array();
        for i in 1..face.len() - 1 {
            let b = vertices[face[i] as usize].to_array();
            let c = vertices[face[i + 1] as usize].to_array();
            signed_volume_m3 += dot(a, cross(b, c)) / 6.0;
        }
    }
    let mut centroid = [0.0; 3];
    let mut bounds_min = [f64::INFINITY; 3];
    let mut bounds_max = [f64::NEG_INFINITY; 3];
    for v in vertices {
        let a = v.to_array();
        centroid = add(centroid, a);
        for k in 0..3 {
            bounds_min[k] = bounds_min[k].min(a[k]);
            bounds_max[k] = bounds_max[k].max(a[k]);
        }
    }
    if !vertices.is_empty() {
        centroid = scale(centroid, 1.0 / vertices.len() as f64);
    }
    let vertex = |a: V3| {
        MeshVertex::from_array(a).unwrap_or(MeshVertex {
            x: Quantity::default(),
            y: Quantity::default(),
            z: Quantity::default(),
        })
    };
    MeshComputed {
        element_id,
        vertex_count: vertices.len(),
        face_count: faces.len(),
        edge_count: edges.len(),
        edges,
        surface_area_m2,
        volume_m3: if is_closed {
            signed_volume_m3.abs()
        } else {
            0.0
        },
        signed_volume_m3,
        is_closed,
        centroid: vertex(centroid),
        bounds_min: vertex(bounds_min),
        bounds_max: vertex(bounds_max),
        warnings,
        face_curvature: face_curvatures(vertices, faces),
    }
}

impl Project {
    pub fn meshes_computed(&self) -> Vec<MeshComputed> {
        self.elements()
            .iter()
            .filter_map(|e| match e.kind() {
                ElementKind::Mesh {
                    vertices, faces, ..
                } => Some(mesh_computed(e.id(), vertices, faces)),
                _ => None,
            })
            .collect()
    }
}

/// Build primitive geometry in the core (UI never fabricates vertices).
pub fn build_primitive(
    primitive: &MeshPrimitive,
) -> Result<(Vec<MeshVertex>, Vec<Vec<u32>>), String> {
    let positive = |what: &str, v: f64| -> Result<f64, String> {
        if !v.is_finite() || v <= 0.0 {
            return Err(err(
                "mesh.primitive_invalid",
                format!("{what} must be finite and > 0 m, got {v}"),
            ));
        }
        Ok(v)
    };
    let v = |x: f64, y: f64, z: f64| {
        MeshVertex::new(x, y, z).map_err(|e| err("mesh.primitive_invalid", e))
    };
    match primitive.clone() {
        MeshPrimitive::Box { origin, size } => {
            let [sx, sy, sz] = [
                positive("size x", size[0])?,
                positive("size y", size[1])?,
                positive("size z", size[2])?,
            ];
            let o = origin.to_array();
            let mut vertices = Vec::new();
            for dz in [0.0, sz] {
                for dy in [0.0, sy] {
                    for dx in [0.0, sx] {
                        vertices.push(v(o[0] + dx, o[1] + dy, o[2] + dz)?);
                    }
                }
            }
            // Index: x fastest, then y, then z. Outward winding.
            let faces = vec![
                vec![0, 2, 3, 1], // bottom (-z)
                vec![4, 5, 7, 6], // top (+z)
                vec![0, 1, 5, 4], // front (-y)
                vec![2, 6, 7, 3], // back (+y)
                vec![0, 4, 6, 2], // left (-x)
                vec![1, 3, 7, 5], // right (+x)
            ];
            Ok((vertices, faces))
        }
        MeshPrimitive::Plane {
            origin,
            width,
            depth,
        } => {
            let (w, d) = (positive("width", width)?, positive("depth", depth)?);
            let o = origin.to_array();
            let vertices = vec![
                v(o[0], o[1], o[2])?,
                v(o[0] + w, o[1], o[2])?,
                v(o[0] + w, o[1] + d, o[2])?,
                v(o[0], o[1] + d, o[2])?,
            ];
            Ok((vertices, vec![vec![0, 1, 2, 3]]))
        }
        MeshPrimitive::Cylinder {
            origin,
            radius,
            height,
            segments,
        } => {
            let (r, h) = (positive("radius", radius)?, positive("height", height)?);
            if !(3..=128).contains(&segments) {
                return Err(err(
                    "mesh.primitive_invalid",
                    format!("segments must be 3..=128, got {segments}"),
                ));
            }
            let o = origin.to_array();
            let n = segments as usize;
            let mut vertices = Vec::new();
            for dz in [0.0, h] {
                for i in 0..n {
                    let a = std::f64::consts::TAU * i as f64 / n as f64;
                    vertices.push(v(o[0] + r * a.cos(), o[1] + r * a.sin(), o[2] + dz)?);
                }
            }
            let mut faces = Vec::new();
            for i in 0..n {
                let j = (i + 1) % n;
                faces.push(vec![i as u32, j as u32, (n + j) as u32, (n + i) as u32]);
            }
            faces.push((0..n).rev().map(|i| i as u32).collect()); // bottom cap
            faces.push((0..n).map(|i| (n + i) as u32).collect()); // top cap
            Ok((vertices, faces))
        }
        MeshPrimitive::Terrain {
            origin,
            width,
            depth,
            segments,
            amplitude,
            seed,
        } => {
            let (w, d) = (positive("width", width)?, positive("depth", depth)?);
            if !(1..=64).contains(&segments) || !amplitude.is_finite() || amplitude < 0.0 {
                return Err(err(
                    "mesh.primitive_invalid",
                    format!("terrain segments 1..=64, amplitude >= 0"),
                ));
            }
            let o = origin.to_array();
            let n = segments as usize;
            let mut vertices = Vec::new();
            for j in 0..=n {
                for i in 0..=n {
                    let (x, y) = (w * i as f64 / n as f64, d * j as f64 / n as f64);
                    let z = crate::environment::terrain_height(x, y, amplitude, seed);
                    vertices.push(v(o[0] + x, o[1] + y, o[2] + z)?);
                }
            }
            let mut faces = Vec::new();
            for j in 0..n {
                for i in 0..n {
                    let a = (j * (n + 1) + i) as u32;
                    faces.push(vec![a, a + 1, a + (n + 2) as u32, a + (n + 1) as u32]);
                }
            }
            Ok((vertices, faces))
        }
        MeshPrimitive::MassBox { origin, size, segments } => {
            let [sx, sy, sz] = [positive("size x", size[0])?, positive("size y", size[1])?, positive("size z", size[2])?];
            if !(1..=16).contains(&segments) { return Err(err("mesh.primitive_invalid", "mass segments must be 1..=16")); }
            let o = origin.to_array(); let n = segments as usize;
            // Six subdivided faces sharing cage vertices via key map.
            let mut verts: Vec<MeshVertex> = Vec::new();
            let mut index: BTreeMap<[i64;3], u32> = BTreeMap::new();
            let mut faces = Vec::new();
            let get = |verts: &mut Vec<MeshVertex>, index: &mut BTreeMap<[i64;3],u32>, gx: usize, gy: usize, gz: usize| -> Result<u32,String> {
                let key=[gx as i64, gy as i64, gz as i64];
                if let Some(&i)=index.get(&key){ return Ok(i); }
                verts.push(v(o[0]+sx*gx as f64/n as f64, o[1]+sy*gy as f64/n as f64, o[2]+sz*gz as f64/n as f64)?);
                let i=verts.len() as u32-1; index.insert(key,i); Ok(i)
            };
            // (fixed axis, fixed value, u axis, v axis, flip)
            for (axis, fixed, flip) in [(2usize,0usize,true),(2,n,false),(1,0,false),(1,n,true),(0,0,true),(0,n,false)] {
                for i in 0..n { for j in 0..n {
                    let mut quad=[[0usize;3];4];
                    for (k,(du,dv)) in [(0,0),(1,0),(1,1),(0,1)].iter().enumerate(){
                        let mut g=[0usize;3]; g[axis]=fixed;
                        let others: Vec<usize>=(0..3).filter(|a|*a!=axis).collect();
                        g[others[0]]=i+du; g[others[1]]=j+dv; quad[k]=g;
                    }
                    let mut f=Vec::new();
                    for g in quad { f.push(get(&mut verts,&mut index,g[0],g[1],g[2])?); }
                    if flip { f.reverse(); }
                    faces.push(f);
                }}
            }
            Ok((verts, faces))
        }
        MeshPrimitive::Sphere { origin, radius, segments, rings } => {
            let r=positive("radius",radius)?;
            if !(6..=64).contains(&segments)||!(4..=48).contains(&rings){return Err(err("mesh.primitive_invalid","sphere segments 6..=64, rings 4..=48"));}
            let o=origin.to_array(); let (ns,nr)=(segments as usize,rings as usize);
            let mut verts=vec![v(o[0],o[1],o[2]-r)?];
            for j in 1..nr { let phi=std::f64::consts::PI*j as f64/nr as f64;
                for i in 0..ns { let a=std::f64::consts::TAU*i as f64/ns as f64;
                    verts.push(v(o[0]+r*phi.sin()*a.cos(),o[1]+r*phi.sin()*a.sin(),o[2]-r*phi.cos())?); } }
            let top=verts.len() as u32; verts.push(v(o[0],o[1],o[2]+r)?);
            let mut faces=Vec::new();
            for i in 0..ns { let j=(i+1)%ns; faces.push(vec![0,1+j as u32,1+i as u32]); }
            for j in 0..nr-2 { let a0=1+j*ns; let b0=a0+ns;
                for i in 0..ns { let k=(i+1)%ns;
                    faces.push(vec![(a0+i) as u32,(a0+k) as u32,(b0+k) as u32,(b0+i) as u32]); } }
            let last=1+(nr-2)*ns;
            for i in 0..ns { let j=(i+1)%ns; faces.push(vec![(last+i) as u32,(last+j) as u32,top]); }
            Ok((verts,faces))
        }
        MeshPrimitive::Loft { origin, width, depth, height, twist_rad, top_scale, segments, rings } => {
            let (w,d,h)=(positive("width",width)?,positive("depth",depth)?,positive("height",height)?);
            if !twist_rad.is_finite()||!top_scale.is_finite()||top_scale<=0.0||!(6..=64).contains(&segments)||!(1..=32).contains(&rings){
                return Err(err("mesh.primitive_invalid","loft twist finite, top_scale>0, segments 6..=64, rings 1..=32"));}
            let o=origin.to_array(); let (ns,nr)=(segments as usize,rings as usize);
            let mut verts=Vec::new();
            for j in 0..=nr { let t=j as f64/nr as f64;
                // bulge profile: widest mid-height, Zaha-like
                let bulge=1.0+0.25*(std::f64::consts::PI*t).sin();
                let sc=(1.0+(top_scale-1.0)*t)*bulge;
                let rot=twist_rad*t; let (sn,cs)=rot.sin_cos();
                let lean=0.15*w*t*t;
                for i in 0..ns { let a=std::f64::consts::TAU*i as f64/ns as f64;
                    // superellipse exponent for soft-rectangle plan
                    let (ca,sa)=(a.cos(),a.sin());
                    let px=ca.signum()*ca.abs().powf(0.65)*w/2.0*sc;
                    let py=sa.signum()*sa.abs().powf(0.65)*d/2.0*sc;
                    verts.push(v(o[0]+lean+px*cs-py*sn,o[1]+px*sn+py*cs,o[2]+h*t)?); } }
            let mut faces=Vec::new();
            for j in 0..nr { for i in 0..ns { let k=(i+1)%ns;
                faces.push(vec![(j*ns+i) as u32,(j*ns+k) as u32,((j+1)*ns+k) as u32,((j+1)*ns+i) as u32]); } }
            faces.push((0..ns).rev().map(|i|i as u32).collect());
            faces.push((0..ns).map(|i|(nr*ns+i) as u32).collect());
            Ok((verts,faces))
        }
        MeshPrimitive::Sweep { origin, length, radius, rise, segments, rings } => {
            let (len,r)=(positive("length",length)?,positive("radius",radius)?);
            if !rise.is_finite()||!(6..=48).contains(&segments)||!(2..=64).contains(&rings){
                return Err(err("mesh.primitive_invalid","sweep rise finite, segments 6..=48, rings 2..=64"));}
            let o=origin.to_array(); let (ns,nr)=(segments as usize,rings as usize);
            let mut verts=Vec::new();
            for j in 0..=nr { let t=j as f64/nr as f64;
                // S-curve path in plan, rising smoothly
                let cx=o[0]+len*t; let cy=o[1]+0.35*len*(std::f64::consts::TAU*t).sin()*0.5;
                let cz=o[2]+r+rise*t*t;
                let rr=r*(1.0-0.35*t);
                for i in 0..ns { let a=std::f64::consts::TAU*i as f64/ns as f64;
                    verts.push(v(cx,cy+rr*a.cos(),cz+rr*a.sin())?); } }
            let mut faces=Vec::new();
            for j in 0..nr { for i in 0..ns { let k=(i+1)%ns;
                faces.push(vec![(j*ns+i) as u32,((j+1)*ns+i) as u32,((j+1)*ns+k) as u32,(j*ns+k) as u32]); } }
            faces.push((0..ns).map(|i|i as u32).collect());
            faces.push((0..ns).rev().map(|i|(nr*ns+i) as u32).collect());
            Ok((verts,faces))
        }
        MeshPrimitive::ExtrudedProfile { profile, base_z, height } => {
            let h = positive("height", height)?;
            if !base_z.is_finite() {
                return Err(err("mesh.primitive_invalid", "base_z must be finite"));
            }
            crate::sketch::validate_closed_loop(&profile).map_err(|code| {
                err("mesh.profile_invalid", format!("sketched profile rejected: {code}"))
            })?;
            // Normalise winding to CCW so caps/sides face outward.
            let mut ring = profile;
            if crate::sketch::signed_area(&ring) < 0.0 {
                ring.reverse();
            }
            let n = ring.len();
            let mut verts = Vec::with_capacity(2 * n);
            for dz in [0.0, h] {
                for p in &ring {
                    verts.push(v(p[0], p[1], base_z + dz)?);
                }
            }
            let mut faces = Vec::with_capacity(n + 2);
            for i in 0..n {
                let j = (i + 1) % n;
                faces.push(vec![i as u32, j as u32, (n + j) as u32, (n + i) as u32]);
            }
            faces.push((0..n).rev().map(|i| i as u32).collect());
            faces.push((0..n).map(|i| (n + i) as u32).collect());
            Ok((verts, faces))
        }
    }
}

fn selection_vertices(
    vertices: &[MeshVertex],
    faces: &[Vec<u32>],
    selection: &SubSelection,
) -> Result<Vec<u32>, String> {
    if selection.indices.is_empty() {
        return Err(err(
            "mesh.selection_empty",
            "select at least one sub-object",
        ));
    }
    let mut set = std::collections::BTreeSet::new();
    match selection.mode {
        SubObjectMode::Vertex => {
            for &i in &selection.indices {
                if i as usize >= vertices.len() {
                    return Err(err(
                        "mesh.selection_out_of_range",
                        format!("vertex {i} of {}", vertices.len()),
                    ));
                }
                set.insert(i);
            }
        }
        SubObjectMode::Edge => {
            let edges = mesh_edges(faces);
            for &i in &selection.indices {
                let edge = edges.get(i as usize).ok_or_else(|| {
                    err(
                        "mesh.selection_out_of_range",
                        format!("edge {i} of {}", edges.len()),
                    )
                })?;
                set.insert(edge[0]);
                set.insert(edge[1]);
            }
        }
        SubObjectMode::Face => {
            for &i in &selection.indices {
                let face = faces.get(i as usize).ok_or_else(|| {
                    err(
                        "mesh.selection_out_of_range",
                        format!("face {i} of {}", faces.len()),
                    )
                })?;
                set.extend(face.iter().copied());
            }
        }
    }
    Ok(set.into_iter().collect())
}

/// Apply one edit operation, returning the new geometry. Pure: the
/// caller validates the candidate project before committing.
pub fn apply_operation(
    vertices: &[MeshVertex],
    faces: &[Vec<u32>],
    operation: &MeshOperation,
) -> Result<(Vec<MeshVertex>, Vec<Vec<u32>>), String> {
    match operation {
        MeshOperation::TransformSubObject {
            selection,
            transform,
        } => {
            let targets = selection_vertices(vertices, faces, selection)?;
            let centroid = {
                let mut c = [0.0; 3];
                for &i in &targets {
                    c = add(c, vertices[i as usize].to_array());
                }
                scale(c, 1.0 / targets.len() as f64)
            };
            let mut out = vertices.to_vec();
            for &i in &targets {
                let p = vertices[i as usize].to_array();
                let moved = match *transform {
                    MeshTransform::Translate { delta } => add(p, delta.to_array()),
                    MeshTransform::Rotate {
                        axis,
                        angle_rad,
                        pivot,
                    } => {
                        if !angle_rad.is_finite() {
                            return Err(err("mesh.transform_invalid", "angle must be finite"));
                        }
                        let pivot = pivot.map(|v| v.to_array()).unwrap_or(centroid);
                        let q = sub(p, pivot);
                        let (s, c) = angle_rad.sin_cos();
                        let r = match axis {
                            MeshAxis::X => [q[0], q[1] * c - q[2] * s, q[1] * s + q[2] * c],
                            MeshAxis::Y => [q[0] * c + q[2] * s, q[1], -q[0] * s + q[2] * c],
                            MeshAxis::Z => [q[0] * c - q[1] * s, q[0] * s + q[1] * c, q[2]],
                        };
                        add(pivot, r)
                    }
                    MeshTransform::Scale { factors, pivot } => {
                        if factors.iter().any(|f| !f.is_finite() || *f == 0.0) {
                            return Err(err(
                                "mesh.transform_invalid",
                                "scale factors must be finite and non-zero",
                            ));
                        }
                        let pivot = pivot.map(|v| v.to_array()).unwrap_or(centroid);
                        let q = sub(p, pivot);
                        add(
                            pivot,
                            [q[0] * factors[0], q[1] * factors[1], q[2] * factors[2]],
                        )
                    }
                };
                out[i as usize] =
                    MeshVertex::from_array(moved).map_err(|e| err("mesh.transform_invalid", e))?;
            }
            Ok((out, faces.to_vec()))
        }
        MeshOperation::ExtrudeFace { face, distance } => {
            if !distance.is_finite() || distance.abs() < EPS {
                return Err(err(
                    "mesh.extrude_invalid",
                    "distance must be finite and non-zero",
                ));
            }
            let loop_ = faces.get(*face as usize).ok_or_else(|| {
                err(
                    "mesh.selection_out_of_range",
                    format!("face {face} of {}", faces.len()),
                )
            })?;
            let newell = face_newell(vertices, loop_);
            let len = norm(newell);
            let normal = scale(newell, *distance / len);
            // Boundary face? (every edge used once) -> keep a cap.
            let mut directed: BTreeMap<[u32; 2], usize> = BTreeMap::new();
            for f in faces {
                for i in 0..f.len() {
                    *directed.entry([f[i], f[(i + 1) % f.len()]]).or_default() += 1;
                }
            }
            let is_boundary = (0..loop_.len()).all(|i| {
                let a = loop_[i];
                let b = loop_[(i + 1) % loop_.len()];
                directed.get(&[a, b]).copied().unwrap_or(0)
                    + directed.get(&[b, a]).copied().unwrap_or(0)
                    == 1
            });
            let mut out_vertices = vertices.to_vec();
            let base = out_vertices.len() as u32;
            for &i in loop_ {
                let moved = add(vertices[i as usize].to_array(), normal);
                out_vertices.push(
                    MeshVertex::from_array(moved).map_err(|e| err("mesh.extrude_invalid", e))?,
                );
            }
            let mut out_faces: Vec<Vec<u32>> = faces
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != *face as usize)
                .map(|(_, f)| f.clone())
                .collect();
            if is_boundary {
                let mut cap = loop_.clone();
                cap.reverse();
                out_faces.push(cap);
            }
            for i in 0..loop_.len() {
                let j = (i + 1) % loop_.len();
                out_faces.push(vec![loop_[i], loop_[j], base + j as u32, base + i as u32]);
            }
            out_faces.push((0..loop_.len()).map(|i| base + i as u32).collect());
            Ok((out_vertices, out_faces))
        }
        MeshOperation::InsetFace { face, amount } => {
            inset_face(vertices, faces, *face, *amount, 0.0)
        }
        MeshOperation::BevelFace { face, amount } => {
            inset_face(vertices, faces, *face, *amount, *amount)
        }
        MeshOperation::Subdivide => {
            let mut out_vertices = vertices.to_vec();
            let mut midpoint: BTreeMap<[u32; 2], u32> = BTreeMap::new();
            let mut mid = |a: u32, b: u32, verts: &mut Vec<MeshVertex>| -> Result<u32, String> {
                let key = [a.min(b), a.max(b)];
                if let Some(&index) = midpoint.get(&key) {
                    return Ok(index);
                }
                let p = scale(
                    add(
                        vertices[a as usize].to_array(),
                        vertices[b as usize].to_array(),
                    ),
                    0.5,
                );
                verts
                    .push(MeshVertex::from_array(p).map_err(|e| err("mesh.subdivide_invalid", e))?);
                let index = verts.len() as u32 - 1;
                midpoint.insert(key, index);
                Ok(index)
            };
            let mut out_faces = Vec::new();
            for face in faces {
                let centroid = face_centroid(vertices, face);
                out_vertices.push(
                    MeshVertex::from_array(centroid)
                        .map_err(|e| err("mesh.subdivide_invalid", e))?,
                );
                let c = out_vertices.len() as u32 - 1;
                for i in 0..face.len() {
                    let prev = face[(i + face.len() - 1) % face.len()];
                    let cur = face[i];
                    let next = face[(i + 1) % face.len()];
                    let m_prev = mid(prev, cur, &mut out_vertices)?;
                    let m_next = mid(cur, next, &mut out_vertices)?;
                    out_faces.push(vec![cur, m_next, c, m_prev]);
                }
            }
            Ok((out_vertices, out_faces))
        }
        MeshOperation::Mirror { axis } => {
            let c = centroid_of(vertices);
            let ai = match axis {
                MeshAxis::X => 0,
                MeshAxis::Y => 1,
                MeshAxis::Z => 2,
            };
            let mut out_v = vertices.to_vec();
            let base = out_v.len() as u32;
            for v in vertices {
                let mut p = v.to_array();
                p[ai] = 2.0 * c[ai] - p[ai];
                out_v.push(MeshVertex::from_array(p).map_err(|e| err("mesh.mirror_invalid", e))?);
            }
            let mut out_f = faces.to_vec();
            for f in faces {
                out_f.push(f.iter().rev().map(|i| base + i).collect());
            }
            Ok((out_v, out_f))
        }
        MeshOperation::Array { count, delta } => {
            if *count == 0 || *count > 100 {
                return Err(err("mesh.array_invalid", "count must be 1..=100"));
            }
            let d = delta.to_array();
            let mut out_v = Vec::new();
            let mut out_f = Vec::new();
            for k in 0..*count {
                let base = out_v.len() as u32;
                for v in vertices {
                    let p = add(v.to_array(), scale(d, k as f64));
                    out_v
                        .push(MeshVertex::from_array(p).map_err(|e| err("mesh.array_invalid", e))?);
                }
                for f in faces {
                    out_f.push(f.iter().map(|i| base + i).collect());
                }
            }
            Ok((out_v, out_f))
        }
        MeshOperation::Twist { angle_rad } | MeshOperation::Bend { angle_rad } => {
            if !angle_rad.is_finite() {
                return Err(err("mesh.modifier_invalid", "angle must be finite"));
            }
            let twist = matches!(operation, MeshOperation::Twist { .. });
            let (z0, z1) = z_range(vertices);
            let c = centroid_of(vertices);
            let span = (z1 - z0).max(EPS);
            let mut out_v = Vec::new();
            for v in vertices {
                let p = v.to_array();
                let t = (p[2] - z0) / span;
                let a = angle_rad * t;
                let (sn, cs) = a.sin_cos();
                let q = if twist {
                    let (x, y) = (p[0] - c[0], p[1] - c[1]);
                    [c[0] + x * cs - y * sn, c[1] + x * sn + y * cs, p[2]]
                } else {
                    // Bend in XZ: rotate (x-cx, z-z0) by a*t progressively.
                    let (x, z) = (p[0] - c[0], p[2] - z0);
                    [c[0] + x * cs - z * sn * t, p[1], z0 + x * sn * t + z * cs]
                };
                out_v.push(MeshVertex::from_array(q).map_err(|e| err("mesh.modifier_invalid", e))?);
            }
            Ok((out_v, faces.to_vec()))
        }
        MeshOperation::Taper { factor } => {
            if !factor.is_finite() || *factor <= 0.0 {
                return Err(err("mesh.taper_invalid", "factor must be finite and > 0"));
            }
            let (z0, z1) = z_range(vertices);
            let c = centroid_of(vertices);
            let span = (z1 - z0).max(EPS);
            let mut out_v = Vec::new();
            for v in vertices {
                let p = v.to_array();
                let t = (p[2] - z0) / span;
                let s = 1.0 + (factor - 1.0) * t;
                out_v.push(
                    MeshVertex::from_array([
                        c[0] + (p[0] - c[0]) * s,
                        c[1] + (p[1] - c[1]) * s,
                        p[2],
                    ])
                    .map_err(|e| err("mesh.taper_invalid", e))?,
                );
            }
            Ok((out_v, faces.to_vec()))
        }
        MeshOperation::Lattice { factors } => {
            if factors.iter().any(|f| !f.is_finite() || *f == 0.0) {
                return Err(err(
                    "mesh.lattice_invalid",
                    "factors must be finite and non-zero",
                ));
            }
            let c = centroid_of(vertices);
            let mut out_v = Vec::new();
            for v in vertices {
                let p = v.to_array();
                out_v.push(
                    MeshVertex::from_array([
                        c[0] + (p[0] - c[0]) * factors[0],
                        c[1] + (p[1] - c[1]) * factors[1],
                        c[2] + (p[2] - c[2]) * factors[2],
                    ])
                    .map_err(|e| err("mesh.lattice_invalid", e))?,
                );
            }
            Ok((out_v, faces.to_vec()))
        }
        MeshOperation::Smooth { iterations, lambda } => {
            if *iterations == 0
                || *iterations > 50
                || !lambda.is_finite()
                || !(0.0..=1.0).contains(lambda)
            {
                return Err(err(
                    "mesh.smooth_invalid",
                    "iterations 1..=50, lambda 0..=1",
                ));
            }
            let mut pts: Vec<V3> = vertices.iter().map(|v| v.to_array()).collect();
            let mut neighbours: Vec<Vec<u32>> = vec![Vec::new(); pts.len()];
            for f in faces {
                for i in 0..f.len() {
                    let (a, b) = (f[i], f[(i + 1) % f.len()]);
                    if !neighbours[a as usize].contains(&b) {
                        neighbours[a as usize].push(b);
                    }
                    if !neighbours[b as usize].contains(&a) {
                        neighbours[b as usize].push(a);
                    }
                }
            }
            for _ in 0..*iterations {
                let prev = pts.clone();
                for (i, ns) in neighbours.iter().enumerate() {
                    if ns.is_empty() {
                        continue;
                    }
                    let mut avg = [0.0; 3];
                    for &n in ns {
                        avg = add(avg, prev[n as usize]);
                    }
                    avg = scale(avg, 1.0 / ns.len() as f64);
                    pts[i] = add(prev[i], scale(sub(avg, prev[i]), *lambda));
                }
            }
            let out_v = pts
                .iter()
                .map(|p| MeshVertex::from_array(*p))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| err("mesh.smooth_invalid", e))?;
            Ok((out_v, faces.to_vec()))
        }
        MeshOperation::Solidify { thickness } => {
            if !thickness.is_finite() || *thickness == 0.0 {
                return Err(err(
                    "mesh.solidify_invalid",
                    "thickness must be finite and non-zero",
                ));
            }
            // Offset along averaged vertex normals; reversed back shell;
            // rim walls on boundary edges.
            let normals = vertex_normals(vertices, faces);
            let mut out_v = vertices.to_vec();
            let base = out_v.len() as u32;
            for (i, v) in vertices.iter().enumerate() {
                let p = add(v.to_array(), scale(normals[i], *thickness));
                out_v.push(MeshVertex::from_array(p).map_err(|e| err("mesh.solidify_invalid", e))?);
            }
            let mut out_f = faces.to_vec();
            for f in faces {
                out_f.push(f.iter().rev().map(|i| base + i).collect());
            }
            for (a, b) in boundary_edges(faces) {
                out_f.push(vec![a, b, base + b, base + a]);
            }
            Ok((out_v, out_f))
        }
        MeshOperation::Decimate { tolerance } => {
            // SA-108 vertex clustering: vertices fall into a regular
            // grid of cell size `tolerance`; each occupied cell
            // collapses to the centroid of its vertices
            // (deterministic BTreeMap order). Faces that degenerate
            // or duplicate after clustering are dropped.
            if !tolerance.is_finite() || *tolerance <= 0.0 {
                return Err(err(
                    "mesh.decimate_invalid",
                    "tolerance must be finite and > 0",
                ));
            }
            let cell = *tolerance;
            let mut clusters: BTreeMap<[i64; 3], (V3, usize)> = BTreeMap::new();
            let mut keys: Vec<[i64; 3]> = Vec::with_capacity(vertices.len());
            for v in vertices {
                let p = v.to_array();
                let key = [
                    (p[0] / cell).floor() as i64,
                    (p[1] / cell).floor() as i64,
                    (p[2] / cell).floor() as i64,
                ];
                keys.push(key);
                let entry = clusters.entry(key).or_insert(([0.0; 3], 0));
                entry.0 = add(entry.0, p);
                entry.1 += 1;
            }
            let mut cluster_index: BTreeMap<[i64; 3], u32> = BTreeMap::new();
            let mut out_v: Vec<MeshVertex> = Vec::with_capacity(clusters.len());
            for (key, (sum, count)) in &clusters {
                cluster_index.insert(*key, out_v.len() as u32);
                out_v.push(
                    MeshVertex::from_array(scale(*sum, 1.0 / *count as f64))
                        .map_err(|e| err("mesh.decimate_invalid", e))?,
                );
            }
            let remap: Vec<u32> = keys.iter().map(|k| cluster_index[k]).collect();
            let mut out_f: Vec<Vec<u32>> = Vec::new();
            let mut seen_faces: std::collections::BTreeSet<Vec<u32>> = Default::default();
            for f in faces {
                let mut nf: Vec<u32> = Vec::new();
                for &i in f {
                    let r = remap[i as usize];
                    if nf.last() != Some(&r) {
                        nf.push(r);
                    }
                }
                if nf.len() > 1 && nf.first() == nf.last() {
                    nf.pop();
                }
                let unique: HashSet<u32> = nf.iter().copied().collect();
                if nf.len() < 3 || unique.len() != nf.len() {
                    continue;
                }
                if face_area(&out_v, &nf) <= 1e-9 {
                    continue;
                }
                let mut sorted = nf.clone();
                sorted.sort_unstable();
                if seen_faces.insert(sorted) {
                    out_f.push(nf);
                }
            }
            if out_f.is_empty() {
                return Err(err(
                    "mesh.decimate_invalid",
                    "decimation removed every face; lower tolerance",
                ));
            }
            // Compact to vertices actually used by kept faces.
            let mut used: BTreeMap<u32, u32> = BTreeMap::new();
            let mut compact_v: Vec<MeshVertex> = Vec::new();
            for f in &out_f {
                for &i in f {
                    if !used.contains_key(&i) {
                        used.insert(i, compact_v.len() as u32);
                        compact_v.push(out_v[i as usize]);
                    }
                }
            }
            let compact_f: Vec<Vec<u32>> = out_f
                .iter()
                .map(|f| f.iter().map(|i| used[i]).collect())
                .collect();
            Ok((compact_v, compact_f))
        }

        MeshOperation::SubdivideSmooth { iterations } => {
            if !(1..=3).contains(iterations) { return Err(err("mesh.subdivide_smooth_invalid","iterations must be 1..=3")); }
            let mut cur_v = vertices.to_vec(); let mut cur_f = faces.to_vec();
            for _ in 0..*iterations {
                let (nv, nf) = apply_operation(&cur_v, &cur_f, &MeshOperation::Subdivide)?;
                let (sv, sf) = apply_operation(&nv, &nf, &MeshOperation::Smooth { iterations: 2, lambda: 0.5 })?;
                cur_v = sv; cur_f = sf;
                if cur_v.len() > MAX_MESH_VERTICES || cur_f.len() > MAX_MESH_FACES {
                    return Err(err("mesh.too_large","smooth subdivision exceeds mesh limits"));
                }
            }
            Ok((cur_v, cur_f))
        }
        MeshOperation::Refine { iterations, smooth_lambda } => {
            if !(1..=2).contains(iterations)
                || !smooth_lambda.is_finite()
                || !(0.0..=1.0).contains(smooth_lambda)
            {
                return Err(err(
                    "mesh.refine_invalid",
                    "iterations must be 1..=2 and smooth_lambda within 0..=1",
                ));
            }
            let mut cur_v = vertices.to_vec();
            let mut cur_f = faces.to_vec();
            for _ in 0..*iterations {
                let (nv, nf) = apply_operation(&cur_v, &cur_f, &MeshOperation::Subdivide)?;
                if nv.len() > MAX_MESH_VERTICES || nf.len() > MAX_MESH_FACES {
                    return Err(err(
                        "mesh.refine_too_large",
                        format!(
                            "refinement would produce {} vertices / {} faces, over the {MAX_MESH_VERTICES}/{MAX_MESH_FACES} cap; decimate first or refine fewer iterations",
                            nv.len(),
                            nf.len()
                        ),
                    ));
                }
                if *smooth_lambda > 0.0 {
                    let (sv, sf) = apply_operation(
                        &nv,
                        &nf,
                        &MeshOperation::Smooth { iterations: 1, lambda: *smooth_lambda },
                    )?;
                    cur_v = sv;
                    cur_f = sf;
                } else {
                    cur_v = nv;
                    cur_f = nf;
                }
            }
            Ok((cur_v, cur_f))
        }
        MeshOperation::Panelize { u, v: vv } => {
            let (u, vv) = (*u, *vv);
            if !(1..=24).contains(&u) || !(1..=24).contains(&vv) {
                return Err(err("mesh.panelize_invalid","panel grid must be 1..=24 each way"));
            }
            if u == 1 && vv == 1 { return Ok((vertices.to_vec(), faces.to_vec())); }
            let mut out_v = vertices.to_vec();
            let mut cache: BTreeMap<(usize,u32,u32), u32> = BTreeMap::new();
            let mut out_f = Vec::new();
            for (fi, face) in faces.iter().enumerate() {
                if face.len() != 4 {
                    // non-quad: keep as one panel (honest limit)
                    out_f.push(face.clone()); continue;
                }
                let c: Vec<V3> = face.iter().map(|&i| vertices[i as usize].to_array()).collect();
                let mut grid: Vec<Vec<u32>> = Vec::new();
                for j in 0..=vv { let mut row=Vec::new();
                    for i in 0..=u {
                        // reuse original corners
                        let corner = match (i,j) { (0,0)=>Some(face[0]), (x,0) if x==u=>Some(face[1]),
                            (x,y) if x==u&&y==vv=>Some(face[2]), (0,y) if y==vv=>Some(face[3]), _=>None };
                        if let Some(idx)=corner { row.push(idx); continue; }
                        let key=(fi,i,j);
                        if let Some(&idx)=cache.get(&key){ row.push(idx); continue; }
                        let (tu,tv)=(i as f64/u as f64, j as f64/vv as f64);
                        let p=[0,1,2].map(|k| c[0][k]*(1.0-tu)*(1.0-tv)+c[1][k]*tu*(1.0-tv)+c[2][k]*tu*tv+c[3][k]*(1.0-tu)*tv);
                        out_v.push(MeshVertex::from_array(p).map_err(|e|err("mesh.panelize_invalid",e))?);
                        let idx=out_v.len() as u32-1; cache.insert(key,idx); row.push(idx);
                    } grid.push(row); }
                for j in 0..vv as usize { for i in 0..u as usize {
                    out_f.push(vec![grid[j][i],grid[j][i+1],grid[j+1][i+1],grid[j+1][i]]);
                }}
            }
            if out_v.len() > MAX_MESH_VERTICES || out_f.len() > MAX_MESH_FACES {
                return Err(err("mesh.too_large","panelization exceeds mesh limits"));
            }
            Ok((out_v,out_f))
        }
        MeshOperation::Wireframe { thickness } => {
            if !thickness.is_finite() || *thickness <= 0.0 {
                return Err(err(
                    "mesh.wireframe_invalid",
                    "thickness must be finite and > 0",
                ));
            }
            let h = thickness / 2.0;
            let mut out_v: Vec<MeshVertex> = Vec::new();
            let mut out_f: Vec<Vec<u32>> = Vec::new();
            for (a, b) in unique_edges(faces) {
                let (pa, pb) = (
                    vertices[a as usize].to_array(),
                    vertices[b as usize].to_array(),
                );
                let dir = sub(pb, pa);
                let len = norm(dir);
                if len < EPS {
                    continue;
                }
                let dir = scale(dir, 1.0 / len);
                let helper = if dir[2].abs() < 0.9 {
                    [0.0, 0.0, 1.0]
                } else {
                    [0.0, 1.0, 0.0]
                };
                let u = scale(cross(dir, helper), h / norm(cross(dir, helper)));
                let w = scale(cross(dir, u), h / norm(cross(dir, u)) * h / h);
                let base = out_v.len() as u32;
                for p in [pa, pb] {
                    for (su, sw) in [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)] {
                        let q = add(add(p, scale(u, su)), scale(w, sw));
                        out_v.push(
                            MeshVertex::from_array(q)
                                .map_err(|e| err("mesh.wireframe_invalid", e))?,
                        );
                    }
                }
                for i in 0..4 {
                    let j = (i + 1) % 4;
                    out_f.push(vec![
                        base + i as u32,
                        base + j as u32,
                        base + 4 + j as u32,
                        base + 4 + i as u32,
                    ]);
                }
                out_f.push(vec![base + 3, base + 2, base + 1, base]);
                out_f.push(vec![base + 4, base + 5, base + 6, base + 7]);
            }
            if out_f.is_empty() {
                return Err(err("mesh.wireframe_invalid", "mesh has no edges"));
            }
            Ok((out_v, out_f))
        }
    }
}

fn centroid_of(vertices: &[MeshVertex]) -> V3 {
    let mut c = [0.0; 3];
    for v in vertices {
        c = add(c, v.to_array());
    }
    if vertices.is_empty() {
        c
    } else {
        scale(c, 1.0 / vertices.len() as f64)
    }
}
fn z_range(vertices: &[MeshVertex]) -> (f64, f64) {
    vertices
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
            (lo.min(v.z.value()), hi.max(v.z.value()))
        })
}
fn unique_edges(faces: &[Vec<u32>]) -> Vec<(u32, u32)> {
    let mut edges = Vec::new();
    for f in faces {
        for i in 0..f.len() {
            let (a, b) = (f[i], f[(i + 1) % f.len()]);
            let e = if a < b { (a, b) } else { (b, a) };
            if !edges.contains(&e) {
                edges.push(e);
            }
        }
    }
    edges
}
fn boundary_edges(faces: &[Vec<u32>]) -> Vec<(u32, u32)> {
    let mut directed: Vec<(u32, u32)> = Vec::new();
    for f in faces {
        for i in 0..f.len() {
            directed.push((f[i], f[(i + 1) % f.len()]));
        }
    }
    directed
        .iter()
        .cloned()
        .filter(|(a, b)| !directed.contains(&(*b, *a)))
        .collect()
}
fn vertex_normals(vertices: &[MeshVertex], faces: &[Vec<u32>]) -> Vec<V3> {
    let mut normals = vec![[0.0; 3]; vertices.len()];
    for f in faces {
        let n = face_newell(vertices, f);
        for &i in f {
            normals[i as usize] = add(normals[i as usize], n);
        }
    }
    normals
        .iter()
        .map(|n| {
            let l = norm(*n);
            if l < EPS {
                [0.0, 0.0, 1.0]
            } else {
                scale(*n, 1.0 / l)
            }
        })
        .collect()
}

/// Shared inset/bevel: inner ring shrunk toward the centroid by
/// `amount`, optionally raised along the normal by `raise`.
fn inset_face(
    vertices: &[MeshVertex],
    faces: &[Vec<u32>],
    face: u32,
    amount: f64,
    raise: f64,
) -> Result<(Vec<MeshVertex>, Vec<Vec<u32>>), String> {
    if !amount.is_finite() || amount <= 0.0 {
        return Err(err("mesh.inset_invalid", "amount must be finite and > 0 m"));
    }
    let loop_ = faces.get(face as usize).ok_or_else(|| {
        err(
            "mesh.selection_out_of_range",
            format!("face {face} of {}", faces.len()),
        )
    })?;
    let centroid = face_centroid(vertices, loop_);
    let newell = face_newell(vertices, loop_);
    let normal = scale(newell, raise / norm(newell));
    let mut out_vertices = vertices.to_vec();
    let base = out_vertices.len() as u32;
    for &i in loop_ {
        let p = vertices[i as usize].to_array();
        let toward = sub(centroid, p);
        let dist = norm(toward);
        if amount >= dist {
            return Err(err(
                "mesh.inset_too_large",
                format!("amount {amount} m reaches the face centroid ({dist:.3} m)"),
            ));
        }
        let moved = add(add(p, scale(toward, amount / dist)), normal);
        out_vertices.push(MeshVertex::from_array(moved).map_err(|e| err("mesh.inset_invalid", e))?);
    }
    let mut out_faces: Vec<Vec<u32>> = faces
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != face as usize)
        .map(|(_, f)| f.clone())
        .collect();
    for i in 0..loop_.len() {
        let j = (i + 1) % loop_.len();
        out_faces.push(vec![loop_[i], loop_[j], base + j as u32, base + i as u32]);
    }
    out_faces.push((0..loop_.len()).map(|i| base + i as u32).collect());
    Ok((out_vertices, out_faces))
}
