// the dark wash behind a popup in a screen corner: an uneven pool of dark, like ink let into wet
// paper. it is dense over the text and eases out to nothing before the rectangle's edges
//
// values[0] is the color and its opacity
// values[1] is the corner it sits in (x, y, each 0 or 1), then the text's width and height from there
// values[2] is how far the outline wanders in pixels, how big its lobes are, its seed, and its roundness

fn scatter(cell: vec2<f32>) -> f32 {
    let mixed = fract(vec3<f32>(cell.xyx) * 0.1031);
    let folded = mixed + dot(mixed, mixed.yzx + 33.33);

    return fract((folded.x + folded.y) * folded.z);
}

// random values on a grid, blended so smoothly that no crease shows as a band
fn lobes(point: vec2<f32>) -> f32 {
    let cell = floor(point);
    let within = point - cell;
    let blend = within * within * within * (within * (within * 6.0 - 15.0) + 10.0);

    let above = mix(scatter(cell), scatter(cell + vec2<f32>(1.0, 0.0)), blend.x);
    let below = mix(
        scatter(cell + vec2<f32>(0.0, 1.0)),
        scatter(cell + vec2<f32>(1.0, 1.0)),
        blend.x,
    );

    return mix(above, below, blend.y);
}

// from -1 to 1: big lobes with smaller ones on them
fn wander(point: vec2<f32>) -> f32 {
    return (lobes(point) * 0.85 + lobes(point * 2.3 + 17.0) * 0.15) * 2.0 - 1.0;
}

// how far out a point is on a rounded corner of this size: 1 on its outline
fn out(point: vec2<f32>, extent: vec2<f32>, roundness: f32) -> f32 {
    let part = pow(max(point, vec2<f32>(0.0)) / extent, vec2<f32>(roundness));

    return pow(part.x + part.y, 1.0 / roundness);
}

@fragment
fn main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let color = values[0];
    let corner = values[1].xy;
    // never zero, since all of these are divided by
    let text = max(values[1].zw, vec2<f32>(1.0));
    let sway = values[2].x;
    let scale = max(values[2].y, 1.0);
    let seed = values[2].z;
    let roundness = max(values[2].w, 1.0);

    // pixels from the corner, then the same point pushed about, so every outline bends with it
    let away = abs(uv - corner) * size;
    let place = away / scale + seed;
    let bent = away + sway * vec2<f32>(wander(place), wander(place + 41.0));

    // the dense part's outline holds the text; the far one stays a sway inside the edges, so
    // the rectangle never cuts the fade wherever the outline wanders
    let core = out(bent, text * pow(2.0, 1.0 / roundness), roundness);
    let far = out(bent, max(size - sway, text * 1.5), 2.0);

    // 0 on the dense outline and 1 on the far one, evenly along the way between them
    let passed = max(1.0 - 1.0 / max(core, 0.0001), 0.0);
    let ahead = max(1.0 / max(far, 0.0001) - 1.0, 0.0);
    let along = clamp(passed / max(passed + ahead, 0.0001), 0.0, 1.0);
    let eased = along * along * along * (along * (along * 6.0 - 15.0) + 10.0);

    // under a step of one 8 bit level, so the long fade doesn't show as contours
    let grain = (scatter(floor(away)) - 0.5) / 255.0;
    let strength = color.a * (1.0 - eased);

    return vec4<f32>(color.rgb, strength + grain * step(0.004, strength));
}
