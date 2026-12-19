// Text strokes share the CPU's spatial bins. Each entry points at the
// segment start, delta, squared length and reciprocal squared length.
fn text_coverage(position: vec2f) -> f32 {
    let cell_size = bitcast<vec2f>(vec2u(b[0], b[1]));
    let radius = bitcast<f32>(b[2]);
    let side = b[3];
    let cell = min(vec2u(position / cell_size), vec2u(side - 1u));
    let sampling = bitcast<vec4f>(vec4u(b[4], b[5], b[6], b[7]));
    let bin = 8u + cell.y * side + cell.x;
    var best = 0.0;
    let end = min(b[bin + 1u], arrayLength(&b));
    for (var entry = b[bin]; entry < end; entry++) {
        let index = b[entry];
        let start = bitcast<vec2f>(vec2u(b[index], b[index + 1u]));
        let delta = bitcast<vec2f>(vec2u(b[index + 2u], b[index + 3u]));
        var p = position - start;
        // Periodic copies are already in the shared spatial bins.
        let transformed_x = fma(sampling.xy, vec2f(p.x), vec2f(0.0));
        let transformed_y = fma(sampling.zw, vec2f(p.y), vec2f(0.0));
        p = transformed_x + transformed_y;
        let length_squared = bitcast<f32>(b[index + 4u]);
        let inverse = bitcast<f32>(b[index + 5u]);
        let products = fma(p, delta, vec2f(0.0));
        let numerator = products.x + products.y;
        let estimate = numerator * inverse;
        // Correct reciprocal multiplication before clamping to the endpoints.
        let error = fma(-estimate, length_squared, numerator);
        let t = clamp(fma(error, inverse, estimate), 0.0, 1.0);
        let d = p - fma(delta, vec2f(t), vec2f(0.0));
        let squared = fma(d, d, vec2f(0.0));
        let distance_to_stroke = sqrt(squared.x + squared.y);
        // Convert glyph distance to output pixels along the edge normal.
        var normal = d;
        if distance_to_stroke == 0.0 {
            normal = select(vec2f(-delta.y, delta.x), vec2f(1.0, 0.0), all(delta == vec2f(0.0)));
        }
        let gradient = vec2f(dot(sampling.xy, normal), dot(sampling.zw, normal));
        let scale = sqrt(dot(normal, normal) / max(dot(gradient, gradient), 1e-30));
        best = max(best, (radius - distance_to_stroke) * scale + 0.5);
        if best >= 1.0 { return 1.0; }
    }
    return best;
}

fn text_pixel(pos: vec2u, i: u32) -> vec4f {
    let background = raster_background(i);
    let ink = text_coverage(vec2f(pos) + 0.5);
    return fma(vec4f(1.0 - ink), background, vec4f(ink));
}
