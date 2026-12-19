use super::capsule_segment::CapsuleSegment;

pub(crate) struct CapsuleRaster {
    segments: Vec<CapsuleSegment>,
    radius: f32,
    sampling: [f32; 4],
    grid_side: usize,
    cell_size: [f32; 2],
    bins: Vec<Vec<u32>>,
    image_size: [f32; 2],
    tile: bool,
}

impl CapsuleRaster {
    pub fn try_new(
        segments: Vec<CapsuleSegment>,
        radius: f32,
        [w, h]: [u32; 2],
        tile: bool,
        max_bin: usize,
        drawing: [f32; 4],
        sampling: [f32; 4],
    ) -> Option<Self> {
        let radius = if radius.is_finite() { radius.max(0.0) } else { 0.0 };
        // Convert the normalized canvas transforms to pixel coordinates
        let aspect = w.max(1) as f32 / h.max(1) as f32;
        let pixels = |[a, b, c, d]: [f32; 4]| [a, b / aspect, c * aspect, d];
        let sampling = pixels(sampling);
        let [a, b, c, d] = pixels(drawing);

        // A transformed round cap extends by the length of each row of the drawing matrix
        let reach = (radius + 0.5) * a.hypot(c).max(b.hypot(d));
        let grid_side = ((w.max(h) as f32 / (reach * 4.0).max(8.0)) as usize).clamp(1, 128);
        let cell_size = [w as f32 / grid_side as f32, h as f32 / grid_side as f32];
        let mut bins: Vec<Vec<u32>> = vec![Vec::new(); grid_side * grid_side];
        for (index, segment) in segments.iter().enumerate() {
            if !segment.start.iter().chain(&segment.end).all(|v| v.is_finite()) {
                continue;
            }
            let span = |start: f32, end: f32, cell: f32| {
                let first = ((start.min(end) - reach) / cell).floor() as i64;
                let last = ((start.max(end) + reach) / cell).floor() as i64;
                let limit = grid_side as i64 - 1;
                if tile { (first, last.min(first.saturating_add(limit))) } else { (first.max(0), last.min(limit)) }
            };

            let ((x0, x1), (y0, y1)) = (span(segment.start[0], segment.end[0], cell_size[0]), span(segment.start[1], segment.end[1], cell_size[1]));
            for gy in y0..=y1 {
                for gx in x0..=x1 {
                    if let Some(b) = bins.get_mut(gy.rem_euclid(grid_side as i64) as usize * grid_side + gx.rem_euclid(grid_side as i64) as usize) {
                        if b.len() >= max_bin {
                            return None;
                        }

                        b.push(index as u32);
                    }
                }
            }
        }
        Some(CapsuleRaster { segments, radius, sampling, grid_side, cell_size, bins, image_size: [w as f32, h as f32], tile })
    }

    /// Compare distances in the original glyph space, where the pen has a circular tip
    fn glyph_vector(&self, x: f32, y: f32) -> [f32; 2] {
        let [a, b, c, d] = self.sampling;
        [a * x + c * y, b * x + d * y]
    }

    /// Pack the built-in font's unit-weight strokes for text.wgsl. Each bin
    /// spans two adjacent offsets and contains word addresses of segment data.
    pub fn text_geometry(&self) -> Option<Vec<u32>> {
        let header = 8 + self.bins.len() + 1;
        let segments = header + self.bins.iter().map(Vec::len).sum::<usize>();
        const STRIDE: usize = 6;
        let mut words = Vec::with_capacity(segments + STRIDE * self.segments.len());
        words.extend([self.cell_size[0].to_bits(), self.cell_size[1].to_bits(), self.radius.to_bits(), self.grid_side as u32]);
        words.extend(self.sampling.map(f32::to_bits));
        let mut offset = header;
        words.push(offset as u32);
        for bin in &self.bins {
            offset += bin.len();
            words.push(offset as u32);
        }
        for &index in self.bins.iter().flatten() {
            words.push(u32::try_from(segments + index as usize * STRIDE).ok()?);
        }
        for segment in &self.segments {
            // Beyond this range subpixel distances cannot be represented
            if !segment.start.iter().chain(&segment.end).all(|v| v.abs() < 16_777_216.0) {
                return None;
            }

            let [x, y] = segment.start;
            let [dx, dy] = self.glyph_vector(segment.end[0] - x, segment.end[1] - y);
            let length_squared = (dx * dx + dy * dy).max(1e-12);
            words.extend([x, y, dx, dy, length_squared, length_squared.recip()].map(f32::to_bits));
        }
        Some(words)
    }

    /// Coverage (0..1, the strongest segment's weight) at pixel coordinates `(x, y)`
    pub fn coverage(&self, x: f32, y: f32) -> f32 {
        let (gx, gy) = (((x / self.cell_size[0]) as usize).min(self.grid_side - 1), ((y / self.cell_size[1]) as usize).min(self.grid_side - 1));
        let mut best = 0.0f32;
        for &index in self.bins.get(gy * self.grid_side + gx).into_iter().flatten() {
            let Some(segment) = self.segments.get(index as usize) else { continue };
            let (mut px, mut py) = (x - segment.start[0], y - segment.start[1]);
            if self.tile {
                px -= (px / self.image_size[0]).round() * self.image_size[0];
                py -= (py / self.image_size[1]).round() * self.image_size[1];
            }
            let [px, py] = self.glyph_vector(px, py);
            let [dx, dy] = self.glyph_vector(segment.end[0] - segment.start[0], segment.end[1] - segment.start[1]);
            let t = ((px * dx + py * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
            let d = ((px - dx * t).powi(2) + (py - dy * t).powi(2)).sqrt();
            best = best.max((self.radius - d + 0.5).clamp(0.0, 1.0) * segment.weight);
        }
        best
    }
}
