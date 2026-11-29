// A chrome blob: a 2D signed distance field (sphere + wobble modes + lobes, smooth-unioned)
// lifted into a dome, shaded as a mirror that reflects a studio and, when there is one, the
// camera's view of the person standing in front of it.

struct U {
    rect: vec4<f32>,      // slot rect, window device px
    view: vec4<f32>,      // pass origin xy, pass size zw
    body: vec4<f32>,      // centre xy (device px), radius (device px), time
    misc: vec4<f32>,      // energy, camera weight, srgb encode, unit (device px per stage unit)
    modes: vec4<f32>,
    phases: vec4<f32>,
    look: vec4<f32>,      // chrome tint hue, tint amount, iridescence, background on
    bgp: vec4<f32>,       // background brightness
    shape: vec4<f32>,     // how much shape shows (0..1), box width, box height, deepest inside (px)
    shape2: vec4<f32>,    // rotation (radians)
    lobes: array<vec4<f32>, 8>, // xy device px, radius device px
    drops: array<vec4<f32>, 15>, // child drops: xy, radius, blend width (device px)
};

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var cam: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@group(0) @binding(3) var bgtex: texture_2d<f32>;
@group(0) @binding(4) var shapetex: texture_2d<f32>;

// Distance to the chosen shape (px), centred on the body and turned by shape2.x. Outside the
// field's box, the distance to the box is added so it keeps growing.
fn shape_sdf(d: vec2<f32>) -> f32 {
    let cs = cos(u.shape2.x);
    let sn = sin(u.shape2.x);
    let q = vec2<f32>(cs * d.x + sn * d.y, -sn * d.x + cs * d.y);
    let bx = u.shape.yz;
    let uv = q / bx + 0.5;
    let cuv = clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0));
    let inside = textureSampleLevel(shapetex, samp, cuv, 0.0).r * max(bx.x, bx.y);
    return inside + length((uv - cuv) * bx);
}

struct VO { @builtin(position) pos: vec4<f32> };

@vertex fn vs(@builtin(vertex_index) i: u32) -> VO {
    let corner = vec2<f32>(f32(i & 1u), f32(i >> 1u));
    let px = u.rect.xy + corner * u.rect.zw - u.view.xy;
    let ndc = vec2<f32>(px.x / u.view.z * 2.0 - 1.0, 1.0 - px.y / u.view.w * 2.0);
    var o: VO;
    o.pos = vec4<f32>(ndc, 0.0, 1.0);
    return o;
}

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}

// The whole liquid: main bubble (with its lobes) smooth-unioned with every child drop. Also
// returns the radius of whichever blob a point mostly belongs to, so each one gets its own dome.
fn field(p: vec2<f32>) -> vec2<f32> {
    var s = sdf(p);
    // A shape's dome follows its own thickness, so thin strokes and letters stay rounded.
    var rad = mix(u.body.z, max(u.shape.w, 1.0), u.shape.x);
    for (var i = 0; i < 15; i++) {
        let d = u.drops[i];
        if (d.z > 0.5) {
            let sd = length(p - d.xy) - d.z;
            let k = max(d.w, 0.5);
            let h = clamp(0.5 + 0.5 * (sd - s) / k, 0.0, 1.0);
            s = mix(sd, s, h) - k * h * (1.0 - h);
            rad = mix(d.z, rad, h);
        }
    }
    return vec2<f32>(s, rad);
}

fn sdf(p: vec2<f32>) -> f32 {
    let c = u.body.xy;
    let r = u.body.z;
    let d = p - c;
    // (atan2(0, 0) is undefined on WebGL; never ask it.)
    let a = atan2(d.y, d.x + 1e-4);
    let t = u.body.w;
    var w = 1.0;
    w += u.modes.x * cos(2.0 * a + u.phases.x);
    w += u.modes.y * cos(3.0 * a + u.phases.y);
    w += u.modes.z * cos(4.0 * a + u.phases.z);
    w += u.modes.w * cos(5.0 * a + u.phases.w);
    w += 0.004 * sin(7.0 * a + t * 1.9);
    // Wobble only shapes the rim; fading it toward the middle keeps the dome smooth there.
    let len = length(d);
    let fade = smoothstep(r * 0.2, r * 0.85, len);
    var s = len - r * (1.0 + (w - 1.0) * fade);
    // Melt toward the chosen shape; the wobble keeps rippling its outline.
    if (u.shape.x > 0.001) {
        let sh = shape_sdf(d) - r * (w - 1.0) * 0.6 * fade;
        s = mix(s, sh, u.shape.x);
    }
    // A shape keeps its gaps (between letters, inside an O): the lobes blend in tighter.
    let k = r * 0.42 * (1.0 - 0.8 * u.shape.x);
    for (var i = 0; i < 8; i++) {
        let l = u.lobes[i];
        if (l.z > 0.5) {
            s = smin(s, length(p - l.xy) - l.z, k);
        }
    }
    return s;
}

