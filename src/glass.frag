#version 330 core
uniform sampler2D nowArt;
uniform sampler2D prevArt;
uniform vec4 dock, nav;
uniform vec2 viewport, radius;
uniform float phase, power, pulse;
in vec2 uv;
out vec4 color;

// Home in logical coordinates. Only the small band between cards needs a union.
uniform vec4 home; // x, top of scroll clip, width, height
uniform vec4 linkData; // split, scroll, join progress, tabs width
uniform float dpi;
uniform bool aurora;
uniform vec2 finish; // prefiltered cover LOD and glass tint
uniform vec3 touch;
uniform bool lightMode;
uniform vec3 mood; // time phase, music energy, orb notch enable
uniform vec3 keyTint;
uniform vec3 fillTint;

vec3 fluidWave(vec2 q) {
    float t = mood.x;
    float e = mood.y;
    vec2 p1 = vec2(0.18 + 0.08 * sin(t * 0.7), 0.14 + 0.06 * cos(t * 0.5));
    vec2 p2 = vec2(0.84 + 0.07 * cos(t * 0.6), 0.28 + 0.08 * sin(t * 0.8));
    vec2 p3 = vec2(0.48 + 0.10 * sin(t * 0.4 + 1.4), 0.78 + 0.07 * cos(t * 0.55));
    float b1 = exp(-dot((q - p1) * vec2(2.1, 2.5), (q - p1) * vec2(2.1, 2.5)));
    float b2 = exp(-dot((q - p2) * vec2(2.2, 2.4), (q - p2) * vec2(2.2, 2.4)));
    float b3 = exp(-dot((q - p3) * vec2(1.9, 2.8), (q - p3) * vec2(1.9, 2.8)));
    // Subtle high-frequency silk ribbon so Liquid Glass bevel refraction bends crisp light bands.
    float ribbon = 0.5 + 0.5 * sin(q.x * 5.2 + q.y * 3.1 + t * 0.45 + 1.3 * sin(q.y * 4.0 - t * 0.3));
    ribbon = pow(ribbon, 3.0) * (0.12 + 0.08 * e);

    vec3 k = mix(vec3(0.46, 0.68, 1.0), keyTint, 0.62);
    vec3 f = mix(vec3(1.0, 0.58, 0.48), fillTint, 0.62);
    vec3 v = mix(vec3(0.68, 0.54, 1.0), 0.5 * (k + f), 0.45);

    if (lightMode) {
        vec3 base = vec3(0.955, 0.962, 0.992);
        vec3 pastelK = mix(vec3(0.62, 0.84, 1.0), k, 0.45);
        vec3 pastelF = mix(vec3(1.0, 0.74, 0.72), f, 0.45);
        vec3 pastelV = mix(vec3(0.82, 0.76, 1.0), v, 0.45);
        vec3 col = base;
        col = mix(col, pastelK, clamp(b1 * (0.58 + 0.14 * e), 0.0, 0.72));
        col = mix(col, pastelF, clamp(b2 * (0.52 + 0.12 * e), 0.0, 0.66));
        col = mix(col, pastelV, clamp(b3 * 0.44, 0.0, 0.56));
        col += vec3(0.06, 0.08, 0.10) * ribbon;
        return clamp(col, 0.0, 1.0);
    }
    return k * (b1 * (0.28 + 0.12 * e)) + f * (b2 * (0.24 + 0.10 * e)) + v * (b3 * 0.18 + ribbon * 0.55);
}

vec3 scene(vec2 q) {
    vec3 c = textureLod(nowArt, q, finish.x).rgb;
    if (phase < 1.0) c = mix(textureLod(prevArt, q, finish.x).rgb, c, phase);
    if (aurora) {
        if (lightMode) {
            c = mix(fluidWave(q), mix(vec3(0.96), c, 0.35), 0.22);
        } else {
            c = clamp(c * 0.76 + fluidWave(q) * 0.48, 0.0, 1.0);
        }
    }
    return c;
}

// Rounded rectangle distance and analytic outward gradient, in logical px.
vec3 shape(vec2 p, vec4 rect, float r) {
    vec2 h = .5 * rect.zw;
    vec2 a = p - rect.xy - h;
    vec2 d = abs(a) - h + r;
    vec2 outside = max(d, 0.);
    float l = length(outside);
    vec2 n = l > 0.0001 ? outside / l : (d.x > d.y ? vec2(1, 0) : vec2(0, 1));
    return vec3(sign(a) * n, l + min(max(d.x, d.y), 0.) - r);
}

