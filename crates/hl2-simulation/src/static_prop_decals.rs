//! Decals on static props land on the drawn mesh (Source SDK game/client/fx_impact.cpp Impact:
//! AddDecalToStaticProp with the shot's ray continued 8 units past the trace's end; the engine's
//! studio AddDecal paints the model's triangles along that ray). Our trace stops at a static
//! prop's VPhysics hull, which can sit several units off the drawn mesh (a tree's trunk inside
//! its hull), so the hit moves to where the continued shot meets the prop's front-facing
//! triangles.
use crate::physics::RayHit;
use glam::{Quat, Vec3};
use modkit_core::decals::DecalVertex;
use modkit_core::studio_decals::{project, ray_distance, SkinVertex};
use modkit_core::{Surface, World};

/// fx_impact.cpp: the decal ray runs this far past the trace's end.
const PAST_HIT: f32 = 8.;
/// How far in front of the hull hit a drawn face may lie (a mesh poking out of its hull): our
/// bound, as impacts' STATIC_PROP_GAP.
const BEFORE_HIT: f32 = 4.;
/// Static props whose origin is farther than this from the hit are not tested (our bound,
/// above any HL2 static prop's reach from its origin).
const NEAR: f32 = 1024.;

fn instance_skin_surfaces(
    world: &World,
    instance: &modkit_core::ModelInstance,
) -> Option<Vec<(Vec<SkinVertex>, Vec<u32>)>> {
    let surfaces = world.model_assets.get(&instance.asset_key())?;
    let rotation = crate::physics::angles(instance.angles);
    let place = |p: Vec3| instance.origin + rotation * (p * instance.scale);
    Some(
        surfaces
            .iter()
            .map(|surface| {
                let vertices = surface
                    .vertices
                    .iter()
                    .map(|v| {
                        let posed = place(v.position);
                        SkinVertex {
                            posed,
                            bind: posed,
                            joints: [0; 4],
                            weights: [1., 0., 0., 0.],
                        }
                    })
                    .collect();
                (vertices, surface.indices.clone())
            })
            .collect(),
    )
}

fn instance_ray_hit(
    surfaces: &[(Vec<SkinVertex>, Vec<u32>)],
    start: Vec3,
    direction: Vec3,
) -> Option<(f32, Vec3)> {
    let mut best: Option<(f32, Vec3)> = None;
    let reach = BEFORE_HIT + PAST_HIT;
    for (vertices, indices) in surfaces {
        for tri in indices.as_chunks::<3>().0 {
            let Some(t) = ray_distance(vertices, tri, start, direction, reach) else {
                continue;
            };
            if best.is_none_or(|(nearest, _)| t < nearest) {
                let [a, b, c] = tri.map(|i| vertices[i as usize].posed);
                best = Some((t, (b - a).cross(c - a).normalize_or_zero()));
            }
        }
    }
    best
}

/// `hit` moved onto the drawn triangles of a static prop along `direction`: the nearest
/// front-facing one from BEFORE_HIT before the hit to PAST_HIT past it, with that triangle's
/// normal. None when no static prop's mesh lies on that stretch.
pub fn on_mesh(world: &World, hit: &RayHit, direction: Vec3) -> Option<RayHit> {
    let direction = direction.normalize_or_zero();
    if direction == Vec3::ZERO {
        return None;
    }
    let start = hit.position - direction * BEFORE_HIT;
    let mut best: Option<(f32, Vec3)> = None;
    let props = world.model_instances.iter().filter(|instance| {
        instance.entity.is_none()
            && !instance.background
            && instance.origin.distance(hit.position) < NEAR
    });
    for instance in props {
        let Some(surfaces) = instance_skin_surfaces(world, instance) else {
            continue;
        };
        if let Some((t, normal)) = instance_ray_hit(&surfaces, start, direction) {
            if best.is_none_or(|(nearest, _)| t < nearest) {
                best = Some((t, normal));
            }
        }
    }
    best.map(|(t, normal)| RayHit {
        position: start + direction * t,
        normal,
        ..*hit
    })
}

/// A mark on the given (surface, triangle) indices of a model turned by `rotation`, shot along
/// `direction` (retail StudioRender.dll, `studio_decals::project`): over every facet it reaches,
/// longer the more the surface leans away. `center`, `radius` and the result are the mesh's own.
pub(crate) fn on_model(
    surfaces: &[Surface],
    triangles: impl IntoIterator<Item = (usize, usize)>,
    (center, rotation, direction, radius): (Vec3, Quat, Vec3, f32),
) -> Vec<DecalVertex> {
    let mut marks = Vec::new();
    for (s, t) in triangles {
        let surface = &surfaces[s];
        if surface.background || surface.lightmap.is_some() {
            continue;
        }
        let corners = [0, 1, 2].map(|k| {
            let bind = surface.vertices[surface.indices[3 * t + k] as usize].position;
            SkinVertex {
                posed: rotation * bind,
                bind,
                joints: [0; 4],
                weights: [1., 0., 0., 0.],
            }
        });
        let vertices = project(&corners, &[0, 1, 2], rotation * center, direction, radius);
        marks.extend(vertices.into_iter().map(|v| DecalVertex {
            position: v.bind + v.normal * 0.06,
            uv: v.uv,
        }));
    }
    marks
}

