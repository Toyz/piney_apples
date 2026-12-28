// The GS's pixel stage: the texture function, the fog, the alpha test and
// the integer Z. Every vertex stage hands it a VOut; `Params` (pixel.rs)
// says what the bits of `params` are.
@group(0) @binding(0) var tex: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) colour: vec4<f32>,
    @location(2) @interpolate(flat) params: u32,
    @location(3) @interpolate(flat) fog: u32,
    // F times w. Over w again in the pixel it runs straight across the
    // screen, as the GS has it. `@interpolate(linear)` is to do that too, and
    // Mesa's CPU driver blackens triangles the screen's edge cuts with it.
    @location(4) fog_f: f32,
    @location(5) @interpolate(flat) region: u32,
};

struct FOut {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

// A triangle VU1 cuts at the view's near plane, w = 8, sent whole.
const NEAR_CUT: u32 = 1u << 25u;
// Not the GS's: `fog_f` is F by the pixel's own depth, the region word its
// least and its most, a byte each.
const EVEN_FOG: u32 = 1u << 30u;

@fragment
fn fs(i: VOut) -> FOut {
    var uv = i.uv;
    let dx = dpdx(i.uv);
    let dy = dpdy(i.uv);
    if ((i.params & (1u << 26u)) != 0u) {
        // Not the GS's: a picture in place of a texture it reads unfiltered,
        // read from the pixel's middle on, not its corner.
        uv = uv + 0.5 * (dx + dy);
    }
    if ((i.params & (1u << 27u)) != 0u) {
        // And only what the primitive shows of it, no neighbour in the
        // sheet: what a pixel covers, or a texel of the game's where that is
        // more, ends at the box of the region word, the first and the last
        // of the texture's 256ths both ways.
        let texel = f32(1u << ((i.params >> 28u) & 3u)) / vec2<f32>(textureDimensions(tex));
        let half = 0.5 * max(abs(dx) + abs(dy), texel);
        let box = unpack4x8unorm(i.region) * 255.0 + vec4<f32>(0.0, 0.0, 1.0, 1.0);
        let mid = (box.xy + box.zw) / 512.0;
        uv = clamp(uv, min(box.xy / 256.0 + half, mid), max(box.zw / 256.0 - half, mid));
    }
    var t = textureSample(tex, samp, uv);
    // The position's w here is 1 / w.
    if ((i.params & NEAR_CUT) != 0u && i.pos.w > 0.125) {
        discard;
    }
    if ((i.params & (1u << 21u)) != 0u) {
        // REGION_REPEAT: the texel (u & MINU) | MAXU, (v & MINV) | MAXV.
        let dims = vec2<u32>(textureDimensions(tex));
        let m = i.region & 0xffffu;
        let f = i.region >> 16u;
        let tc = vec2<u32>(floor(i.uv * vec2<f32>(dims)));
        let tr = min((tc & vec2<u32>(m)) | vec2<u32>(f), dims - vec2<u32>(1u));
        t = textureLoad(tex, vec2<i32>(tr), 0);
    }
    if ((i.params & (1u << 23u)) != 0u) {
        // A point-sampled copy of the frame at a smaller size (width,
        // height in the region word): each of its texels is the frame's
        // pixel at that texel's centre, read with the draw's own filter
        // (bit 24: nearest).
        let n = vec2<f32>(f32(i.region & 0xffffu), f32(i.region >> 16u));
        let dims = vec2<f32>(textureDimensions(tex));
        let hi = n - vec2<f32>(1.0);
        let px = dims - vec2<f32>(1.0);
        if ((i.params & (1u << 24u)) != 0u) {
            let c = clamp(floor(i.uv * n), vec2<f32>(0.0), hi);
            t = textureLoad(tex, vec2<i32>(min(floor((c + 0.5) / n * dims), px)), 0);
        } else {
            let q = i.uv * n - vec2<f32>(0.5);
            let b = floor(q);
            let w = q - b;
            let c00 = clamp(b, vec2<f32>(0.0), hi);
            let c11 = clamp(b + vec2<f32>(1.0), vec2<f32>(0.0), hi);
            let t00 = textureLoad(tex, vec2<i32>(min(floor((c00 + 0.5) / n * dims), px)), 0);
            let t10 = textureLoad(tex, vec2<i32>(min(floor((vec2<f32>(c11.x, c00.y) + 0.5) / n * dims), px)), 0);
            let t01 = textureLoad(tex, vec2<i32>(min(floor((vec2<f32>(c00.x, c11.y) + 0.5) / n * dims), px)), 0);
            let t11 = textureLoad(tex, vec2<i32>(min(floor((c11 + 0.5) / n * dims), px)), 0);
            t = mix(mix(t00, t10, w.x), mix(t01, t11, w.x), w.y);
        }
    }
    if ((i.params & (1u << 22u)) != 0u) {
        // A copy of the frame at a smaller size (width, height in the
        // region word), read bilinearly: each of the four texels is itself
        // the frame read bilinearly at that texel's centre.
        let n = vec2<f32>(f32(i.region & 0xffffu), f32(i.region >> 16u));
        let q = i.uv * n - vec2<f32>(0.5);
        let b = floor(q);
        let w = q - b;
        let hi = n - vec2<f32>(1.0);
        let t00 = textureSampleLevel(tex, samp, (clamp(b, vec2<f32>(0.0), hi) + 0.5) / n, 0.0);
        let t10 = textureSampleLevel(tex, samp, (clamp(b + vec2<f32>(1.0, 0.0), vec2<f32>(0.0), hi) + 0.5) / n, 0.0);
        let t01 = textureSampleLevel(tex, samp, (clamp(b + vec2<f32>(0.0, 1.0), vec2<f32>(0.0), hi) + 0.5) / n, 0.0);
        let t11 = textureSampleLevel(tex, samp, (clamp(b + vec2<f32>(1.0), vec2<f32>(0.0), hi) + 0.5) / n, 0.0);
        t = mix(mix(t00, t10, w.x), mix(t01, t11, w.x), w.y);
    }
    let p = i.params;
    let vc = i.colour;
    // The GS interpolates the vertex alpha as an integer, so a constant
    // stays exact; the interpolated float can land a hair below it, which
    // on an alpha test's threshold (a model fading in writes Z where it
    // passes) dithers what passes.
    let va = floor(vc.a + 1.0 / 32.0);
    // Untextured: the vertex colour is the pixel.
    var rgb = vc.rgb / 255.0;
    var a = va;
    if ((p & 8u) != 0u) {
        // The texel's alpha in GS units: textures are stored with 0x80
        // scaled to 255.
        let ta = select(t.a * 127.5, 128.0, t.a >= 1.0);
        let tcc = (p & 4u) != 0u;
        let func = p & 3u;
        if (func == 1u) {
            // DECAL
            rgb = t.rgb;
            if (tcc) { a = ta; }
        } else {
            // MODULATE, HIGHLIGHT, HIGHLIGHT2
            rgb = t.rgb * vc.rgb / 128.0;
            if (func >= 2u) { rgb = rgb + vec3<f32>(vc.a / 255.0); }
            if (tcc) {
                if (func == 0u) { a = ta * va / 128.0; }
                else if (func == 2u) { a = ta + va; }
                else { a = ta; }
            }
        }
    }
    rgb = clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    if ((p & (1u << 18u)) != 0u) {
        // The fog stage: (Cs * F + FOGCOL * (0xff - F)) >> 8.
        // Bit 20: each vertex's F, interpolated as the GS does; a constant one
        // stays exact, as the alpha does.
        var across = floor(i.fog_f * i.pos.w + 1.0 / 32.0);
        if ((p & EVEN_FOG) != 0u) {
            across = clamp(floor(i.fog_f + 1.0 / 32.0), f32(i.region & 255u), f32((i.region >> 8u) & 255u));
        }
        let f = select(f32((i.fog >> 24u) & 255u), across, (p & (1u << 20u)) != 0u);
        let fc = vec3<f32>(f32(i.fog & 255u), f32((i.fog >> 8u) & 255u), f32((i.fog >> 16u) & 255u)) / 255.0;
        rgb = (rgb * f + fc * (255.0 - f)) / 256.0;
    }
    if ((p & 16u) != 0u) {
        let method = (p >> 5u) & 7u;
        let r = f32((p >> 8u) & 255u);
        let ai = floor(min(a, 255.0));
        var ok = true;
        switch method {
            case 0u: { ok = false; }
            case 1u: { ok = true; }
            case 2u: { ok = ai < r; }
            case 3u: { ok = ai <= r; }
            case 4u: { ok = ai == r; }
            case 5u: { ok = ai >= r; }
            case 6u: { ok = ai > r; }
            default: { ok = ai != r; }
        }
        let fail = (p >> 16u) & 3u;
        if (!ok && (fail == 0u || fail == 2u)) {
            discard;
        }
        // The second pass of an FB_ONLY draw: the failing pixels only.
        if (ok && (p & (1u << 19u)) != 0u) {
            discard;
        }
    }
    // Alpha leaves as As / 0x80: the blend's C factor, and what the frame
    // buffer keeps as Ad.
    var o: FOut;
    o.colour = vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), clamp(a / 128.0, 0.0, 1.0));
    // The GS keeps Z as an integer: surfaces less than a unit apart tie,
    // and the test (GEQUAL) lets the later one through. Depth is z / 2^32,
    // exact in a float for every Z below 2^24.
    o.depth = floor(i.pos.z * 4294967296.0) / 4294967296.0;
    return o;
}