// Smooth subtraction (a minus b) with analytic gradient blending for organic Fluid AI cutouts.
vec3 ssub(vec3 a, vec3 b, float k) {
    float h = clamp(0.5 - 0.5 * (a.z + b.z) / k, 0.0, 1.0);
    float d = mix(a.z, -b.z, h) + k * h * (1.0 - h);
    vec2 grad = mix(a.xy, -b.xy, h);
    float gl = length(grad);
    return vec3(grad / max(0.001, gl), d);
}

vec3 pairField(vec2 q) {
    float delta = aurora ? touch.y * (touch.x - .4) * 11. - touch.z * 7. : 0.;
    vec2 original = q;
    float x = q.x - linkData.x - delta;
    float h = home.w * .5;
    float gap = aurora ? min(55., h * .31) : min(50., h * .43);
    bool left = x < 0.;
    vec4 card = left ? vec4(1., 1., linkData.x - gap - 1., home.w - 2.)
                     : vec4(linkData.x + gap, 1., home.z - linkData.x - gap - 1., home.w - 2.);
    if (aurora) {
        if (left) card.z += delta;
        else { card.x += delta; card.z -= delta; }
        float u = clamp((q.x - card.x) / card.z, 0., 1.);
        float wave = u * (1. - u) * (1. - 2. * u) * h * .44;
        float local = left ? touch.y : touch.z;
        float dist = u - (left ? touch.x : .45);
        float pressure = local * 5.5 * max(0., 1. - dist * dist * 7.);
        q.y = h + (q.y - h) * (1. + (9. - pressure) / h) + wave * (.7 + .35 * local);
    }
    vec3 wall = shape(q, card, aurora ? min(h * (abs(x) < gap + card.z * .5 ? .35 : .71), card.z * .41) : min(46., h * .44));

    // Samsung Fluid AI: organic wave indentation on top-center of Hero card cradling the Wave AI orb.
    if (aurora && left && mood.z > 0.5 && card.z > 320.0) {
        vec2 orbCenter = vec2((linkData.x - 12.0) * 0.5, 27.0);
        vec2 ov = original - orbCenter;
        float ol = length(ov);
        float orbR = 30.0 + 3.0 * mood.y;
        vec3 orb = vec3(ov / max(0.001, ol), ol - orbR);
        wall = ssub(wall, orb, 26.0);
    }

    if (abs(x) >= gap + 20.) return wall;
    float extent = gap + 20.;
    float y = q.y - h;
    float f = abs(x) / extent;
    float throat = aurora ? mix(14., min(26., h * .225), linkData.z) + 1.5 * touch.y : mix(5., min(17., h * .16), linkData.z);
    float flare = h * (aurora ? .34 : .53);
    float bend = aurora ? f*f*(.58 + .42*f*f) : f*f;
    float slope = x * flare / (extent * extent) * (aurora ? 1.16 + 1.68*f*f : 2.);
    float inv = inversesqrt(1. + slope * slope);
    vec3 neck = vec3(-slope, sign(y), abs(y) - throat - bend * flare) * inv;
    // Smooth minimum with radius 24. The analytic normal avoids extra field samples.
    float a = clamp(.5 + .5 * (neck.z - wall.z) / 24., 0., 1.);
    vec2 grad = mix(neck.xy, wall.xy, a);
    float len = length(grad);
    vec2 n = grad / max(.001, len) * smoothstep(.12, .68, len);
    n *= smoothstep(.0, throat * .90, abs(y));
    float weight = 1. - smoothstep(gap - 4., extent, abs(x));
    return mix(wall, vec3(n, mix(neck.z, wall.z, a) - 24. * a * (1. - a)), weight);
}

