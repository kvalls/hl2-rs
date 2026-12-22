use super::super::lights;
use super::*;
use source_assets::{bsp::Bsp, install, vpk::Vfs};

/// The slopes of installed maps: every lit one is found with the ground it lies on, and its light
/// taken anew is what the map's compiler left there.
#[test]
#[ignore = "needs the owned installation"]
fn owned_slopes_bake_as_compiled() {
    let vfs = Vfs::mount_game(&install::discover().unwrap(), "hl2").unwrap();
    for map in ["d1_canals_06", "d2_coast_03"] {
        let bytes = vfs.read(&format!("maps/{map}.bsp")).unwrap().unwrap();
        let world = Bsp::parse(&bytes).unwrap().world(map).unwrap();
        let start = std::time::Instant::now();
        let all = faces(&world);
        let took = start.elapsed();
        let ground: Vec<&Face> = all.iter().filter(|f| !f.ground.is_empty()).collect();
        let lit = world.terrain.iter().filter(|s| s.lightmap.is_some());
        let lit: usize = lit.map(|s| s.indices.len() / 3).sum();
        let found: usize = ground.iter().map(|f| f.triangles.len()).sum();
        eprintln!(
            "{map}: {} faces in {took:?}, {} of terrain with {found} of {lit} triangles",
            all.len(),
            ground.len()
        );
        assert!(found * 100 >= lit * 99, "{map}");

        let props = Props::new(&world, &vfs);
        let (lights, sky) = lights::all(&world, world.entities.len());
        let gather = Gather {
            scene: Scene::new(&world, (&Shape::of(&world), &props), &[]),
            slots: &[],
            lights,
            switched: Vec::new(),
            sky,
            looks: super::super::looks(),
        };
        let texels: Vec<(usize, usize)> = (0..ground.len())
            .flat_map(|f| (0..ground[f].texels.0 * ground[f].texels.1).map(move |n| (f, n)))
            .step_by(997)
            .collect();
        let ratios = super::super::in_parallel(&texels, |&(f, n)| {
            let (face, (_, normals)) = (ground[f], ground[f].middle(n));
            let points = gather.open(|by| face.point(n, by));
            if points.is_empty() {
                return None;
            }
            let lit = gather.gather(&points, &normals);
            let ours = gather.finish(&lit, &normals, &[])[0].element_sum();
            let compiled = face.light(&world, n)[0].element_sum();
            (compiled > 0.1).then_some(ours / compiled)
        });
        let mut ratios: Vec<f32> = ratios.into_iter().flatten().collect();
        ratios.sort_by(f32::total_cmp);
        let part = |f: f32| ratios[(f * (ratios.len() - 1) as f32) as usize];
        eprintln!(
            "{map}: {} texels, ours over compiled: {:?}",
            ratios.len(),
            [0.1, 0.25, 0.5, 0.75, 0.9].map(part)
        );

        assert!((0.94..1.06).contains(&part(0.5)), "{map}: {}", part(0.5));
        assert!(part(0.25) > 0.95 && part(0.75) < 1.05, "{map}");
    }
}