// Height of the dome over p, 0 at the rim, 1 at the top of a perfect sphere of radius r.
fn height(f: vec2<f32>) -> f32 {
    let s = f.x;
    let r = max(f.y, 1.0);
    // Saturate depth smoothly so merged lobes don't leave a crease where they pass the radius.
    let q0 = max(-s, 0.0);
    let k = r * 0.35;
    let h = max(k - abs(q0 - r), 0.0) / k;
    let q = min(q0, r) - h * h * k * 0.25;
    return sqrt(max(q * (2.0 * r - q), 0.0)) / r;
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}
fn to_srgb(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
}

fn softbox(r: vec3<f32>, dir: vec3<f32>, size: vec2<f32>, power: f32) -> f32 {
    // A rounded rectangle of light around `dir`.
    let f = normalize(dir);
    let side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), f));
    let up = cross(f, side);
    let d = dot(r, f);
    if (d <= 0.0) { return 0.0; }
    let q = vec2<f32>(dot(r, side), dot(r, up)) / d;
    let e = abs(q) - size;
    let box = length(max(e, vec2<f32>(0.0))) + min(max(e.x, e.y), 0.0);
    return power * (1.0 - smoothstep(-0.02, 0.05, box));
}

fn studio(r: vec3<f32>) -> vec3<f32> {
    // y up. A bright horizon over a dark floor: the classic chrome read.
    let y = r.y;
    let sky = mix(vec3<f32>(0.32, 0.36, 0.44), vec3<f32>(0.05, 0.06, 0.09), smoothstep(0.0, 0.9, y));
    let floor = mix(vec3<f32>(0.10, 0.10, 0.11), vec3<f32>(0.006, 0.006, 0.008), smoothstep(0.0, -0.5, y));
    var c = select(floor, sky, y > 0.0);
    // Horizon band.
    c += vec3<f32>(0.9, 0.92, 1.0) * exp(-abs(y - 0.02) * 38.0) * 0.9;
    // Softboxes.
    c += vec3<f32>(1.0, 0.98, 0.95) * softbox(r, vec3<f32>(-0.55, 0.75, 0.55), vec2<f32>(0.35, 0.18), 5.0);
    c += vec3<f32>(0.85, 0.92, 1.0) * softbox(r, vec3<f32>(0.75, 0.25, 0.35), vec2<f32>(0.08, 0.5), 2.6);
    // Coloured rims from the sides and behind.
    c += vec3<f32>(0.20, 0.45, 1.0) * smoothstep(0.3, 1.0, -r.x) * smoothstep(0.2, -0.6, r.z) * 1.4;
    c += vec3<f32>(1.0, 0.35, 0.55) * smoothstep(0.3, 1.0, r.x) * smoothstep(0.2, -0.6, r.z) * 1.1;
    return c;
}

fn camera(r: vec3<f32>) -> vec3<f32> {
    // Mirror-ball mapping of the hemisphere facing the viewer; mirrored like a selfie.
    let uv = vec2<f32>(0.5 - r.x * 0.55, 0.5 - r.y * 0.55);
    let o = vec2<f32>(1.5 / 256.0, 1.5 / 192.0);
    var c = textureSampleLevel(cam, samp, uv, 0.0).rgb * 0.4;
    c += textureSampleLevel(cam, samp, uv + vec2<f32>(o.x, 0.0), 0.0).rgb * 0.15;
    c += textureSampleLevel(cam, samp, uv - vec2<f32>(o.x, 0.0), 0.0).rgb * 0.15;
    c += textureSampleLevel(cam, samp, uv + vec2<f32>(0.0, o.y), 0.0).rgb * 0.15;
    c += textureSampleLevel(cam, samp, uv - vec2<f32>(0.0, o.y), 0.0).rgb * 0.15;
    let lin = to_linear(c);
    // Chrome is cold and contrasty: pull saturation down, push contrast up.
    let l = dot(lin, vec3<f32>(0.2126, 0.7152, 0.0722));
    let g = mix(vec3<f32>(l), lin, 0.55);
    return pow(g, vec3<f32>(1.25)) * 1.6;
}

