//! Grounds blended across a model's triangles: where a model's surfaces the pack names as
//! grounds of different terrain types (`ground` on `[[material]]`) meet, each border triangle is
//! laid again in its neighbour's ground, a little over it, its vertices carrying that ground's
//! share round them. The shader keeps the copy where the share and a ragged noise outweigh the
//! ground under it (`gbuffer.wgsl` `blend_kept`), so the border wanders as the land's does
//! rather than running along the triangles.

use std::collections::HashMap;

use crate::asset::mesh::{MeshData, SubMesh, Vertex};

/// How far over its triangle a blended copy lies, metres along its normal.
pub const LIFT: f32 = 0.003;
/// Vertices closer than this, metres, are one where grounds meet.
const WELD: f32 = 0.001;
/// The copy's vertex word: its share (bits 8 to 15), that it is a copy (bit 16), and which way
/// its noise runs (bit 17), beside the shade in the low byte.
pub const COPY: u32 = 1 << 16;
pub const FLIP: u32 = 1 << 17;

/// Lays `mesh`'s border triangles again in their neighbours' grounds; `ground_of` gives each
/// sub-mesh's ground (its terrain type), none where it is not ground. Whether it laid any.
pub fn blend(mesh: &mut MeshData, ground_of: &[Option<u8>]) -> bool {
    let ground = |k: usize| ground_of.get(k).copied().flatten();
    // Each triangle's sub-mesh and corners, of the sub-meshes that are ground.
    let mut tris: Vec<(usize, [u32; 3])> = Vec::new();
    for (k, s) in mesh.submeshes.iter().enumerate() {
        if ground(k).is_none() {
            continue;
        }
        let first = s.first_index as usize;
        let end = first + s.index_count as usize;
        for t in mesh
            .indices
            .get(first..end)
            .unwrap_or(&[])
            .as_chunks::<3>()
            .0
        {
            tris.push((k, [t[0], t[1], t[2]]));
        }
    }
    if tris.is_empty() {
        return false;
    }
    // Corners welded by where they stand; each welded corner's grounds, by the angle their
    // triangles take round it.
    #[allow(clippy::cast_possible_truncation)] // millimetres of a model
    let key = |v: &Vertex| v.position.map(|c| (c / WELD).round() as i64);
    let mut weld: HashMap<[i64; 3], usize> = HashMap::new();
    let mut corner_of = vec![0usize; mesh.vertices.len()];
    for (i, v) in mesh.vertices.iter().enumerate() {
        let n = weld.len();
        corner_of[i] = *weld.entry(key(v)).or_insert(n);
    }
    let mut counts: Vec<HashMap<u8, f32>> = vec![HashMap::new(); weld.len()];
    let at = |i: u32| glam::Vec3::from(mesh.vertices[i as usize].position);
    for (k, t) in &tris {
        let g = ground(*k).unwrap_or(0);
        for j in 0..3 {
            let (a, b, c) = (at(t[j]), at(t[(j + 1) % 3]), at(t[(j + 2) % 3]));
            let angle = (b - a).angle_between(c - a);
            if angle.is_finite() {
                *counts[corner_of[t[j] as usize]].entry(g).or_insert(0.0) += angle;
            }
        }
    }
    let share = |i: u32, g: u8| -> f32 {
        let c = &counts[corner_of[i as usize]];
        let all: f32 = c.values().sum();
        c.get(&g).copied().unwrap_or(0.0) / all.max(1e-6)
    };
    // The sub-mesh each ground is drawn with: its first.
    let mut drawn_with: HashMap<u8, usize> = HashMap::new();
    for k in 0..mesh.submeshes.len() {
        if let Some(g) = ground(k) {
            drawn_with.entry(g).or_insert(k);
        }
    }
    // Each border triangle again in each neighbouring ground, grouped by that ground.
    let mut copies: HashMap<u8, Vec<u32>> = HashMap::new();
    let mut vertices = std::mem::take(&mut mesh.vertices);
    for (k, t) in &tris {
        let own = ground(*k).unwrap_or(0);
        let mut near: Vec<u8> = t
            .iter()
            .flat_map(|&i| counts[corner_of[i as usize]].keys().copied())
            .filter(|g| *g != own)
            .collect();
        near.sort_unstable();
        near.dedup();
        for g in near {
            let out = copies.entry(g).or_default();
            for &i in t {
                let mut v = vertices[i as usize];
                let n = glam::Vec3::from(v.normal);
                let p = glam::Vec3::from(v.position) + n * LIFT;
                v.position = p.to_array();
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // 0 to 255
                let w = (share(i, g) * 255.0).round() as u32;
                v.extra[1] = (v.extra[1] & 0xFF) | (w << 8) | COPY | if g > own { 0 } else { FLIP };
                out.push(u32::try_from(vertices.len()).unwrap_or(u32::MAX));
                vertices.push(v);
            }
        }
    }
    mesh.vertices = vertices;
    let mut grounds: Vec<u8> = copies.keys().copied().collect();
    grounds.sort_unstable();
    for g in grounds {
        let Some(&k) = drawn_with.get(&g) else {
            continue;
        };
        let indices = &copies[&g];
        let s = &mesh.submeshes[k];
        let sub = SubMesh {
            surface_index: s.surface_index,
            surface: s.surface,
            sides: s.sides,
            first_index: u32::try_from(mesh.indices.len()).unwrap_or(u32::MAX),
            index_count: u32::try_from(indices.len()).unwrap_or(0),
        };
        mesh.indices.extend_from_slice(indices);
        mesh.submeshes.push(sub);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asset::mesh::Sides;

    fn v(x: f32, y: f32) -> Vertex {
        Vertex {
            position: [x, y, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [x, y],
            extra: [0, 0],
        }
    }

    /// Two squares of two grounds side by side, each its own corners: the border's triangles are
    /// laid again in the other ground, lifted, each copy's corners carrying that ground's share
    /// (a half on the border, none away from it); a mesh with one ground lays none.
    #[test]
    fn a_border_is_laid_again_in_the_neighbouring_ground() {
        let quad = |x: f32| [v(x, 0.0), v(x + 1.0, 0.0), v(x + 1.0, 1.0), v(x, 1.0)];
        let mut vertices = quad(0.0).to_vec();
        vertices.extend(quad(1.0));
        let sub = |k: u32| SubMesh {
            surface_index: u16::try_from(k).unwrap_or(0),
            surface: None,
            sides: Sides::One,
            first_index: k * 6,
            index_count: 6,
        };
        let mut mesh = MeshData {
            vertices,
            indices: vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7],
            submeshes: vec![sub(0), sub(1)],
            center: [1.0, 0.5, 0.0],
            radius: 1.2,
        };
        let plain = mesh.clone();
        assert!(blend(&mut mesh, &[Some(3), Some(13)]));
        assert_eq!(mesh.submeshes.len(), 4);
        let copy = &mesh.submeshes[2];
        assert_eq!(
            copy.surface_index, 0,
            "the ground 3's copies are drawn as ground 3"
        );
        let corners = &mesh.indices[copy.first_index as usize..][..copy.index_count as usize];
        for &i in corners {
            let c = mesh.vertices[i as usize];
            assert!((c.position[2] - LIFT).abs() < 1e-6);
            assert_ne!(c.extra[1] & COPY, 0);
            let w = (c.extra[1] >> 8) & 0xFF;
            if (c.position[0] - 1.0).abs() < 1e-3 {
                assert!((126..=129).contains(&w), "{w} on the border");
            } else {
                assert_eq!(w, 0, "away from it");
            }
        }
        let mut one = plain.clone();
        assert!(!blend(&mut one, &[Some(3), None]) || one.submeshes.len() == 2);
        assert_eq!(one.submeshes.len(), 2);
        let mut alike = plain;
        blend(&mut alike, &[Some(3), Some(3)]);
        assert_eq!(alike.submeshes.len(), 2);
    }
}
