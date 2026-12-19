use super::capsule_segment::CapsuleSegment;

pub(crate) struct CapsuleRaster {
    segments: Vec<CapsuleSegment>,
    radius: f32,
    sampling: [f32; 4],
    grid_side: usize,
    cell_size: [f32; 2],
    bins: Vec<Vec<u32>>,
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
        let reach = [radius * a.hypot(c) + 0.5, radius * b.hypot(d) + 0.5];
        let grid_side = ((w.max(h) as f32 / (reach[0].max(reach[1]) * 4.0).max(8.0)) as usize).clamp(1, 128);
        let size = [w.max(1) as f32, h.max(1) as f32];
        let cell_size = size.map(|side| side / grid_side as f32);
        let mut raster = CapsuleRaster { segments: Vec::new(), radius, sampling, grid_side, cell_size, bins: vec![Vec::new(); grid_side * grid_side] };
        // Cap all bin indices together at 64 MiB. A long diagonal can touch every cell.
        let mut remaining_entries = 1_usize << 24;
        for segment in segments {
            if !segment.start.iter().chain(&segment.end).all(|v| v.is_finite()) {
                continue;
            }

            // Bin every periodic copy intersecting the canvas. A long stroke can cover
            // the same pixel in several periods, including one far from its start.
            let periods = |axis: usize| {
                if !tile {
                    return 0..=0;
                }
                let (start, end) = (segment.start[axis], segment.end[axis]);
                let first = ((start.min(end) - reach[axis]) / size[axis]).floor() as i64;
                let last = ((start.max(end) + reach[axis]) / size[axis]).floor() as i64;
                first..=last
            };
            for y in periods(1) {
                for x in periods(0) {
                    let shift = |[px, py]: [f32; 2]| [px - x as f32 * size[0], py - y as f32 * size[1]];
                    let copy = CapsuleSegment { start: shift(segment.start), end: shift(segment.end), weight: segment.weight };
                    raster.insert(copy, reach, max_bin, &mut remaining_entries)?;
                }
            }
        }
        Some(raster)
    }

    fn insert(&mut self, segment: CapsuleSegment, reach: [f32; 2], max_bin: usize, remaining_entries: &mut usize) -> Option<()> {
        // Bound the allocation even for huge tiled transforms on the CPU path.
        const MAX_COPIES: usize = 1 << 20;
        if self.segments.len() == MAX_COPIES {
            return None;
        }
        let span = |axis: usize| {
            let (start, end) = (segment.start[axis], segment.end[axis]);
            let first = ((start.min(end) - reach[axis]) / self.cell_size[axis]).floor() as i64;
            let last = ((start.max(end) + reach[axis]) / self.cell_size[axis]).floor() as i64;
            first.max(0)..=last.min(self.grid_side as i64 - 1)
        };
        let xs = span(0);
        let ys = span(1);
        let entries = xs.clone().count() * ys.clone().count();
        *remaining_entries = remaining_entries.checked_sub(entries)?;
        let index = self.segments.len() as u32;
        self.segments.push(segment);
        for gy in ys {
            for gx in xs.clone() {
                let bin = &mut self.bins[gy as usize * self.grid_side + gx as usize];
                if bin.len() >= max_bin {
                    return None;
                }
                bin.push(index);
            }
        }
        Some(())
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
            let [px, py] = self.glyph_vector(x - segment.start[0], y - segment.start[1]);
            let [dx, dy] = self.glyph_vector(segment.end[0] - segment.start[0], segment.end[1] - segment.start[1]);
            let t = ((px * dx + py * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
            let (ex, ey) = (px - dx * t, py - dy * t);
            let distance = (ex * ex + ey * ey).sqrt();
            // The gradient of glyph distance is the transposed sampling matrix
            // times the unit normal. Divide by its length for a one-pixel fringe.
            let [a, b, c, d] = self.sampling;
            let (nx, ny) = if distance > 0.0 {
                (ex, ey)
            } else if dx != 0.0 || dy != 0.0 {
                (-dy, dx)
            } else {
                (1.0, 0.0)
            };
            let (gx, gy) = (a * nx + b * ny, c * nx + d * ny);
            let scale = ((nx * nx + ny * ny) / (gx * gx + gy * gy).max(1e-30)).sqrt();
            best = best.max(((self.radius - distance) * scale + 0.5).clamp(0.0, 1.0) * segment.weight);
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiled_coverage_includes_long_strokes_and_distant_periods() {
        let identity = [1.0, 0.0, 0.0, 1.0];
        let raster =
            |start, end| CapsuleRaster::try_new(vec![CapsuleSegment { start, end, weight: 1.0 }], 5.0, [100, 100], true, 512, identity, identity).unwrap();
        let horizontal = raster([0.0, 50.0], [150.0, 50.0]);
        assert_eq!(horizontal.coverage(60.0, 50.0), 1.0);
        assert_eq!(horizontal.coverage(60.0, 56.0), 0.0);
        let diagonal = raster([0.0, 0.0], [350.0, 70.0]);
        assert_eq!(diagonal.coverage(40.0, 68.0), 1.0);
        assert!(diagonal.text_geometry().is_some());
    }

    #[test]
    fn a_subpixel_stroke_retains_a_one_pixel_fringe() {
        let segment = CapsuleSegment { start: [120.0, 128.0], end: [136.0, 128.0], weight: 1.0 };
        let raster = CapsuleRaster::try_new(vec![segment], 2.8, [256, 256], false, 512, [0.1, 0.0, 0.0, 0.1], [10.0, 0.0, 0.0, 10.0]).unwrap();
        for y in [127.5, 128.5] {
            assert!((raster.coverage(128.5, y) - 0.28).abs() < 1e-5);
        }
        assert_eq!(raster.coverage(128.5, 129.5), 0.0);
    }
}
