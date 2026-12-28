// A vertex worked out on the CPU (`convert::GVertex`), passed on as it is.
struct VIn {
    @location(0) clip: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) colour: vec4<f32>,
    @location(3) params: u32,
    @location(4) fog: u32,
    @location(5) fog_f: f32,
    @location(6) region: u32,
};

@vertex
fn vs(v: VIn) -> VOut {
    var o: VOut;
    o.pos = v.clip;
    o.uv = v.uv;
    o.colour = v.colour;
    o.params = v.params;
    o.fog = v.fog;
    o.fog_f = select(v.fog_f * o.pos.w, v.fog_f, (v.params & EVEN_FOG) != 0u);
    o.region = v.region;
    return o;
}