vec3 material(vec2 n, float depth, float bevel, vec3 bg, bool panel) {
    if (depth >= bevel) {
        if (lightMode && aurora) {
            return mix(bg, vec3(0.985, 0.99, 1.0), panel ? 0.46 : 0.34);
        }
        return mix(bg, vec3(.72, .83, 1.), finish.y * (panel ? (aurora ? .14 : .18) : .08)) * (panel ? (aurora ? .88 : .76) : .96);
    }
    float t = clamp(1. - depth / bevel, 0., 1.);
    vec3 c = bg;
    if (t > 0.) {
        vec2 g = n * t;
        vec3 normal = vec3(g, sqrt(max(0., 1. - dot(g, g))));
        // Liquid Glass: stronger refractive index (1.50) and crisp RGB dispersion at the lens rim.
        float ior = aurora ? (1. / 1.50) : (1. / 1.47);
        vec3 ray = refract(vec3(0, 0, -1), normal, ior);
        float amp = min(panel ? (aurora ? 168. : 150.) : (aurora ? 132. : 116.), viewport.y * (panel ? .165 : .13));
        vec2 off = ray.xy / max(.24, -ray.z) * amp / viewport;
        float disp = aurora ? 0.11 : 0.08;
        c = vec3(scene(uv + off * (1.0 + disp)).r, scene(uv + off).g, scene(uv + off * (1.0 - disp)).b);
    }

    float key = max(dot(n, vec2(-.44, -.898)), 0.);
    float fill = max(dot(n, vec2(.62, .785)), 0.);
    float t2 = t * t, t4 = t2 * t2;
    float rim = t4 * t4 * t2 * dot(n, n);

    if (lightMode && aurora) {
        // Samsung Fluid AI light milky-acrylic glass with crisp white specular edge.
        c = mix(c, vec3(0.99, 0.995, 1.0), panel ? 0.42 : 0.30);
        float lip = (1. - smoothstep(.35, 2.2, depth)) * (.35 + .65 * key + .38 * fill);
        float glow = .18 * t2 * (key + .65 * fill);
        vec3 irid = mix(vec3(1.0), 0.5 + 0.5 * mix(keyTint, fillTint, fill), 0.35);
        return clamp(c + power * (irid * (rim * 0.45 + glow) + vec3(1.0) * lip * 0.58), 0.0, 1.0);
    }

    // Apple Liquid Glass dark crystal: preserve clarity, tint Fresnel rim from underlying pixels.
    c = mix(c, vec3(.72, .83, 1.), finish.y * (panel ? (aurora ? .14 : .18) : .08));
    if (panel) c *= (aurora ? .88 : .76);
    vec3 bgPick = mix(vec3(.88, .95, 1.), normalize(bg + vec3(0.08)), aurora ? 0.40 : 0.0);
    vec3 shine = bgPick * (.18 + .98 * key) + mix(vec3(.92, .62, .48), fillTint, 0.45) * fill;
    // Razor-sharp Fresnel lip + soft internal lens caustic.
    float lip = (panel || aurora) ? (1. - smoothstep(.35, 2.0, depth)) * (.18 + .74 * key + .46 * fill) : 0.;
    float glow = (panel || aurora) ? .26 * t2 * (key + .72 * fill) : 0.;
    return c + power * (shine * (rim + glow) + bgPick * lip + .13 * t2 * t * dot(n, n));
}

