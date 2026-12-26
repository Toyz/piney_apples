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
    // S and T, 256 a texture.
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
    // Pieces a side of its triangles is drawn in; 1 is the triangle itself.
    pieces: u32,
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
// On a corner: its side to the next one may bend.
const BENDS: u32 = 0x80000000u;

// The GS's primitive space, and the view's w range (convert.rs).
const PRIM_SPACE: f32 = 4096.0;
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

fn texel(v: Vertex) -> vec2<f32> {
    return vec2<f32>(f32(v.st & 0xffffu), f32(v.st >> 16u));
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

// A node's matrix to the frame buffer, or into the object's space (a lit
// body's only). A node the draw does not carry is the object itself.
fn node(m: Mesh, slot: u32, in_object: bool) -> mat4x4<f32> {
    if (in_object) {
        return matrices[m.matrices + 1u + m.nodes + min(slot, m.nodes)];
    }
    return matrices[m.matrices + select(0u, 1u + slot, slot < m.nodes)];
}

fn bone(m: Mesh, slot: u32) -> mat3x3<f32> {
    let b = node(m, slot, true);
    return mat3x3<f32>(b[0].xyz, b[1].xyz, b[2].xyz);
}

// The vertex by its nodes.
fn posed(m: Mesh, v: Vertex, in_object: bool) -> vec4<f32> {
    if ((m.flags & SKIN) == 0u) {
        let slot = select(m.nodes, m.slot, (m.flags & BONE) != 0u);
        return node(m, slot, in_object) * vec4<f32>(v.x, v.y, v.z, 1.0);
    }
    // A skin's vertex says where its influences are.
    var q = vec4<f32>(0.0);
    let first = m.first_influence + v.normal;
    for (var k = 0u; k < v.rgba; k++) {
        let e = influences[first + k];
        let w = f32(e.slot_weight >> 16u) / 256.0;
        q += w * (node(m, e.slot_weight & 0xffffu, in_object) * vec4<f32>(e.x, e.y, e.z, 1.0));
    }
    return q;
}

// On the frame buffer, homogeneous.
fn place(q: vec4<f32>) -> vec4<f32> {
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

fn inside(m: Mesh, q: vec4<f32>) -> bool {
    let p = q.xy / q.w + vec2<f32>(PRIM_SPACE / 2.0) - screen.size / 2.0;
    let in_space = all(p >= vec2<f32>(0.0)) && all(p < vec2<f32>(PRIM_SPACE));
    if ((m.flags & REJECT_OUTSIDE) != 0u) {
        return q.w > 0.0 && in_space;
    }
    return q.w > NEAR_W && q.w < FAR_W && in_space;
}

fn lit(object: Object, normal: vec3<f32>) -> vec3<f32> {
    var c = object.ambient.xyz;
    for (var l = 0u; l < 3u; l++) {
        c += object.colours[l].xyz * 0.5 * max(dot(object.dirs[l].xyz, normal), 0.0);
    }
    return min(c * 128.0, vec3<f32>(128.0));
}

// Rounder characters: a triangle of a lit body bent into a cubic patch by the
// normals at its corners (Vlachos and others, "Curved PN Triangles", 2001).

// A corner in the object's space.
struct Corner {
    at: vec3<f32>,
    normal: vec3<f32>,
};

// How far a side may leave its chord at an end, as a slope: a normal far off
// its triangle's own is there for the light, not the shape.
const MOST_SLOPE: f32 = 0.5;

// The side's control point next to `a`, a third of the way to `b`.
fn control(a: Corner, b: Corner, bends: bool) -> vec3<f32> {
    let d = b.at - a.at;
    if (!bends) {
        return a.at + d / 3.0;
    }
    let most = MOST_SLOPE * length(d);
    return a.at + (d - clamp(dot(d, a.normal), -most, most) * a.normal) / 3.0;
}

fn before(a: vec3<f32>, b: vec3<f32>) -> bool {
    if (a.x != b.x) {
        return a.x < b.x;
    }
    if (a.y != b.y) {
        return a.y < b.y;
    }
    return a.z < b.z;
}

// The point `n` of `count` along a side from `a` to `b`, worked out from the
// same end whichever triangle asks, so that both get the same one to the bit,
// and the ends themselves are the corners.
fn along(a: Corner, b: Corner, bends: bool, n: u32, count: u32) -> vec3<f32> {
    var start = a;
    var end = b;
    var t = f32(n) / f32(count);
    if (before(b.at, a.at)) {
        start = b;
        end = a;
        t = f32(count - n) / f32(count);
    }
    let s = 1.0 - t;
    if (!bends) {
        return s * start.at + t * end.at;
    }
    return s * s * s * start.at + 3.0 * s * s * t * control(start, end, true)
        + 3.0 * s * t * t * control(end, start, true) + t * t * t * end.at;
}

// The patch at `n` of `count` parts from each corner.
fn patch_at(c: array<Corner, 3>, bends: vec3<bool>, n: vec3<u32>, count: u32) -> vec3<f32> {
    if (n.z == 0u) {
        return along(c[0], c[1], bends.x, n.y, count);
    }
    if (n.x == 0u) {
        return along(c[1], c[2], bends.y, n.z, count);
    }
    if (n.y == 0u) {
        return along(c[2], c[0], bends.z, n.x, count);
    }
    let c01 = control(c[0], c[1], bends.x);
    let c10 = control(c[1], c[0], bends.x);
    let c12 = control(c[1], c[2], bends.y);
    let c21 = control(c[2], c[1], bends.y);
    let c20 = control(c[2], c[0], bends.z);
    let c02 = control(c[0], c[2], bends.z);
    let sides = (c01 + c10 + c12 + c21 + c20 + c02) / 6.0;
    let middle = sides + (sides - (c[0].at + c[1].at + c[2].at) / 3.0) / 2.0;
    let w = vec3<f32>(n) / f32(count);
    let q = w * w;
    return q.x * w.x * c[0].at + q.y * w.y * c[1].at + q.z * w.z * c[2].at
        + 3.0 * (q.x * w.y * c01 + q.y * w.x * c10 + q.y * w.z * c12 + q.z * w.y * c21 + q.z * w.x * c20 + q.x * w.z * c02)
        + 6.0 * w.x * w.y * w.z * middle;
}

// Corner `k` of the triangle's piece `t`, in parts from each of its corners:
// row r of the pieces, from the first corner, has 2r + 1.
fn piece(t: u32, k: u32, count: u32) -> vec3<u32> {
    let row = u32(sqrt(f32(t) + 0.5));
    let j = t - row * row;
    var down = row;
    var over = j / 2u;
    if (j % 2u == 0u) {
        down += min(k, 1u);
        over += k / 2u;
    } else {
        down += k % 2u;
        over += (k + 1u) / 2u;
    }
    return vec3<u32>(count - down, down - over, over);
}

@vertex
fn vs(@builtin(vertex_index) i: u32, @builtin(instance_index) n: u32) -> VOut {
    let m = meshes[n];
    let pieces = m.pieces * m.pieces;
    let t = i / 3u;
    let k = i % 3u;
    let first = m.first_corner + t / pieces * 3u;
    let sent = vec3<u32>(corners[first], corners[first + 1u], corners[first + 2u]);
    let ids = sent & vec3<u32>(~BENDS);
    var sources = array<Vertex, 3>(vertex(m, ids.x), vertex(m, ids.y), vertex(m, ids.z));
    let round = m.pieces > 1u;
    var body: array<Corner, 3>;
    var qs: array<vec4<f32>, 3>;
    for (var c = 0u; c < 3u; c++) {
        if (round) {
            body[c] = Corner(posed(m, sources[c], true).xyz, facing(m, sources[c]));
            qs[c] = place(matrices[m.matrices] * vec4<f32>(body[c].at, 1.0));
        } else {
            qs[c] = place(posed(m, sources[c], false));
        }
    }
    var o: VOut;
    let whole = inside(m, qs[0]) && inside(m, qs[1]) && inside(m, qs[2]);
    if (!whole) {
        // The lit and skinned programs drop a triangle not wholly inside. The
        // unlit one cuts it at NEAR_W when its last strip vertex is nearer
        // than div_z, which the pixel stage does, and drops it otherwise.
        let last = max(ids.x, max(ids.y, ids.z));
        let last_w = select(select(qs[2].w, qs[1].w, ids.y == last), qs[0].w, ids.x == last);
        // A bent one is cut as it was, by its first piece.
        if ((m.flags & REJECT_OUTSIDE) != 0u || last_w >= m.div_z || t % pieces != 0u) {
            o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
            return o;
        }
    }
    var q = qs[k];
    var st = vec2<f32>(0.0);
    var normal = vec3<f32>(0.0);
    if (round && whole) {
        let share = piece(t % pieces, k, m.pieces);
        let at = patch_at(body, (sent & vec3<u32>(BENDS)) != vec3<u32>(0u), share, m.pieces);
        let w = vec3<f32>(share) / f32(m.pieces);
        // As deep as its place on the flat triangle: an arm that swells does
        // not come through the sleeve over it.
        let bent = matrices[m.matrices] * vec4<f32>(at, 1.0);
        q = w.x * qs[0] + w.y * qs[1] + w.z * qs[2];
        // Right at the camera a bent one may come behind it.
        q = vec4<f32>(bent.xy * (q.w / max(bent.w, q.w / 2.0)), q.zw);
        for (var c = 0u; c < 3u; c++) {
            st += w[c] * texel(sources[c]);
            normal += w[c] * body[c].normal;
        }
        normal = unit(normal);
    } else {
        st = texel(sources[k]);
        if (round) {
            normal = body[k].normal;
        } else if ((m.flags & LIT) != 0u) {
            normal = facing(m, sources[k]);
        }
    }
    let object = objects[m.object];
    let z = q.z * Z_UNIT;
    o.pos = vec4<f32>(clip_xy(q.xy, q.w), select(z, clamp(z, 0.0, q.w), whole), q.w);
    o.uv = st / 256.0 + m.uv_row;
    if ((m.flags & LIT) != 0u) {
        o.colour = vec4<f32>(lit(object, normal), trunc(128.0 * m.alpha));
    } else if ((m.flags & COLOURED) != 0u) {
        let c = floor(unpack4x8unorm(sources[k].rgba) * 255.0 + 0.5);
        o.colour = vec4<f32>(c.rgb, trunc(c.a * m.alpha));
    } else {
        o.colour = vec4<f32>(128.0, 128.0, 128.0, trunc(128.0 * m.alpha));
    }
    o.params = select(m.params | NEAR_CUT, m.params, whole);
    o.fog = m.fog;
    let f = object.depth_fog;
    o.fog_f = trunc(clamp(clamp(f.y + f.x * q.w, f.z, f.w), 0.0, 255.0));
    o.region = m.region;
    return o;
}
