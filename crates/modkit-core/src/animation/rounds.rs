//! How long a sequence takes whose blended animations have different lengths.
use super::{Clip, PoseParameter};

impl Clip {
    /// Studio_Duration at these normalized pose parameters: the blended animations share one cycle,
    /// which goes at the mean of their rates.
    pub fn duration_at(&self, params: &[f32], table: &[PoseParameter]) -> f32 {
        let Some(grid) = &self.layer.blend else {
            return self.duration();
        };
        let (right, x) = grid.local(0, params, table);
        let (down, y) = grid.local(1, params, table);
        let mut rate = 0.;
        for (column, across) in [(x, 1. - right), (x + 1, right)] {
            for (row, along) in [(y, 1. - down), (y + 1, down)] {
                let frames = grid.anims.get(column + row * grid.groups[0]);
                let steps = frames.map_or(0, |frames| frames.len().saturating_sub(1));
                if across * along > 0. && steps > 0 {
                    rate += across * along * self.fps.max(1.) / steps as f32;
                }
            }
        }
        if rate > 0. {
            1. / rate
        } else {
            self.duration()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{BlendAxis, BlendGrid, ClipLayer};
    use super::*;

    /// combine_strider's walk: 3 seconds a round at 500 units, 1.3 at 200.
    #[test]
    fn animations_of_different_lengths_go_round_at_their_mean_rate() {
        let height = PoseParameter {
            name: "body_height".into(),
            start: 200.,
            end: 500.,
            looping: 0.,
        };
        let axis = BlendAxis {
            parameter: 0,
            start: 500.,
            end: 200.,
        };
        let clip = Clip {
            events: vec![],
            fps: 30.,
            looping: true,
            frames: vec![vec![]; 40],
            layer: ClipLayer {
                blend: Some(BlendGrid {
                    axes: [None, Some(axis)],
                    groups: [1, 2],
                    anims: vec![vec![vec![]; 91], vec![vec![]; 40]],
                    all_zeros: vec![false; 2],
                }),
                ..ClipLayer::default()
            },
        };
        let at = |units: f32| {
            let params = [height.normalize(units)];
            clip.duration_at(&params, std::slice::from_ref(&height))
        };
        assert!((at(500.) - 3.).abs() < 1e-4 && (at(200.) - 1.3).abs() < 1e-4);
        assert!((at(490.) - 2.875).abs() < 1e-3, "{}", at(490.));
    }
}