/// Projects a decal across the static prop `prop_index` along `direction`, snapping the
/// `.phy` hull hit onto the prop's render mesh when present and tolerating curved/sloped facets.
pub fn project_on_prop(
    world: &World,
    prop_index: usize,
    hit: &RayHit,
    direction: Vec3,
    radius: f32,
) -> Option<(Vec3, Vec3, Vec<DecalVertex>)> {
    let instance = world.model_instances.get(prop_index)?;
    let surfaces = instance_skin_surfaces(world, instance)?;
    let dir = direction.normalize_or_zero();
    let dir = if dir == Vec3::ZERO { -hit.normal } else { dir };
    let start = hit.position - dir * BEFORE_HIT;
    let (center, normal) = match instance_ray_hit(&surfaces, start, dir) {
        Some((t, tri_normal)) => (start + dir * t, tri_normal),
        None => (hit.position, hit.normal),
    };
    let mut vertices = Vec::new();
    for (skin_verts, indices) in &surfaces {
        for v in project(skin_verts, indices, center, dir, radius) {
            vertices.push(DecalVertex {
                position: v.bind + v.normal * 0.15,
                uv: v.uv,
            });
        }
    }
    Some((center, normal, vertices))
}

impl crate::impacts::Impacts {
    /// Applies a projected decal onto a static prop using its `$modelmaterial` when loaded.
    pub(crate) fn add_static_prop_decal(
        &mut self,
        prop_index: usize,
        hit: &RayHit,
        direction: Vec3,
        material: &str,
        world: &World,
    ) -> bool {
        let Some(texture) = self.textures.get(material) else {
            return true;
        };
        let radius = f32::from(texture.image.width) * texture.scale * 0.5;
        let Some((center, normal, vertices)) =
            project_on_prop(world, prop_index, hit, direction, radius)
        else {
            return false;
        };
        if vertices.is_empty() {
            return false;
        }
        let render_material = self
            .model_materials
            .get(material)
            .filter(|m| self.textures.contains_key(*m))
            .cloned()
            .unwrap_or_else(|| material.to_string());
        let translucent = self
            .textures
            .get(&render_material)
            .is_some_and(|t| t.translucent);
        let tint = if translucent {
            world
                .lighting
                .as_ref()
                .map(|lighting| {
                    let n = normal.normalize_or_zero();
                    lighting
                        .state_at(center + n)
                        .vertex_light(center, n, false)
                        .to_array()
                })
                .unwrap_or([1.; 3])
        } else {
            [1.; 3]
        };
        if self.marks.len() >= 256 {
            self.marks.remove(0);
        }
        self.marks.push(crate::impacts::Mark {
            id: self.created,
            vertices,
            faces: Default::default(),
            material: render_material,
            entity: usize::MAX,
            scale: 1.,
            tint,
        });
        self.created += 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mark on a model is shot along the ray: on a face that leans 60 degrees away it is twice
    /// as long, and it runs on over the next facet; its top is up however the model is turned.
    #[test]
    fn a_mark_on_a_model_follows_the_shot() {
        let wall = world(0.).model_assets["tree.mdl#0"].clone();
        let mark = |rotation: Quat, direction: Vec3| {
            let shot = (Vec3::ZERO, rotation, direction, 2.);
            on_model(&wall, [(0, 0), (0, 1)], shot)
        };
        let size = |marks: &[DecalVertex], axis: usize| {
            let at = marks.iter().map(|v| v.position[axis]);
            at.clone().fold(f32::MIN, f32::max) - at.fold(f32::MAX, f32::min)
        };
        let straight = mark(Quat::IDENTITY, Vec3::X);
        assert!((size(&straight, 1) - 4.).abs() < 0.01 && (size(&straight, 2) - 4.).abs() < 0.01);
        let slanted = mark(Quat::IDENTITY, Vec3::new(0.5, 0.75_f32.sqrt(), 0.));
        assert!((size(&slanted, 1) - 8.).abs() < 0.01 && (size(&slanted, 2) - 4.).abs() < 0.01);
        // Upside down (half a turn about the shot), the texture's top is at the mesh's bottom.
        for (rotation, up) in [
            (Quat::IDENTITY, 1.),
            (Quat::from_rotation_x(std::f32::consts::PI), -1.),
        ] {
            let marks = mark(rotation, Vec3::X);
            let top = marks
                .iter()
                .max_by(|a, b| a.uv.y.total_cmp(&b.uv.y))
                .unwrap();
            assert!(top.position.z * up > 1.9, "{top:?}");
        }
    }

    /// A static prop whose drawn face (facing -x, 16 square) stands at `x`.
    fn world(x: f32) -> World {
        let vertex = |y: f32, z: f32| modkit_core::Vertex {
            position: Vec3::new(x, y, z),
            uv: glam::Vec2::ZERO,
            color: [255; 4],
            light_uv: glam::Vec2::ZERO,
            skin: None,
            normal: Vec3::NEG_X,
        };
        let mut world = World::default();
        world.model_assets.insert(
            "tree.mdl#0".into(),
            vec![modkit_core::Surface {
                background: false,
                material: "bark".into(),
                vertices: vec![
                    vertex(-8., -8.),
                    vertex(-8., 8.),
                    vertex(8., -8.),
                    vertex(8., 8.),
                ],
                indices: vec![0, 1, 2, 2, 1, 3],
                lightmap: None,
                flex_source: None,
            }],
        );
        world.model_instances.push(modkit_core::ModelInstance {
            background: false,
            model: "tree.mdl".into(),
            origin: Vec3::ZERO,
            angles: Vec3::ZERO,
            skin: 0,
            body: 0,
            scale: 1.,
            kind: "static_prop".into(),
            solid: true,
            solid_mode: Some(6),
            entity: None,
            look: String::new(),
        });
        world
    }

    #[test]
    fn a_hull_hit_moves_along_the_shot_onto_the_drawn_face() {
        let hit = RayHit {
            entity: usize::MAX,
            position: Vec3::new(6., 1., 2.),
            normal: Vec3::NEG_X,
            ..Default::default()
        };
        // The face 4 units inside the hull: within the 8 the decal ray runs past the hit.
        let moved = on_mesh(&world(10.), &hit, Vec3::X).expect("face within reach");
        assert!(moved.position.distance(Vec3::new(10., 1., 2.)) < 1e-4);
        assert!(moved.normal.distance(Vec3::NEG_X) < 1e-4);
        // A face 2 units outside the hull is found too; one 9 units inside is not.
        assert!(on_mesh(&world(4.), &hit, Vec3::X).is_some());
        assert!(on_mesh(&world(15.), &hit, Vec3::X).is_none());
        // Shot from the far side, the face's back is not a front face.
        let behind = RayHit {
            position: Vec3::new(14., 1., 2.),
            ..hit
        };
        assert!(on_mesh(&world(10.), &behind, Vec3::NEG_X).is_none());
    }

    #[test]
    fn project_on_prop_clips_across_steeply_sloped_facets() {
        // Two facets bent ~60 deg apart (past the 31.8 deg world Frame::clip cutoff):
        // left half faces (-1, 0, 0), right half faces (-0.5, 0.866, 0).
        let v = |position: Vec3| modkit_core::Vertex {
            position,
            uv: glam::Vec2::ZERO,
            color: [255; 4],
            light_uv: glam::Vec2::ZERO,
            skin: None,
            normal: Vec3::NEG_X,
        };
        let mut world = World::default();
        world.model_assets.insert(
            "slide.mdl#0".into(),
            vec![modkit_core::Surface {
                background: false,
                material: "metal".into(),
                vertices: vec![
                    v(Vec3::new(0., -16., -16.)),
                    v(Vec3::new(0., -16., 16.)),
                    v(Vec3::new(0., 0., -16.)),
                    v(Vec3::new(0., 0., 16.)),
                    v(Vec3::new(14., 8., -16.)),
                    v(Vec3::new(14., 8., 16.)),
                ],
                indices: vec![0, 1, 2, 2, 1, 3, 2, 3, 4, 4, 3, 5],
                lightmap: None,
                flex_source: None,
            }],
        );
        world.model_instances.push(modkit_core::ModelInstance {
            background: false,
            model: "slide.mdl".into(),
            origin: Vec3::ZERO,
            angles: Vec3::ZERO,
            skin: 0,
            body: 0,
            scale: 1.,
            kind: "static_prop".into(),
            solid: true,
            solid_mode: Some(6),
            entity: None,
            look: String::new(),
        });
        let hit = RayHit {
            entity: usize::MAX,
            position: Vec3::new(-2., 0., 0.),
            normal: Vec3::NEG_X,
            ..Default::default()
        };
        let (_, _, verts) = project_on_prop(&world, 0, &hit, Vec3::X, 32.).unwrap();
        assert!(
            verts.len() >= 12,
            "expected triangles on both facets: {}",
            verts.len()
        );
    }
}
