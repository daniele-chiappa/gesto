// Skinned body with the muscle map. Written for WebGPU and WebGL2 alike:
// uniform buffers only (WebGL2 has no storage buffers, and caps a uniform
// block at 16 KiB), integer texture read with textureLoad (no sampler).

const MAX_BONES: u32 = 128u;

struct Globals {
    view_proj: mat4x4<f32>,
    // xyz: the camera (model frame)
    eye: vec4<f32>,
    // xyz: towards the key, the fill and the rim light (unit, model frame)
    key: vec4<f32>,
    fill: vec4<f32>,
    rim: vec4<f32>,
    skin: vec4<f32>,
    // rgb: the palette's light and full effort colours (linear)
    effort_light: vec4<f32>,
    effort_full: vec4<f32>,
    // rgb: a muscle at rest in the muscles view
    muscle_tone: vec4<f32>,
    // x: 1 when the target is not sRGB and the shader must encode gamma
    // y: 1 to show the regions in false colours (debug)
    // z: 1 for the muscles view: muscles at rest in their tone, outlined
    // w: 1 when some muscles are picked out
    flags: vec4<u32>,
    // The muscles picked out: bit `id` of these 256
    picked: array<vec4<u32>, 2>,
    // x: 1 when the skin's colours come from skin_map (a person's photos)
    skin_map: vec4<u32>,
};

@group(0) @binding(0) var<uniform> globals: Globals;
// 128 × 64 B = 8 KiB
@group(0) @binding(1) var<uniform> bones: array<mat4x4<f32>, MAX_BONES>;
// 256 activations in [0, 1], four a vec4: 1 KiB
@group(0) @binding(2) var<uniform> activation: array<vec4<f32>, 64>;
// A texel: r the muscle id (0 = no muscle), g texels to bare skin
@group(0) @binding(3) var muscle_map: texture_2d<u32>;
// The skin's colours on the same UV map (sRGB texels read as linear)
@group(0) @binding(4) var skin_map: texture_2d<f32>;

struct VsIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    // Eight influences, strongest first: bones as bytes, weights as 16-bit
    // fractions summing to one.
    @location(3) joints_a: vec4<u32>,
    @location(4) joints_b: vec4<u32>,
    @location(5) weights_a: vec4<f32>,
    @location(6) weights_b: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) world: vec3<f32>,
};

@vertex
fn vs_main(v: VsIn) -> VsOut {
    let skin = bones[v.joints_a.x] * v.weights_a.x
             + bones[v.joints_a.y] * v.weights_a.y
             + bones[v.joints_a.z] * v.weights_a.z
             + bones[v.joints_a.w] * v.weights_a.w
             + bones[v.joints_b.x] * v.weights_b.x
             + bones[v.joints_b.y] * v.weights_b.y
             + bones[v.joints_b.z] * v.weights_b.z
             + bones[v.joints_b.w] * v.weights_b.w;
    let world = skin * vec4<f32>(v.position, 1.0);
    var out: VsOut;
    out.clip = globals.view_proj * world;
    // Fine for rigid bones; non-uniform scale would want the inverse transpose.
    out.normal = (skin * vec4<f32>(v.normal, 0.0)).xyz;
    out.uv = v.uv;
    out.world = world.xyz;
    return out;
}

fn activation_of(id: u32) -> f32 {
    let v = activation[id >> 2u];
    let c = id & 3u;
    if c == 0u { return v.x; }
    if c == 1u { return v.y; }
    if c == 2u { return v.z; }
    return v.w;
}

// Rest muscle → light effort → full effort, in the palette's colours (red
// by default: it stands out on the skin best).
fn effort(base: vec3<f32>, a: f32) -> vec3<f32> {
    // Light work stays a tint (a 0.2 on the whole trunk read as a vest); the
    // light colour by 0.6, the full one at the top.
    let low = mix(base, globals.effort_light.rgb, smoothstep(0.05, 0.6, a));
    return mix(low, globals.effort_full.rgb, smoothstep(0.6, 1.0, a));
}

fn false_colour(id: u32) -> vec3<f32> {
    let h = (id * 2654435761u) >> 8u;
    return vec3<f32>(f32(h & 255u), f32((h >> 8u) & 255u), f32((h >> 16u) & 255u)) / 255.0;
}

// Texels a side of the cell the muscle colours are blended over.
const CELL: f32 = 3.0;
// Texels over which a muscle's colour fades towards bare skin (about a
// centimetre): no painted edge where the muscles end.
const FADE: f32 = 5.0;

fn texel(t: vec2<i32>, dims: vec2<i32>) -> vec4<u32> {
    return textureLoad(muscle_map, clamp(t, vec2<i32>(0), dims - 1), 0);
}

fn picked(id: u32) -> bool {
    let v = globals.picked[id >> 7u];
    let c = (id >> 5u) & 3u;
    var w = v.w;
    if c == 0u { w = v.x; } else if c == 1u { w = v.y; } else if c == 2u { w = v.z; }
    return id != 0u && ((w >> (id & 31u)) & 1u) == 1u;
}

