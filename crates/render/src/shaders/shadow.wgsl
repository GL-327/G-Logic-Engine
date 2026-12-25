struct VertexIn {
    @location(0) position: vec3f,
    @location(6) m0: vec4f,
    @location(7) m1: vec4f,
    @location(8) m2: vec4f,
    @location(9) m3: vec4f,
    @location(11) anatomy: vec4f,
    @location(13) hangs: vec3u,
    @location(14) weights: vec2f,
};

@vertex
fn vs_main(in: VertexIn) -> @builtin(position) vec4f {
    let model = mat4x4f(in.m0, in.m1, in.m2, in.m3);
    var position = vec4f(in.position, 1.0);
    if in.anatomy.z > 0.5 {
        position = skinned(u32(in.anatomy.z) - 1u, in.hangs, in.weights, position);
    }
    // w: which of the five shadow maps this one's drawn into
    return globals.light_view_proj[u32(in.anatomy.w)] * model * position;
}
