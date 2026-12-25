// Catches WGSL mistakes without needing a GPU or a window.

const COMMON: &str = include_str!("../src/shaders/common.wgsl");

fn validate(name: &str, source: &str) {
    let source = format!("{COMMON}\n{source}");
    let module = naga::front::wgsl::parse_str(&source).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&source)));
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
        .validate(&module)
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
}

#[test]
fn shaders_compile() {
    validate("shadow", include_str!("../src/shaders/shadow.wgsl"));
    validate("ao", include_str!("../src/shaders/ao.wgsl"));
    validate("gbuffer", concat!(include_str!("../src/shaders/gbuffer.wgsl"), include_str!("../src/shaders/clothes.wgsl")));
    validate("decal", include_str!("../src/shaders/decal.wgsl"));
    validate("lighting", include_str!("../src/shaders/lighting.wgsl"));
    validate("particle", include_str!("../src/shaders/particle.wgsl"));
    validate("post", include_str!("../src/shaders/post.wgsl"));
    validate("fxaa", include_str!("../src/shaders/fxaa.wgsl"));
    validate("glass", include_str!("../src/shaders/glass.wgsl"));
    validate("ui", include_str!("../src/shaders/ui.wgsl"));
}
