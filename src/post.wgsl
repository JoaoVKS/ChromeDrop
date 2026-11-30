// Post effects over the rendered bubble: a dual-Kawase bloom chain (bright pass, downsamples,
// additive upsamples) and a composite that adds chromatic aberration, grain, vignette,
// scanlines, pixelation, posterization, saturation and a hue shift. Everything here is in gamma (sRGB-encoded)
// space, stored in plain RGBA8 so it runs on any GPU, WebGL2 included.

struct P {
    rect: vec4<f32>,   // stage rect, window device px
    view: vec4<f32>,   // composite pass origin xy, size zw
    misc: vec4<f32>,   // time, srgb encode on output, unit (device px per stage unit), bloom threshold
    f1: vec4<f32>,     // grain, chromatic aberration, bloom intensity, vignette
    f2: vec4<f32>,     // scanlines, pixelate, posterize, saturation
    f3: vec4<f32>,     // hue shift (radians), spare
};

@group(0) @binding(0) var<uniform> u: P;
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@group(0) @binding(3) var bloom: texture_2d<f32>;

struct VO {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

// A triangle that covers the whole target (offscreen passes).
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> VO {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    var o: VO;
    o.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    o.uv = vec2<f32>(x, y);
    return o;
}

// The stage's quad inside whatever pass Rune hands us (composite).
@vertex fn vs_site(@builtin(vertex_index) i: u32) -> VO {
    let corner = vec2<f32>(f32(i & 1u), f32(i >> 1u));
    let px = u.rect.xy + corner * u.rect.zw - u.view.xy;
    var o: VO;
    o.pos = vec4<f32>(px.x / u.view.z * 2.0 - 1.0, 1.0 - px.y / u.view.w * 2.0, 0.0, 1.0);
    o.uv = corner;
    return o;
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// Bright pass at half size: a 4-tap box (it's already a downsample) with a soft knee.
@fragment fn fs_extract(i: VO) -> @location(0) vec4<f32> {
    let t = 1.0 / vec2<f32>(textureDimensions(src));
    var c = textureSampleLevel(src, samp, i.uv + vec2<f32>(-t.x, -t.y), 0.0).rgb;
    c += textureSampleLevel(src, samp, i.uv + vec2<f32>(t.x, -t.y), 0.0).rgb;
    c += textureSampleLevel(src, samp, i.uv + vec2<f32>(-t.x, t.y), 0.0).rgb;
    c += textureSampleLevel(src, samp, i.uv + vec2<f32>(t.x, t.y), 0.0).rgb;
    c *= 0.25;
    let thr = u.misc.w;
    let knee = 0.12;
    let l = luma(c);
    let soft = clamp(l - thr + knee, 0.0, 2.0 * knee);
    let w = max(soft * soft / (4.0 * knee + 1e-4), l - thr) / max(l, 1e-4);
    return vec4<f32>(c * clamp(w, 0.0, 1.0), 1.0);
}

// Dual Kawase down: centre plus four diagonal half-texel taps.
@fragment fn fs_down(i: VO) -> @location(0) vec4<f32> {
    let t = 1.0 / vec2<f32>(textureDimensions(src));
    var c = textureSampleLevel(src, samp, i.uv, 0.0).rgb * 4.0;
    c += textureSampleLevel(src, samp, i.uv + vec2<f32>(-t.x, -t.y), 0.0).rgb;
    c += textureSampleLevel(src, samp, i.uv + vec2<f32>(t.x, -t.y), 0.0).rgb;
    c += textureSampleLevel(src, samp, i.uv + vec2<f32>(-t.x, t.y), 0.0).rgb;
    c += textureSampleLevel(src, samp, i.uv + vec2<f32>(t.x, t.y), 0.0).rgb;
    return vec4<f32>(c / 8.0, 1.0);
}

// Dual Kawase up: an 8-tap tent, added onto the level below (blend one + one).
@fragment fn fs_up(i: VO) -> @location(0) vec4<f32> {
    let t = 0.5 / vec2<f32>(textureDimensions(src));
    var c = textureSampleLevel(src, samp, i.uv + vec2<f32>(-2.0 * t.x, 0.0), 0.0).rgb;
    c += textureSampleLevel(src, samp, i.uv + vec2<f32>(2.0 * t.x, 0.0), 0.0).rgb;
    c += textureSampleLevel(src, samp, i.uv + vec2<f32>(0.0, -2.0 * t.y), 0.0).rgb;
    c += textureSampleLevel(src, samp, i.uv + vec2<f32>(0.0, 2.0 * t.y), 0.0).rgb;
    c += textureSampleLevel(src, samp, i.uv + vec2<f32>(-t.x, -t.y), 0.0).rgb * 2.0;
    c += textureSampleLevel(src, samp, i.uv + vec2<f32>(t.x, -t.y), 0.0).rgb * 2.0;
    c += textureSampleLevel(src, samp, i.uv + vec2<f32>(-t.x, t.y), 0.0).rgb * 2.0;
    c += textureSampleLevel(src, samp, i.uv + vec2<f32>(t.x, t.y), 0.0).rgb * 2.0;
    return vec4<f32>(c / 12.0 * 0.6, 1.0);
}

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

@fragment fn fs_composite(i: VO) -> @location(0) vec4<f32> {
    let p = i.pos.xy + u.view.xy;                 // window device px
    let unit = u.misc.z;
    var uv = (p - u.rect.xy) / u.rect.zw;
    let t = u.misc.x;
    let grain = u.f1.x;
    let ca = u.f1.y;
    let bloom_k = u.f1.z;
    let vig = u.f1.w;
    let scan = u.f2.x;
    let pix = u.f2.y;
    let poster = u.f2.z;
    let sat = u.f2.w;

    // Pixelate: snap to square cells (in stage units, so it looks the same on every screen).
    if (pix > 0.001) {
        let cell = max(1.0, unit * mix(0.004, 0.05, pix));
        let q = (floor((p - u.rect.xy) / cell) + 0.5) * cell;
        uv = q / u.rect.zw;
    }

    // Chromatic aberration: red and blue pulled apart, more toward the edges.
    let d = uv - 0.5;
    let off = d * length(d) * ca * 0.06;
    var c = vec3<f32>(
        textureSampleLevel(src, samp, uv + off, 0.0).r,
        textureSampleLevel(src, samp, uv, 0.0).g,
        textureSampleLevel(src, samp, uv - off, 0.0).b,
    );

    // Bloom (zero-sized when off, but the sample is cheap).
    c += textureSampleLevel(bloom, samp, uv, 0.0).rgb * bloom_k;

    // Hue shift: turn every colour around the grey axis, so greys and brightness stay put.
    let hs = u.f3.x;
    if (abs(hs) > 0.001) {
        let k = vec3<f32>(0.57735027);
        let cs = cos(hs);
        c = c * cs + cross(k, c) * sin(hs) + k * dot(k, c) * (1.0 - cs);
    }

    // Saturation.
    c = mix(vec3<f32>(luma(c)), c, sat);

    // Posterize: fewer colour steps.
    if (poster > 0.001) {
        let n = mix(24.0, 3.0, poster);
        c = floor(c * n + 0.5) / n;
    }

    // Scanlines, a few device pixels apart.
    if (scan > 0.001) {
        let period = max(2.0, unit / 220.0);
        c *= 1.0 - scan * 0.4 * (0.5 + 0.5 * cos(6.28318 * p.y / period));
    }

    // Vignette.
    let vr = length(d * vec2<f32>(u.rect.z / u.rect.w, 1.0) / max(u.rect.z / u.rect.w, 1.0));
    c *= 1.0 - vig * smoothstep(0.25, 0.85, vr);

    // Film grain, fresh every frame, a touch stronger in the shadows.
    if (grain > 0.001) {
        let n = hash(floor(p) + fract(t * 7.13) * 917.0) - 0.5;
        c += n * grain * 0.22 * (1.2 - luma(c) * 0.6);
    }

    c = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    // The scene is gamma-encoded; an sRGB target wants linear values to encode itself.
    let out = select(to_linear(c), c, u.misc.y > 0.5);
    return vec4<f32>(out, 1.0);
}
