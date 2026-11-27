// The world behind the interface's see-through grounds, made small and blurred, for the composite
// to lay under them (UI Blur). A ground over what the interface drew before it is blurred in a
// later round, over the world and that UI laid together (`fs_stack`).

struct Frost {
    // The output's pixel size (1/w, 1/h), the target's texel size.
    texel: vec4<f32>,
    // x: the blur's width (sigma) in target texels; y: the taps each side; z: output pixels a
    // target texel spans; w unused.
    blur: vec4<f32>,
    // x: the round; y: 1 when the UI is laid over in sRGB encoding; zw unused.
    stack: vec4<f32>,
}

@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var lin: sampler;
@group(0) @binding(2) var<uniform> F: Frost;
// A later round's: the earlier rounds' blurs, the UI drawn before each round made small, and the
// grounds.
@group(0) @binding(3) var blurred: texture_2d_array<f32>;
@group(0) @binding(4) var below: texture_2d_array<f32>;
@group(0) @binding(5) var<uniform> grounds: Grounds;

struct Grounds {
    // x: how many; y: how many rounds.
    count: vec4<u32>,
    // Left, top, right, bottom in output pixels.
    rects: array<vec4<f32>, 16>,
    // Their strengths and rounds, four to a row.
    strength: array<vec4<f32>, 4>,
    round: array<vec4<u32>, 4>,
}

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

// The mean of the output pixels target texel `p` spans, one filtered tap for each two by two.
fn mean(p: vec2<f32>) -> vec4<f32> {
    let uv = p * F.texel.zw;
    let o = F.texel.xy;
    let n = max(i32(F.blur.z) / 2, 1);
    var c = vec4<f32>(0.0);
    for (var j = 0; j < n; j = j + 1) {
        for (var i = 0; i < n; i = i + 1) {
            let at = vec2<f32>(f32(2 * i - n + 1), f32(2 * j - n + 1));
            c = c + textureSampleLevel(src, lin, uv + at * o, 0.0);
        }
    }
    return c / f32(n * n);
}

// A target texel of the world.
@fragment
fn fs_down(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    return vec4<f32>(mean(p.xy).rgb, 1.0);
}

// A target texel of the UI's picture, its alpha kept: what was drawn before a round.
@fragment
fn fs_down_ui(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    return mean(p.xy);
}

// How strongly round `k` blurs under output pixel `p`: its strongest ground there.
fn round_strength(p: vec2<f32>, k: u32) -> f32 {
    var s = 0.0;
    for (var i = 0u; i < min(grounds.count.x, 16u); i = i + 1u) {
        let r = grounds.rects[i];
        if (grounds.round[i / 4u][i % 4u] == k && p.x >= r.x && p.y >= r.y && p.x < r.z && p.y < r.w) {
            s = max(s, grounds.strength[i / 4u][i % 4u]);
        }
    }
    return s;
}

fn srgb_encode(c: vec3<f32>) -> vec3<f32> {
    let lo = c * 12.92;
    let hi = 1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(hi, lo, c <= vec3<f32>(0.0031308));
}

fn srgb_decode(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, c <= vec3<f32>(0.04045));
}

// A later round's target texel: the world as the composite would show it with only the UI drawn
// before the round, the earlier rounds' blurs under their grounds and that UI over them.
@fragment
fn fs_stack(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    var c = mean(p.xy).rgb;
    let at = vec2<i32>(p.xy);
    let px = p.xy * F.blur.z;
    let k = u32(F.stack.x);
    for (var j = 0u; j < k; j = j + 1u) {
        let s = round_strength(px, j);
        if (s > 0.0) {
            c = mix(c, textureLoad(blurred, at, j, 0).rgb, s);
        }
    }
    let u = textureLoad(below, at, k - 1u, 0);
    if (F.stack.y > 0.5) {
        c = srgb_decode(u.rgb + srgb_encode(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0))) * (1.0 - u.a));
    } else {
        c = u.rgb + c * (1.0 - u.a);
    }
    return vec4<f32>(c, 1.0);
}

fn blur(p: vec2<f32>, dir: vec2<i32>) -> vec4<f32> {
    let at = vec2<i32>(p);
    let top = vec2<i32>(textureDimensions(src)) - vec2<i32>(1);
    let n = i32(F.blur.y);
    let k = -0.5 / (F.blur.x * F.blur.x);
    var sum = vec3<f32>(0.0);
    var weight = 0.0;
    for (var i = -n; i <= n; i = i + 1) {
        let w = exp(f32(i * i) * k);
        sum = sum + w * textureLoad(src, clamp(at + dir * i, vec2<i32>(0), top), 0).rgb;
        weight = weight + w;
    }
    return vec4<f32>(sum / weight, 1.0);
}

@fragment
fn fs_across(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    return blur(p.xy, vec2<i32>(1, 0));
}

@fragment
fn fs_down_blur(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    return blur(p.xy, vec2<i32>(0, 1));
}
