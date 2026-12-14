// The floor: a square under the body with a 10 cm grid, a 50 cm grid, a
// soft shadow under the centre of mass, fading into the background.

struct Globals {
    view_proj: mat4x4<f32>,
    eye: vec4<f32>,
    key: vec4<f32>,
    fill: vec4<f32>,
    rim: vec4<f32>,
    skin: vec4<f32>,
    effort_light: vec4<f32>,
    effort_full: vec4<f32>,
    muscle_tone: vec4<f32>,
    flags: vec4<u32>,
    picked: array<vec4<u32>, 2>,
};

struct Floor {
    // x, z: centre; y: height; w: half side
    centre: vec4<f32>,
    // x, z: shadow centre; y: radius; w: strength
    shadow: vec4<f32>,
    // rgb: background (linear)
    background: vec4<f32>,
    // rgb: the floor, its 10 cm and 50 cm grid lines
    base: vec4<f32>,
    minor: vec4<f32>,
    major: vec4<f32>,
};

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var<uniform> floor: Floor;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VsOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(1.0, -1.0),
    );
    let c = corners[i] * floor.centre.w + floor.centre.xz;
    var out: VsOut;
    out.clip = globals.view_proj * vec4<f32>(c.x, floor.centre.y, c.y, 1.0);
    out.world = c;
    return out;
}

// 1 on a grid line of `step` metres, `width` wide, 0 elsewhere; no derivatives
// (WebGL2 and lavapipe alike), so the lines are a little soft far away.
fn grid(p: vec2<f32>, step: f32, width: f32) -> f32 {
    let d = abs(fract(p / step + 0.5) - 0.5) * step;
    return 1.0 - smoothstep(0.0, width, min(d.x, d.y));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    var c = floor.base.rgb;
    c = mix(c, floor.minor.rgb, grid(in.world, 0.1, 0.004));
    c = mix(c, floor.major.rgb, grid(in.world, 0.5, 0.006));
    let s = length(in.world - floor.shadow.xz) / max(floor.shadow.y, 0.01);
    c = c * (1.0 - floor.shadow.w * (1.0 - smoothstep(0.0, 1.0, s)));
    let r = length(in.world - floor.centre.xz) / floor.centre.w;
    c = mix(c, floor.background.rgb, smoothstep(0.55, 1.0, r));
    if globals.flags.x == 1u {
        c = pow(c, vec3<f32>(1.0 / 2.2));
    }
    return vec4<f32>(c, 1.0);
}
