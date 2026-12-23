// A GS primitive's vertices as the EE sends them, read by index: a sprite's
// corners, a strip's or a fan's triangles.
struct Vertex {
    x: f32,
    y: f32,
    z: u32,
    u: f32,
    v: f32,
    rgba: u32,
};
struct Prim {
    first: u32,
    // PRIM.PRIM: 0 sprite, 1 triangles, 2 strip, 3 fan.
    kind: u32,
    gouraud: u32,
    params: u32,
    fog: u32,
    region: u32,
    tex_size: vec2<f32>,
};
@group(1) @binding(1) var<storage, read> vertices: array<Vertex>;
@group(1) @binding(2) var<storage, read> prims: array<Prim>;

// Keeps a texel coordinate on a boundary in the texel the GS picks.
const TEXEL_BIAS: f32 = 1.0 / 512.0;

fn colour(rgba: u32) -> vec4<f32> {
    return floor(unpack4x8unorm(rgba) * 255.0 + 0.5);
}

@vertex
fn vs(@builtin(vertex_index) i: u32, @builtin(instance_index) n: u32) -> VOut {
    let p = prims[n];
    var v: Vertex;
    var c: vec4<f32>;
    if (p.kind == 0u) {
        // Two vertices a sprite: the corners top left, top right, bottom
        // left, top right, bottom right, bottom left. It takes the second
        // vertex's colour and Z.
        let a = vertices[p.first + i / 6u * 2u];
        v = vertices[p.first + i / 6u * 2u + 1u];
        c = colour(v.rgba);
        let corner = i % 6u;
        if (corner == 0u || corner == 2u || corner == 5u) {
            v.x = a.x;
            v.u = a.u;
        }
        if (corner == 0u || corner == 1u || corner == 3u) {
            v.y = a.y;
            v.v = a.v;
        }
    } else {
        let t = i / 3u;
        let k = i % 3u;
        // The vertex, and the one that completes the triangle, whose colour
        // fills it when it is flat.
        var at = i;
        var last = t * 3u + 2u;
        if (p.kind == 2u) {
            at = t + k;
            last = t + 2u;
        } else if (p.kind == 3u) {
            at = select(t + k, 0u, k == 0u);
            last = t + 2u;
        }
        v = vertices[p.first + at];
        c = colour(select(vertices[p.first + last].rgba, v.rgba, p.gouraud != 0u));
    }
    var o: VOut;
    o.pos = vec4<f32>(clip_xy(vec2<f32>(v.x, v.y), 1.0), f32(v.z) * Z_UNIT, 1.0);
    o.uv = (vec2<f32>(v.u, v.v) + vec2<f32>(TEXEL_BIAS)) / p.tex_size;
    o.colour = c;
    o.params = p.params;
    o.fog = p.fog;
    o.fog_f = 0.0;
    o.region = p.region;
    return o;
}
