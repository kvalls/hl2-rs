// Shared single-buffer layout; field order matches SourceMaterial uniform(0).
struct ModelLighting {
    params: vec4<f32>,
    basis: mat4x4<f32>,
    ambient: array<vec4<f32>, 6>,
    position: array<vec4<f32>, 4>,
    color: array<vec4<f32>, 4>,
    direction: array<vec4<f32>, 4>,
    attenuation: array<vec4<f32>, 4>,
    spot: array<vec4<f32>, 4>,
}
struct ViewmodelLight {
    world_to_beam: mat4x4<f32>,
    origin_linear: vec4<f32>,
    limits: vec4<f32>,
}
struct SourceUniforms {
    tint: vec4<f32>,
    parameters: vec4<f32>,
    secondary_uv: mat3x3<f32>,
    lighting: ModelLighting,
    envmap_tint: vec4<f32>,
    envmap_contrast: vec4<f32>,
    envmap_saturation: vec4<f32>,
    self_illum: vec4<f32>,
    // Models: self-illum Fresnel scale, bias, exponent, brightness (w 0: none).
    // WorldVertexTransition: x 1 when aux_texture ($blendmodulatetexture) reshapes the blend.
    aux_params: vec4<f32>,
    viewmodel_flashlight: ViewmodelLight,
    // x = per-frame slot in material_rows (-1 none), y = 1 when the slot holds the tint colour.
    dynamic: vec4<f32>,
    detail_params: vec4<f32>,
    detail_tint: vec4<f32>,
    // xy = TextureScroll on $basetexturetransform, texture units a second.
    base_scroll: vec4<f32>,
    // $phong: x exponent constant (-1 = texture), y exponent factor, z boost,
    // w flags (1 exponent texture bound, 2 base-alpha spec mask, 4 fast-path extras).
    phong_spec: vec4<f32>,
    // Resolved $phongtint (negative x = albedo tint by exponent texture green).
    phong_tint: vec4<f32>,
    // Encoded $phongfresnelranges ((mid-min)*2, mid, (max-mid)*2).
    phong_fresnel: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> material: SourceUniforms;
