// The equipment: lit like the body (the same lights carried by the
// camera), colours per vertex, metal with a sharper highlight.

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

@group(0) @binding(0) var<uniform> globals: Globals;

struct VsIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // rgb (linear), a: how much it shines
    @location(2) colour: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) world: vec3<f32>,
    @location(2) colour: vec4<f32>,
};

@vertex
fn vs_main(v: VsIn) -> VsOut {
    var out: VsOut;
    out.clip = globals.view_proj * vec4<f32>(v.position, 1.0);
    out.normal = v.normal;
    out.world = v.position;
    out.colour = v.colour;
    return out;
}

fn wrapped(d: f32, w: f32) -> f32 {
    return max((d + w) / (1.0 + w), 0.0);
}

@fragment
fn fs_main(in: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var n = normalize(in.normal);
    let v = normalize(globals.eye.xyz - in.world);
    if !front && dot(n, v) < 0.0 {
        n = -n;
    }
    let base = in.colour.rgb;
    let sky = mix(vec3<f32>(0.035, 0.030, 0.026), vec3<f32>(0.16, 0.17, 0.19), 0.5 + 0.5 * n.y);
    let key = wrapped(dot(n, globals.key.xyz), 0.15) * vec3<f32>(0.98, 0.93, 0.86);
    let fill = wrapped(dot(n, globals.fill.xyz), 0.4) * vec3<f32>(0.15, 0.17, 0.20);
    let edge = pow(1.0 - max(dot(n, v), 0.0), 3.0);
    let rim = edge * smoothstep(-0.2, 0.6, dot(n, globals.rim.xyz)) * vec3<f32>(0.26, 0.28, 0.32);
    let h = normalize(globals.key.xyz + v);
    let shine = in.colour.a;
    let spec = pow(max(dot(n, h), 0.0), mix(16.0, 60.0, shine)) * mix(0.04, 0.5, shine) * step(0.0, dot(n, globals.key.xyz));
    var colour = base * (sky + key + fill) + rim * 0.6 + vec3<f32>(spec);
    if globals.flags.x == 1u {
        colour = pow(colour, vec3<f32>(1.0 / 2.2));
    }
    return vec4<f32>(colour, 1.0);
}
