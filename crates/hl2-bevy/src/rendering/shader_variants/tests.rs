use super::*;

fn id(index: u64) -> AssetId<Shader> {
    AssetIndex::from_bits(index).into()
}

fn sources() -> HashMap<AssetId<Shader>, Shader> {
    let shader = Shader::from_wesl(
        "@if(RED) const SHADE = 1.0;\n@if(!RED) const SHADE = 0.25;\n\
         @fragment fn fragment() -> @location(0) vec4<f32> { return vec4<f32>(SHADE * f32(constants::SIZE)); }",
        "shaders/test.wesl",
    );
    [(id(7), shader)].into()
}

fn variant(red: bool, size: i32) -> Variant {
    let defs = vec![
        ShaderDefVal::Bool("RED".into(), red),
        ShaderDefVal::Int("SIZE".into(), size),
    ];
    Variant {
        name: AssetId::Uuid {
            uuid: variant_name(AssetIndex::from_bits(7), &defs),
        },
        source: id(7),
        defs,
    }
}

#[test]
fn a_variant_name_leads_back_to_its_shader_only_with_its_own_definitions() {
    let red = variant(true, 1);
    assert_eq!(variant_source(red.name, &red.defs), Some(id(7)));
    let other = variant(false, 1);
    assert_ne!(red.name, other.name);
    assert_eq!(variant_source(red.name, &other.defs), None);
    // The names Bevy itself gives shaders are left alone.
    assert_eq!(variant_source(id(7), &red.defs), None);
}

#[test]
fn every_stage_is_named_after_its_final_definitions() {
    let shader = Handle::Uuid(Uuid::from_u128(5), Default::default());
    let mut descriptor = RenderPipelineDescriptor::default();
    descriptor.vertex.shader = shader.clone();
    tag_stages(&mut descriptor);
    assert_eq!(descriptor.vertex.shader, shader, "no asset index to name");
    let mut assets = Assets::<Shader>::default();
    let strong = assets.add(Shader::from_wgsl("", "a"));
    descriptor.vertex.shader = strong.clone();
    descriptor.vertex.shader_defs = vec!["RED".into()];
    tag_stages(&mut descriptor);
    let found: Vec<_> = variants(&PipelineDescriptor::RenderPipelineDescriptor(Box::new(
        descriptor,
    )))
    .collect();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].source, strong.id());
}

#[test]
fn threads_compose_each_variant_once_as_one_thread_does() {
    let wanted: Vec<_> = (0..12).map(|i| variant(i % 2 == 0, i)).collect();
    let sorted = |threads| {
        let mut all: Vec<_> = compose_all(&sources(), wanted.clone(), threads)
            .into_iter()
            .map(|(variant, text)| (variant.name, text.expect("composes")))
            .collect();
        all.sort();
        all
    };
    let alone = sorted(1);
    assert_eq!(alone.len(), wanted.len());
    assert_eq!(alone, sorted(4));
    let red = &alone.iter().find(|(name, _)| *name == wanted[2].name);
    let text = &red.expect("composed").1;
    assert!(text.contains("SIZE = 2") && text.contains("1.0"), "{text}");
    assert!(!text.contains("0.25") && !text.contains("@if"), "{text}");
}

#[test]
fn a_pipeline_waits_in_both_states_bevy_alternates_between() {
    let absent = CachedPipelineState::Err(ShaderCacheError::ShaderNotLoaded(id(7)));
    assert_eq!(missing(&absent), Some(id(7)));
    assert!(unfinished(&absent));
    assert!(unfinished(&CachedPipelineState::Queued));
    assert_eq!(missing(&CachedPipelineState::Queued), None);
    let refused = ShaderCacheError::CreateShaderModule("not WGSL".into());
    assert!(!unfinished(&CachedPipelineState::Err(refused)));
}
