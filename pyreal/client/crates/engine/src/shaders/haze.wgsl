// Heat haze (`spell_haze.rs`): the air round a Shock Wave's ring, or the shell its impact throws
// out, bending what is behind it; and the void round a Nether Bolt's core, or the shell its
// impact draws in, pulling what is behind it inward, swirling and darkening it. Drawn with the ice over the copy of the frame behind it: a
// card over the haze's ball, where the view passes near the ring (or the shell), takes the frame
// from a little way off, shifted by rising noise, so what is behind it wavers. A particle's rows
// carry its centre and, scaled by its radius, its axis; its alpha its strength; its flags its kind
// (0 a ring, 1 a shell, 2 a void ball, 3 a void shell).

// How far the band of haze reaches either side of its ring, over the radius; the most it shifts
// what is behind it, over the screen's height; the noise's scale over the radius and its speed.
const SHIMMER_BAND: f32 = 0.4;
const SHIMMER_BEND: f32 = 0.03;
const SHIMMER_GRAIN: f32 = 2.5;
// How far its band pushes what is behind it out from its middle, as a lens's rim does, over the
// screen's height.
const SHIMMER_LENS: f32 = 0.025;
// A void's: how far it pulls what is behind it in, and turns it round its middle, over the
// screen's height; how much it darkens; how wide a void ball's light falls away, over its radius.
const VOID_PULL: f32 = 0.06;
const VOID_SWIRL: f32 = 0.03;
const VOID_DARK: f32 = 0.45;
const VOID_SOFT: f32 = 0.75;
const SHIMMER_SPEED: f32 = 2.5;
// How many points of the view through its ball are tried for the nearest pass, and how much
// brighter the air shows where it bends most.
const SHIMMER_STEPS: i32 = 12;
const SHIMMER_GLOW: f32 = 0.04;
// A ring's haze stands outside its ring: nothing within this share of its radius (the ring's
// picture, whose card ends there) is bent, so the ring shows crisp.
const SHIMMER_INNER: f32 = 0.8;
// How far past that, over the radius, the bend grows to its whole.
const SHIMMER_RAMP: f32 = 0.45;

struct HazeOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) @interpolate(flat) index: u32,
}

struct HazeLit {
    @location(0) colour: vec4<f32>,
    @location(1) reactive: vec4<f32>,
}

// Particle `i` as a haze: its centre and radius, and its axis.
fn haze_shape(i: u32) -> array<vec4<f32>, 2> {
    let p = particles[i];
    let z = vec3<f32>(p.m0.z, p.m1.z, p.m2.z);
    let r = length(z);
    return array<vec4<f32>, 2>(vec4<f32>(p.m0.w, p.m1.w, p.m2.w, r), vec4<f32>(z / max(r, 1e-4), 0.0));
}

