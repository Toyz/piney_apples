// What both vertex stages share: the frame's size in its own pixels, and how
// many frame-buffer pixels make one of them each way.
struct Screen {
    size: vec2<f32>,
    scale: f32,
    pad: f32,
};
@group(1) @binding(0) var<uniform> screen: Screen;

// GS Z over 2^32, larger nearer.
const Z_UNIT: f32 = 1.0 / 4294967296.0;

// A homogeneous frame-buffer point (pixel = q.xy / q.w) to clip space, moved
// half a frame-buffer pixel right and down: the GS takes a pixel whose corner
// is inside, the GPU one whose centre is.
fn clip_xy(q: vec2<f32>, w: f32) -> vec2<f32> {
    let half = screen.size / 2.0;
    let p = (q + vec2<f32>(0.5 / screen.scale) * w) / half;
    return vec2<f32>(p.x - w, w - p.y);
}
