// VU1's model programs over a mesh kept on the GPU (docs/engine/render.md,
// piney-render-classic's `convert::mmat`): the vertex by its matrices, the
// lights, the fog by depth, and the triangles VU1 drops or cuts.
struct Vertex {
    x: f32,
    y: f32,
    z: f32,
    // Signed bytes, 64 = 1.
    normal: u32,
    rgba: u32,
    // S and T, 256 a texture; FINE, signed and 8192.
    st: u32,
};
// One of a skin vertex's bones: the vertex and its normal in the bone's space.
struct Influence {
    x: f32,
    y: f32,
    z: f32,
    normal: u32,
    // The node's slot in bits 0-15, the weight in 16-31, 256 = 1.
    slot_weight: u32,
};
// A model's draw: its lights and its fog.
struct Object {
    dirs: array<vec4<f32>, 3>,
    colours: array<vec4<f32>, 3>,
    ambient: vec4<f32>,
    // a, b, min, max.
    depth_fog: vec4<f32>,
};
struct Mesh {
    first_corner: u32,
    first_vertex: u32,
    first_influence: u32,
    // Where the object's matrices begin: to the screen, then its nodes', then
    // the nodes' turning normals into the object's space.
    matrices: u32,
    nodes: u32,
    slot: u32,
    object: u32,
    flags: u32,
    params: u32,
    fog: u32,
    region: u32,
    alpha: f32,
    uv_row: vec2<f32>,
    div_z: f32,
    pad: f32,
};
@group(1) @binding(1) var<storage, read> corners: array<u32>;
@group(1) @binding(2) var<storage, read> kept: array<Vertex>;
@group(1) @binding(3) var<storage, read> written: array<Vertex>;
@group(1) @binding(4) var<storage, read> influences: array<Influence>;
@group(1) @binding(5) var<storage, read> matrices: array<mat4x4<f32>>;
@group(1) @binding(6) var<storage, read> objects: array<Object>;
@group(1) @binding(7) var<storage, read> meshes: array<Mesh>;

const BONE: u32 = 1u;
const SKIN: u32 = 2u;
const LIT: u32 = 4u;
const REJECT_OUTSIDE: u32 = 8u;
const COLOURED: u32 = 16u;
const WRITTEN: u32 = 32u;
const FINE: u32 = 64u;
const CUT: u32 = 128u;

// The GS's primitive space, the frame in the middle of it, and the view's w
// range (piney-render's near.rs).
const SPACE: f32 = 4095.0;
const MIDDLE: f32 = 2048.0;
const NEAR_W: f32 = 8.0;
const FAR_W: f32 = 1048576.0;
// VU1's ftoi4 of z / w.
const MODEL_Z_SCALE: f32 = 16.0;

fn vertex(m: Mesh, i: u32) -> Vertex {
    if ((m.flags & WRITTEN) != 0u) {
        return written[m.first_vertex + i];
    }
    return kept[m.first_vertex + i];
}

fn signed_normal(n: u32) -> vec3<f32> {
    return vec3<f32>(vec3<i32>(i32(n << 24u) >> 24u, i32(n << 16u) >> 24u, i32(n << 8u) >> 24u)) / 64.0;
}

fn unit(n: vec3<f32>) -> vec3<f32> {
    let l = length(n);
    if (l > 0.0) {
        return n / l;
    }
    return vec3<f32>(0.0);
}

// A node the draw does not carry is the object itself.
fn node(m: Mesh, slot: u32) -> mat4x4<f32> {
    return matrices[m.matrices + select(0u, 1u + slot, slot < m.nodes)];
}

fn bone(m: Mesh, slot: u32) -> mat3x3<f32> {
    let b = matrices[m.matrices + 1u + m.nodes + select(m.nodes, slot, slot < m.nodes)];
    return mat3x3<f32>(b[0].xyz, b[1].xyz, b[2].xyz);
}

// The vertex on the frame buffer, homogeneous.
fn place(m: Mesh, v: Vertex) -> vec4<f32> {
    var q = vec4<f32>(0.0);
    if ((m.flags & SKIN) != 0u) {
        // A skin's vertex says where its influences are.
        let first = m.first_influence + v.normal;
        for (var k = 0u; k < v.rgba; k++) {
            let e = influences[first + k];
            let w = f32(e.slot_weight >> 16u) / 256.0;
            q += w * (node(m, e.slot_weight & 0xffffu) * vec4<f32>(e.x, e.y, e.z, 1.0));
        }
    } else {
        let slot = select(m.nodes, m.slot, (m.flags & BONE) != 0u);
        q = node(m, slot) * vec4<f32>(v.x, v.y, v.z, 1.0);
    }
    return vec4<f32>(q.xy, q.z * MODEL_Z_SCALE, q.w);
}