@vertex
fn vs_haze(@builtin(vertex_index) vi: u32, @builtin(instance_index) i: u32) -> HazeOut {
    let s = haze_shape(i);
    let reach = s[0].w * (1.0 + 2.0 * SHIMMER_BAND);
    let to = s[0].xyz - frame.camera.xyz;
    let d = max(length(to), 1e-3);
    let fwd = to / d;
    let right = normalize(cross(fwd, vec3<f32>(0.0, 0.0, 1.0)) + vec3<f32>(1e-4, 0.0, 0.0));
    let up = cross(right, fwd);
    let near = max(d - reach, 0.05);
    let half = reach * d / sqrt(max(d * d - reach * reach, 1e-4)) * near / d * 1.05;
    let corners = array<vec2<f32>, 6>(vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
                                      vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
    let q = corners[vi];
    let world = frame.camera.xyz + fwd * near + (right * q.x + up * q.y) * half;
    var out: HazeOut;
    out.clip = frame.view_proj * vec4<f32>(world, 1.0);
    out.world = world;
    out.index = i;
    if (s[0].w <= 0.0 || d <= reach) {
        out.clip = vec4<f32>(0.0, 0.0, -2.0, 1.0);
    }
    return out;
}

// How far `x` is from the ring (centre and radius `c`, axis `n`), the shell, or a ball's middle.
fn haze_distance(x: vec3<f32>, c: vec4<f32>, n: vec3<f32>, shell: bool, ball: bool) -> f32 {
    let d = x - c.xyz;
    if (ball) {
        return length(d);
    }
    if (shell) {
        return abs(length(d) - c.w);
    }
    let h = dot(d, n);
    return length(vec2<f32>(length(d - n * h) - c.w, h));
}

@fragment
fn fs_haze(in: HazeOut) -> HazeLit {
    let p = particles[in.index];
    let s = haze_shape(in.index);
    let kind = p.flags & 3u;
    let shell = kind == 1u || kind == 3u;
    let ball = kind == 2u;
    let pull = kind >= 2u;
    let reach = s[0].w * (1.0 + 2.0 * SHIMMER_BAND);
    // The point of the view through the ball nearest the ring.
    let dir = normalize(in.world - frame.camera.xyz);
    let mid = dot(s[0].xyz - frame.camera.xyz, dir);
    var best = 1e9;
    var at = s[0].xyz;
    for (var k = 0; k <= SHIMMER_STEPS; k++) {
        let t = mid + reach * (f32(k) / f32(SHIMMER_STEPS) * 2.0 - 1.0);
        let x = frame.camera.xyz + dir * t;
        let e = haze_distance(x, s[0], s[1].xyz, shell, ball);
        if (e < best) {
            best = e;
            at = x;
        }
    }
    let band = s[0].w * select(SHIMMER_BAND, VOID_SOFT, ball);
    var w = exp(-(best * best) / (band * band)) * clamp(p.alpha, 0.0, 1.0);
    if (kind == 0u) {
        let d = at - s[0].xyz;
        let across = length(d - s[1].xyz * dot(d, s[1].xyz));
        // Growing from nothing at the ring's card, so what is bent never reaches the ring.
        w *= smoothstep(s[0].w * SHIMMER_INNER, s[0].w * (SHIMMER_INNER + SHIMMER_RAMP), across);
    }
    if (w < 0.01) {
        discard;
    }
    // Rising noise where the view passes the ring, so what is behind it wavers.
    let g = (at - s[0].xyz) / max(s[0].w, 1e-3) * SHIMMER_GRAIN;
    let t = frame.sun_light.w * SHIMMER_SPEED;
    let shift = vec2<f32>(
        fire_noise3(g + vec3<f32>(0.0, 0.0, -t)) - 0.5,
        fire_noise3(g + vec3<f32>(17.3, 5.1, -t)) - 0.5,
    ) * 2.0 * SHIMMER_BEND * w;
    let size = frame.params.zw;
    // Pushed out from its middle as the screen shows it, inside its ring, pulled in outside.
    let c = frame.view_proj * vec4<f32>(s[0].xyz, 1.0);
    let middle = vec2<f32>(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5) * size;
    let out_dir = normalize(in.clip.xy - middle + vec2<f32>(1e-3, 0.0));
    // Inside its ring (or shell) the view is pushed out, past it pulled in.
    let d = at - s[0].xyz;
    let reach_at = select(length(d - s[1].xyz * dot(d, s[1].xyz)), length(d), shell);
    let side = select(-1.0, 1.0, reach_at < s[0].w);
    var lens = -out_dir * SHIMMER_LENS * w * side;
    var lit = 1.0 + SHIMMER_GLOW * w;
    if (pull) {
        // Taken from farther out, so what is behind is drawn in, and turned round its middle.
        lens = (out_dir * VOID_PULL + vec2<f32>(-out_dir.y, out_dir.x) * VOID_SWIRL) * w;
        lit = 1.0 - VOID_DARK * w;
    }
    let bend = select(shift, shift * 0.4, pull);
    let uv = in.clip.xy / size + (bend + lens) * vec2<f32>(size.y / size.x, 1.0);
    let behind = textureSampleLevel(ice_behind, samp_clamp, uv, 0.0).rgb;
    var out: HazeLit;
    out.colour = vec4<f32>(behind * lit, 1.0);
    out.reactive = vec4<f32>(0.0);
    return out;
}
