//! The timed visual effects of projectiles and bullet impacts.
use glam::Vec3;
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum EffectKind {
    GrenadeExplosion,
    BallImpact,
    BallExplosion,
    /// A ball whose bounces are used up: one small ring.
    BallFizzle,
    /// The crossbow bolt's glow sprite, turned on where it stuck and faded over 3 s.
    BoltGlow,
    /// g_pEffects->Sparks: where a bolt hit the world, and a scanner breaking up.
    Sparks,
    /// TE GaussExplosion: sparks along `normal`, where the tool that opens locks strikes.
    GaussSparks,
    /// The bug bait's SporeExplosion (env_sporeexplosion): emits for 5 s
    /// (bugbait_distract_time) toward `normal`, its last particles live 2 s more.
    SporeExplosion,
    /// PerformCustomEffects by surface: FX_DebrisFlecks on concrete and tile, then wood.
    Flecks,
    WoodFlecks,
    /// FX_DustImpact on dirt and sand.
    Dust,
    /// FX_MetalSpark on metal and vents (`normal` is the shot's reflection).
    MetalSpark,
    /// One puff of a damaged scanner's SmokeTrail (`normal` is the body's velocity).
    TrailSmoke,
    /// One puff of a damaged manhack's SmokeTrail (`normal` is the body's velocity).
    ManhackSmoke,
    /// One puff of a damaged APC's SmokeTrail (`normal` is its velocity and the puff's rise).
    CarSmoke,
    /// A manhack's Bump: ManhackSparks, FX_SparkFan's 35 sparks along `normal`.
    ManhackSparks,
    /// env_muzzleflash's Fire: FX_MuzzleEffect along `normal`, its scale in `magnitude`.
    MapMuzzleFlash,
    /// env_dustpuff's SpawnDust: FX_Dust along `normal`, size in `radius`, speed in `magnitude`,
    /// with the light at the dust.
    DustPuff([u8; 3]),
    /// C_RotorWashEmitter's ring of dust on the ground under a rotor, as strong as `magnitude`.
    RotorDust,
    /// env_ar2explosion's Explode.
    Ar2Dust(DustMaterial),
}
/// The materials env_ar2explosion draws its dust with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum DustMaterial {
    NoiseSphere,
    SmokeGrenade,
    CombineMuzzle,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Effect {
    pub id: u64,
    pub magnitude: f32,
    pub kind: EffectKind,
    pub position: Vec3,
    pub normal: Vec3,
    pub at: f64,
    pub radius: f32,
}
impl Effect {
    pub fn duration(&self) -> f64 {
        match self.kind {
            EffectKind::BallImpact => 4.,
            EffectKind::GrenadeExplosion => 3.,
            EffectKind::BallExplosion => 8.,
            EffectKind::BallFizzle => 0.25,
            EffectKind::BoltGlow => crate::weapon_crossbow::STUCK_GLOW_TIME,
            EffectKind::Sparks | EffectKind::GaussSparks | EffectKind::MetalSpark => 0.5,
            EffectKind::Flecks | EffectKind::WoodFlecks => 3.,
            EffectKind::Dust | EffectKind::DustPuff(_) | EffectKind::RotorDust => 1.,
            EffectKind::MapMuzzleFlash => 0.1,
            EffectKind::Ar2Dust(_) => 10.2,
            EffectKind::TrailSmoke => 2.,
            EffectKind::ManhackSmoke => 1.,
            EffectKind::CarSmoke => 5.,
            EffectKind::ManhackSparks => f64::from(crate::explosion_particles::SPARK_FAN_LIFE),
            EffectKind::SporeExplosion => f64::from(crate::weapon_bugbait::DISTRACT_TIME) + 2.,
        }
    }
}