// The colour of one texel of the map: skin, or the muscle by its effort,
// from the skin or (the muscles view, a muscle picked out) its tone.
fn texel_colour(texel: vec4<u32>, skin: vec3<f32>) -> vec3<f32> {
    let id = texel.r;
    if id != 0u && globals.flags.y == 1u {
        return false_colour(id);
    }
    let inner = smoothstep(0.0, FADE, f32(texel.g));
    let picking = globals.flags.w == 1u;
    var c = skin;
    if id != 0u {
        if globals.flags.z == 1u || (picking && picked(id)) {
            c = mix(c, globals.muscle_tone.rgb, inner);
        }
        c = effort(c, clamp(activation_of(id), 0.0, 1.0) * mix(0.45, 1.0, inner));
    }
    if picking && !picked(id) {
        // Everything but the muscles picked out: a pale grey of itself.
        let l = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
        c = mix(c, vec3<f32>(l), 0.8);
    }
    return c;
}

// The skin's colour at a UV: the preset's, or the photos' (bilinear).
fn skin_at(uv: vec2<f32>) -> vec3<f32> {
    if globals.skin_map.x == 0u {
        return globals.skin.rgb;
    }
    let dims = vec2<i32>(textureDimensions(skin_map));
    let p = uv * vec2<f32>(dims) - 0.5;
    let s = fract(p);
    let t = vec2<i32>(floor(p));
    let c00 = skin_texel(t, dims);
    let c10 = skin_texel(t + vec2<i32>(1, 0), dims);
    let c01 = skin_texel(t + vec2<i32>(0, 1), dims);
    let c11 = skin_texel(t + vec2<i32>(1, 1), dims);
    return mix(mix(c00, c10, s.x), mix(c01, c11, s.x), s.y);
}

fn skin_texel(t: vec2<i32>, dims: vec2<i32>) -> vec3<f32> {
    return textureLoad(skin_map, clamp(t, vec2<i32>(0), dims - 1), 0).rgb;
}

// Diffuse light that wraps past the terminator, as skin scatters it.
fn wrapped(nl: f32, wrap: f32) -> f32 {
    return max((nl + wrap) / (1.0 + wrap), 0.0);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // The colours of the four corners of a cell of 3×3 texels, blended
    // bilinearly: the muscles' edges soften over about a centimetre instead
    // of showing the map's texels. The corners stay within the map's 6-texel
    // padding past a UV seam.
    let dims = vec2<i32>(textureDimensions(muscle_map));
    let p = (in.uv * vec2<f32>(dims) - 0.5) / CELL;
    let s = fract(p);
    let t = vec2<i32>(floor(p)) * i32(CELL);
    let d = i32(CELL);
    let t00 = texel(t, dims);
    let t10 = texel(t + vec2<i32>(d, 0), dims);
    let t01 = texel(t + vec2<i32>(0, d), dims);
    let t11 = texel(t + vec2<i32>(d, d), dims);
    let skin = skin_at(in.uv);
    let c00 = texel_colour(t00, skin);
    let c10 = texel_colour(t10, skin);
    let c01 = texel_colour(t01, skin);
    let c11 = texel_colour(t11, skin);
    var base = mix(mix(c00, c10, s.x), mix(c01, c11, s.x), s.y);
    if globals.flags.z == 1u && globals.flags.y == 0u {
        // The muscles view outlines each muscle: how much of the cell
        // around belongs to the nearest corner's muscle, blended like the
        // colours; where that crosses one half, the border runs, a line
        // about a texel wide whatever the border's slant.
        let near = select(select(t00.r, t10.r, s.x >= 0.5), select(t01.r, t11.r, s.x >= 0.5), s.y >= 0.5);
        let same = vec4<f32>(
            select(0.0, 1.0, t00.r == near),
            select(0.0, 1.0, t10.r == near),
            select(0.0, 1.0, t01.r == near),
            select(0.0, 1.0, t11.r == near),
        );
        let share = mix(mix(same.x, same.y, s.x), mix(same.z, same.w, s.x), s.y);
        base = base * (1.0 - 0.45 * (1.0 - smoothstep(0.0, 0.18, share - 0.5)));
    }

    let n = normalize(in.normal);
    let v = normalize(globals.eye.xyz - in.world);
    let key_dir = globals.key.xyz;
    // Light from the sky above, a dark warm floor below: the underside of
    // the arms and the chest stays darker, which shows the shape.
    let sky = mix(vec3<f32>(0.035, 0.030, 0.026), vec3<f32>(0.16, 0.17, 0.19), 0.5 + 0.5 * n.y);
    let key = wrapped(dot(n, key_dir), 0.15) * vec3<f32>(0.98, 0.93, 0.86);
    let fill = wrapped(dot(n, globals.fill.xyz), 0.4) * vec3<f32>(0.15, 0.17, 0.20);
    // The rim: towards the outline, on the side the rim light comes from.
    let edge = pow(1.0 - max(dot(n, v), 0.0), 3.0);
    let rim = edge * smoothstep(-0.2, 0.6, dot(n, globals.rim.xyz)) * vec3<f32>(0.26, 0.28, 0.32);
    // A faint sheen from the key, so the curves read.
    let h = normalize(key_dir + v);
    let sheen = pow(max(dot(n, h), 0.0), 28.0) * 0.06 * step(0.0, dot(n, key_dir));
    var colour = base * (sky + key + fill) + rim + vec3<f32>(sheen);
    if globals.flags.x == 1u {
        colour = pow(colour, vec3<f32>(1.0 / 2.2));
    }
    return vec4<f32>(colour, 1.0);
}