fn hue(h: f32) -> vec3<f32> {
    return 0.5 + 0.5 * cos(6.28318 * (vec3<f32>(h) + vec3<f32>(0.0, 0.33, 0.67)));
}

@fragment fn fs(i: VO) -> @location(0) vec4<f32> {
    let p = i.pos.xy + u.view.xy;
    let r = u.body.z;
    let unit = u.misc.w;
    let energy = u.misc.x;

    // Background: a deep, slightly blue vignette.
    let st = (p - u.rect.xy) / u.rect.zw;
    let fromc = (p - (u.rect.xy + u.rect.zw * 0.5)) / unit;
    var bg = mix(vec3<f32>(0.012, 0.014, 0.022), vec3<f32>(0.0, 0.0, 0.0), smoothstep(0.1, 1.0, length(fromc)));
    bg += vec3<f32>(0.004, 0.006, 0.014) * (1.0 - st.y);
    // Or the person's own picture / video, already cropped to the stage by the page.
    let picture = to_linear(textureSampleLevel(bgtex, samp, clamp(st, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb) * u.bgp.x;
    bg = select(bg, picture, u.look.w > 0.5);

    let here = field(p);
    let s = here.x;

    // Soft shadow pooled under the body, and a glow that grows with movement.
    let below = field(p - vec2<f32>(0.0, r * 0.22)).x;
    let shadow = exp(-max(below, 0.0) / (r * 0.35)) * smoothstep(-r * 0.3, r * 0.6, p.y - u.body.y);
    bg *= 1.0 - 0.75 * shadow;
    let glow = exp(-max(s, 0.0) / (r * 0.18));
    bg += vec3<f32>(0.12, 0.28, 0.7) * glow * (0.04 + 0.3 * energy);

    let aa = 1.25;
    let cover = clamp(0.5 - s / aa, 0.0, 1.0);
    if (cover <= 0.0) {
        let out = select(bg, to_srgb(bg), u.misc.z > 0.5);
        return vec4<f32>(out, 1.0);
    }

    // Normal from the dome's slope (exact for a sphere), y flipped to up.
    let e = 1.0;
    let hx = (height(field(p + vec2<f32>(e, 0.0))) - height(field(p - vec2<f32>(e, 0.0)))) / (2.0 * e);
    let hy = (height(field(p + vec2<f32>(0.0, e))) - height(field(p - vec2<f32>(0.0, e)))) / (2.0 * e);
    let lr = max(here.y, 1.0);
    var g = vec2<f32>(-hx * lr, -hy * lr);
    let gl = length(g);
    g = g / max(1.0, gl / 12.0); // the rim's slope is infinite; keep it finite
    let n = normalize(vec3<f32>(g.x, -g.y, 1.0));

    let v = vec3<f32>(0.0, 0.0, -1.0);
    let refl = reflect(v, n);
    let ndv = clamp(n.z, 0.0, 1.0);

    var env = studio(refl);
    let camw = u.misc.y * smoothstep(0.05, 0.6, refl.z);
    env = mix(env, camera(refl) + env * 0.25, camw * 0.85);

    // Chrome: high, slightly cool reflectance, rising to white at grazing angles.
    // Tinted metals (gold, copper, rose...) when the settings ask for it.
    let tint = mix(vec3<f32>(1.0), 0.35 + 0.75 * hue(u.look.x), u.look.y);
    let f0 = vec3<f32>(0.78, 0.80, 0.84) * tint;
    let fres = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - ndv, 5.0);
    var col = env * fres;
    // Thin-film colour where the surface bends hardest, more of it when things move.
    let film = clamp((1.0 - ndv) * (0.08 + 0.25 * energy) * u.look.z, 0.0, 1.0);
    col = mix(col, col * hue(ndv * 1.3 + u.body.w * 0.05) * 1.6, film);
    // Contact darkening right at the rim.
    col *= mix(0.55, 1.0, smoothstep(0.0, 0.08, ndv));

    let lit = mix(bg, col, cover);
    let out = select(lit, to_srgb(lit), u.misc.z > 0.5);
    return vec4<f32>(out, 1.0);
}
