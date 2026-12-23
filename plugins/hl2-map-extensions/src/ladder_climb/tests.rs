use super::*;
use glam::{Mat4, Quat, Vec3};
use modkit_core::animation::{Bone, Pose};

fn bone(name: &str, at: f32) -> Bone {
    Bone {
        name: name.to_owned(),
        parent: None,
        bind: Pose {
            position: Vec3::X * at,
            rotation: Quat::IDENTITY,
        },
        inverse_bind: Mat4::IDENTITY,
    }
}

#[test]
fn a_borrowed_clip_turns_the_bones_and_keeps_their_lengths() {
    let names = ["Bip01_Pelvis", "Bip01_L_Hand", "Bip01_R_Hand"];
    let from: Vec<Bone> = names.iter().map(|n| bone(n, 1.)).collect();
    let mut to: Vec<Bone> = names.iter().rev().map(|n| bone(n, 2.)).collect();
    to.push(bone("coat", 3.));
    let turn = Quat::from_rotation_z(1.);
    let theirs = Pose {
        position: Vec3::Y * 9.,
        rotation: turn,
    };
    let clip = Clip {
        events: Vec::new(),
        fps: 30.,
        looping: true,
        frames: vec![vec![theirs.clone(); 3]],
        layer: ClipLayer::default(),
    };
    let own = retargeted(&clip, &from, &to, Vec3::X * CLIMBER).expect("a person");
    let frame = &own.frames[0];
    // The hands keep their own places, the hips take the clip's, the coat stays as bound.
    assert_eq!(frame[0].position, Vec3::X * 2.);
    assert_eq!(frame[0].rotation, turn);
    assert_eq!(frame[2].position, Vec3::new(CLIMBER, 9., 0.));
    assert_eq!(frame[3], to[3].bind);
    assert!(retargeted(&clip, &from, &to[3..], Vec3::X * CLIMBER).is_none());
}