fn facing(m: Mesh, v: Vertex) -> vec3<f32> {
    if ((m.flags & SKIN) != 0u) {
        var n = vec3<f32>(0.0);
        let first = m.first_influence + v.normal;
        for (var k = 0u; k < v.rgba; k++) {
            let e = influences[first + k];
            n += f32(e.slot_weight >> 16u) / 256.0 * (bone(m, e.slot_weight & 0xffffu) * signed_normal(e.normal));
        }
        return unit(n);
    }
    let n = signed_normal(v.normal);
    if ((m.flags & BONE) != 0u) {
        return unit(bone(m, m.slot) * n);
    }
    return n;
}

fn inside(q: vec4<f32>) -> bool {
    let p = q.xy / q.w + vec2<f32>(MIDDLE) - screen.size / 2.0;
    return q.w > NEAR_W && q.w < FAR_W && all(p > vec2<f32>(0.0)) && all(p < vec2<f32>(SPACE));
}

@vertex
fn vs(@builtin(vertex_index) i: u32, @builtin(instance_index) n: u32) -> VOut {
    let m = meshes[n];
    let first = m.first_corner + i / 3u * 3u;
    let ids = vec3<u32>(corners[first], corners[first + 1u], corners[first + 2u]);
    let k = i % 3u;
    var qs = array<vec4<f32>, 3>(
        place(m, vertex(m, ids.x)),
        place(m, vertex(m, ids.y)),
        place(m, vertex(m, ids.z)),
    );
    var o: VOut;
    let within = vec3<bool>(inside(qs[0]), inside(qs[1]), inside(qs[2]));
    let whole = all(within);
    if (!whole && (m.flags & CUT) == 0u) {
        // `Edge::fate`. What is not dropped the pixel stage cuts at NEAR_W.
        let last = max(ids.x, max(ids.y, ids.z));
        let last_w = select(select(qs[2].w, qs[1].w, ids.y == last), qs[0].w, ids.x == last);
        if ((m.flags & REJECT_OUTSIDE) != 0u || !any(within) || last_w >= m.div_z) {
            o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
            return o;
        }
    }
    let q = qs[k];
    let v = vertex(m, ids[k]);
    let object = objects[m.object];
    let z = q.z * Z_UNIT;
    o.pos = vec4<f32>(clip_xy(q.xy, q.w), select(z, clamp(z, 0.0, q.w), whole), q.w);
    o.uv = vec2<f32>(f32(v.st & 0xffffu), f32(v.st >> 16u)) / 256.0 + m.uv_row;
    if ((m.flags & FINE) != 0u) {
        o.uv = vec2<f32>(f32(i32(v.st << 16u) >> 16u), f32(i32(v.st) >> 16u)) / 8192.0 + m.uv_row;
    }
    if ((m.flags & LIT) != 0u) {
        let normal = facing(m, v);
        var c = object.ambient.xyz;
        for (var l = 0u; l < 3u; l++) {
            c += object.colours[l].xyz * 0.5 * max(dot(object.dirs[l].xyz, normal), 0.0);
        }
        var lit = min(c * 128.0, vec3<f32>(128.0));
        // Not the game's, which has one or the other: a mod's own.
        if ((m.flags & FINE) != 0u && (m.flags & COLOURED) != 0u) {
            lit *= floor(unpack4x8unorm(v.rgba).rgb * 255.0 + 0.5) / 128.0;
        }
        o.colour = vec4<f32>(lit, trunc(128.0 * m.alpha));
    } else if ((m.flags & COLOURED) != 0u) {
        let c = floor(unpack4x8unorm(v.rgba) * 255.0 + 0.5);
        o.colour = vec4<f32>(c.rgb, trunc(c.a * m.alpha));
    } else {
        o.colour = vec4<f32>(128.0, 128.0, 128.0, trunc(128.0 * m.alpha));
    }
    o.params = select(m.params | NEAR_CUT, m.params, whole);
    o.fog = m.fog;
    let f = object.depth_fog;
    o.fog_f = f.y + f.x * q.w;
    if ((m.params & EVEN_FOG) == 0u) {
        o.fog_f = trunc(clamp(clamp(o.fog_f, f.z, f.w), 0.0, 255.0)) * q.w;
    }
    o.region = m.region;
    return o;
}
