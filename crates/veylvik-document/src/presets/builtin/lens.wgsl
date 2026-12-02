// slider x 0 1 0.5
// slider y 0 1 0.5
// slider mass 0 0.5 0.12
// slider shadow 0 1 0.8
// slider disk 0 8 1.5
// slider tilt 0.02 1 0.12
// slider spin 0 4 0.5
// slider beaming 0 1 0.6
// slider repeat_after 0 60 8
// colour disk_colour 1 0.45 0.12

// A black hole between the camera and the picture, as light bends round a mass: each
// point is lit from where the mass bends its light from (a thin lens: the picture
// behind is moved away from the middle by the square of the Einstein radius over the
// distance), so whatever lies straight behind spreads into a ring and things near it are
// seen twice. Mass is that Einstein radius as a share of the frame's height, x and y
// place it (fractions of the frame), Shadow is the dark middle as a share of the radius
// (0 for a lens with no shadow, as a galaxy's). Disk adds a glowing accretion disk:
// its brightness, how open we see it (Tilt: 0 edge-on, 1 face-on), how fast its
// streaks turn (Spin, turns a second at its inner edge, slower outwards), and how much
// brighter its side coming towards us is (Beaming). Its far half is bent up over and
// under the shadow, as such disks are seen; its near half passes in front. Inner parts
// turn faster than outer ones, so the streaks never repeat by themselves: Repeat after (seconds,
// 0 never) cross-fades them so they repeat that often without a jump.

fn hash2(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}
fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash2(i), hash2(i + vec2<f32>(1.0, 0.0)), s.x),
               mix(hash2(i + vec2<f32>(0.0, 1.0)), hash2(i + vec2<f32>(1.0, 1.0)), s.x), s.y);
}
// The disk's streaks at a point of its plane, `seconds` into its turning.
fn streaks_at(d: vec2<f32>, r: f32, inner: f32, seconds: f32) -> f32 {
    let turned = atan2(d.y, d.x) + u.spin * seconds * 6.2831853 * pow(inner / r, 1.5);
    return 0.55 + 0.45 * noise2(vec2<f32>(turned * 6.0 / 3.1415927, r * 9.0))
        * (0.6 + 0.4 * noise2(vec2<f32>(turned * 22.0 / 3.1415927, r * 31.0)));
}
// The disk's light at a point of its plane (`d`, in Einstein radii), hottest and
// brightest at its inner edge, streaked along its turn.
fn disk_light(d: vec2<f32>, inner: f32, outer: f32) -> vec4<f32> {
    let r = length(d);
    if r < inner || r > outer {
        return vec4<f32>(0.0);
    }
    let t = (r - inner) / (outer - inner);
    let edge = smoothstep(0.0, 0.08, t) * (1.0 - smoothstep(0.75, 1.0, t));
    // Inner parts turn faster (as orbits do), so the streaks shear. With a loop, the
    // pattern of this lap fades into the one a loop earlier, so the end meets the start.
    var streaks = streaks_at(d, r, inner, time);
    if u.repeat_after > 0.0 {
        let into = time - floor(time / u.repeat_after) * u.repeat_after;
        let share = into / u.repeat_after;
        streaks = mix(streaks_at(d, r, inner, into), streaks_at(d, r, inner, into - u.repeat_after), share);
    }
    // The side turning towards us (the left, as it turns anticlockwise seen from above).
    let towards = 1.0 + u.beaming * (-d.x / max(r, 1e-4));
    let hot = vec3<f32>(1.6, 1.35, 1.1);
    let colour = mix(hot, u.disk_colour, smoothstep(0.0, 0.7, t));
    let strength = u.disk * edge * streaks * towards * pow(1.0 - t, 1.2);
    return vec4<f32>(colour * strength, min(strength, 1.0));
}

fn shade(at: vec2<f32>) -> vec4<f32> {
    let middle = vec2<f32>(u.x, u.y) * size;
    let unit = size.y;
    let theta = (at - middle) / unit;
    let r = length(theta);
    let einstein = max(u.mass, 1e-4);
    // Where the light reaching this point comes from behind the mass.
    var beta = theta;
    if r > 1e-5 {
        beta = theta - einstein * einstein * theta / (r * r);
    }
    var colour = image(middle + beta * unit);
    // The disk, in Einstein radii, seen at a tilt: its plane's depth axis squeezed.
    let tilt = max(u.tilt, 0.02);
    let inner = 1.15;
    let outer = 3.2;
    if u.disk > 0.0 {
        // All of its light is bent round the mass: the far half rises over and under the
        // shadow, and the near half's bent light makes the thin ring just round it.
        let bent = vec2<f32>(beta.x, beta.y / tilt) / einstein;
        let light = disk_light(bent, inner, outer);
        colour = vec4<f32>(colour.rgb * (1.0 - light.a) + light.rgb, max(colour.a, light.a));
    }
    // Nothing comes back out of the shadow.
    let hole = u.shadow * einstein;
    if hole > 0.0 {
        let dark = 1.0 - smoothstep(hole * 0.96, hole * 1.04, r);
        colour = vec4<f32>(colour.rgb * (1.0 - dark), max(colour.a, dark));
    }
    if u.disk > 0.0 {
        // The near half passes in front of everything, as it is.
        let near = vec2<f32>(theta.x, theta.y / tilt) / einstein;
        if near.y >= 0.0 {
            // The near half, seen straight, in front of the shadow; a disk has some
            // thickness, so it thins out towards its middle line.
            let thickness = smoothstep(0.0, 0.35, near.y);
            let light = disk_light(near, inner, outer) * thickness;
            colour = vec4<f32>(colour.rgb * (1.0 - light.a) + light.rgb, max(colour.a, light.a));
        }
    }
    return colour;
}