uniform float rimStrength;
uniform vec2 cropOrigin, cropSize;
// Sample across the capsule boundary along its SDF normal. Stay outside the controls.
void main() {
    if (rimStrength > 0.) {
        vec2 p = vec2(gl_FragCoord.x, viewport.y * dpi - gl_FragCoord.y) / dpi - dock.xy - dock.zw * .5;
        vec2 v = p - clamp(p, -dock.zw * .5 + radius.x, dock.zw * .5 - radius.x);
        float vl = length(v);
        float depth = radius.x - vl;
        float rimWidth = dock.w < 55. ? 4. : (dock.z > 320. ? 6. : 10.);
        if (depth < 0. || depth > rimWidth || vl < 0.0001) discard;
        vec2 n = (v / vl) * vec2(1., -1.);
        vec2 st = (gl_FragCoord.xy - cropOrigin) / cropSize;
        vec2 stepUV = n * dpi / cropSize;
        float edge = 1. - smoothstep(1., rimWidth, depth);
        vec2 ray = st + stepUV * (depth + 1.5 + 8.5 * edge * edge);
        vec3 base = texture(nowArt, st).rgb;
        // Subtle RGB chromatic dispersion on the bevel with the same 3 texture taps.
        vec3 bend = vec3(
            texture(nowArt, ray + stepUV * 0.85).r,
            texture(nowArt, ray).g,
            texture(nowArt, ray - stepUV * 0.85).b
        );
        float glint = pow(abs(dot(n, vec2(-.6, .8))), 4.);
        float specScale = lightMode ? 0.55 : 1.0;
        color = vec4(
            clamp(
                mix(base, bend, .44 * edge * rimStrength)
                + rimStrength * edge * specScale * (.06 + .40 * glint) * exp(-abs(depth - 1.) * .67),
                0., 1.
            ),
            1.
        );
        return;
    }
    vec2 p = uv * viewport;
    vec3 bg = scene(uv);
    color = vec4(bg, 1.);
    if (home.z > 0. && p.x >= home.x && p.x <= home.x + home.z) {
        vec2 q = p - home.xy;
        if (q.y >= 0. && q.y + linkData.y <= home.w + 20.) {
            q.y += linkData.y;
            float clearX = min(min(q.x, home.z - q.x), abs(q.x - linkData.x) - min(50., home.w * .215));
            if (!aurora && clearX > 47. && q.y >= 31. && q.y <= home.w - 31.) {
                color.rgb = mix(bg, vec3(.67, .78, 1.), .105) * .76;
                return;
            }
            vec3 field = pairField(q);
            float d = field.z;
            float shadowAmt = lightMode ? 0.075 : 0.22;
            float shadow = shadowAmt * (1. - smoothstep(0., 22., max(d, 0.))) * (.6 + .4 * field.y);
            shadow *= smoothstep(0., 15., min(q.x, home.z - q.x));
            color.rgb = bg * (1. - shadow);
            if (d < .5 / dpi) {
                float waist = 1. - smoothstep(8., 64., abs(q.x - linkData.x - (aurora ? touch.y * (touch.x - .4) * 11. - touch.z * 7. : 0.)));
                vec3 mat = material(field.xy, max(0., -d), mix(aurora ? 36. : 30., 12., waist), bg, true);
                if (aurora) {
                    float u = q.x / home.z, v = q.y / home.w;
                    vec2 halo = vec2((u - .29) * 8., (v - .65 + u * .46) * 6.);
                    if (lightMode) {
                        mat += mix(vec3(.08, .05, .02), fillTint * 0.14, 0.5) * exp(-dot(halo, halo));
                        mat += vec3(.03, .04, .06) * (1. - v);
                    } else {
                        mat += mix(vec3(.32, .14, .09), fillTint * 0.34, 0.45) * exp(-dot(halo, halo));
                        mat += mix(vec3(.04, .08, .15), keyTint * 0.14, 0.45) * (1. - v);
                        float spec = 1. - smoothstep(0., .16, abs(q.x / linkData.x - touch.x));
                        mat += vec3(.18, .28, .48) * spec * max(touch.y, 0.) * (1. - v) * (1. - v);
                    }
                    // Subtle glossy highlight across the metaball bridge neck.
                    mat += (lightMode ? vec3(0.06) : vec3(0.08, 0.11, 0.16)) * waist * linkData.z * power;
                }
                color.rgb = mix(color.rgb, mat, clamp(.5 - d * dpi, 0., 1.));
            }
            return;
        }
        if (q.y < 0. && q.x < linkData.w) {
            vec3 tab = shape(q, vec4(0., -62., linkData.w, 46.), 23.);
            if (tab.z < 0.) color.rgb = mix(bg, material(tab.xy, -tab.z, 15., bg, false), (aurora ? .72 : .54) * smoothstep(0., 1., -tab.z));
            return;
        }
    }
    if (p.y < dock.y - 30. && p.x > nav.x + nav.z) return;
    bool join = pulse > .001 && abs(p.x - dock.x - 43.) < 44. && abs(p.y - dock.y) < 30.;
    bool bottom = (p.y >= dock.y && (!aurora || p.x >= dock.x)) || join;
    vec4 rect = bottom ? dock : nav;
    if (rect.z <= 0.) return;
    if (!join && (any(lessThan(p, rect.xy)) || any(greaterThan(p, rect.xy + rect.zw)))) return;
    float r = bottom ? radius.x : radius.y;
    vec2 inside = min(p - rect.xy, rect.xy + rect.zw - p);
    if (!join && min(inside.x, inside.y) > r && !aurora) return;
    vec3 s = shape(p, rect, r);
    if (join) {
        vec2 v = p - (dock.xy + vec2(43., 26. - pulse * 21.));
        float l = length(v), drop = l - 15.;
        const float k = 18.;
        float h = clamp(.5 + .5 * (drop - s.z) / k, 0., 1.);
        s.z = mix(drop, s.z, h) - k * h * (1. - h);
        vec2 n = mix(v / max(.001, l), s.xy, h);
        s.xy = n / max(.001, length(n));
    }
    float depth = -s.z, bevel = min(aurora ? 34. : 30., r * .92);
    if (depth <= 0.) return;
    // The material already converges to the inner tint as the normal flattens.
    // Fading it back to the raw background there creates a dark inset ring.
    if (bevel <= 0.) return;
    float coverage = smoothstep(0., 1. / max(dpi, .5), depth);
    vec3 innerTint = material(s.xy, bevel, bevel, bg, false);
    if (depth >= bevel) {
        if (aurora) color.rgb = innerTint;
        return;
    }
    vec3 glass = material(s.xy, depth, bevel, bg, false);
    vec3 core = aurora ? innerTint : bg;
    color.rgb = mix(bg, mix(core, glass, smoothstep(0., 3., bevel - depth)), coverage);
}
