//! Motion blur: a per-pixel directional blur whose length follows an intensity map.
//!
//! This is MaterialCraft's own design. Each pixel averages the input along a straight segment
//! centred on it, the textbook per-pixel "vector" motion blur (GPU Gems 3, chapter 27, "Motion
//! Blur as a Post-Processing Effect"; the Blender manual's Vector Blur node), with the motion
//! vector here given by the Angle and by Intensity scaled by the map instead of by velocities.
//! It loads the SBS `motionblur` filter, whose exact behaviour is not publicly documented, so a
//! result can differ from other implementations of that filter.

use super::ATOMIC;
use super::input_resize::sampled_input;
use crate::{CookContext, CookResult, NodeDefinition, node};
use craft_texture::Image;

/// Intensity is in pixels at this side length, as for the other blurs
const BASE_RESOLUTION: f32 = 256.0;
/// Samples along the longest segment; longer segments space their samples wider
const MAX_SAMPLES: usize = 256;

pub(super) fn definition() -> NodeDefinition {
    node("motion_blur", "Motion blur", ATOMIC)
        .desc("Blurs along one direction, by a length that an intensity map scales per pixel.")
        .atomic()
        .any_in("input", "Input")
        .gray_in("intensity_input", "Intensity map")
        .float("intensity", "Intensity", 10.0, 0.0, 64.0)
        .angle("angle", "Angle", 0.0)
        .any_out()
        .cook(motion_blur)
}

fn motion_blur(context: &CookContext) -> CookResult {
    let target = [context.w, context.h].map(|side| side.clamp(1, craft_texture::MAX_SIDE));
    let tiling = context.tiling_axes();
    let (image, format) = sampled_input(context, 0);
    // Without a map every pixel blurs by the full Intensity
    let map = context.input(1).map(|_| sampled_input(context, 1)).map(|(map, map_format)| (map.to_gray(), map_format));

    let radians = context.f("angle") * std::f32::consts::TAU;
    if !radians.is_finite() {
        return Err("motion blur angle exceeds the finite radian range".into());
    }
    let [width, height] = target.map(|side| side as f32);
    let shorter = width.min(height);
    // Half the segment, in pixels at full intensity
    let reach = context.f("intensity").max(0.0) * shorter / BASE_RESOLUTION * 0.5;
    // Clockwise turns from horizontal, with y pointing down
    let direction = [radians.cos(), radians.sin()];

    Ok(vec![Image::generate(context.w, context.h, image.kind(), |x, y| {
        let (u, v) = ((x as f32 + 0.5) / width, (y as f32 + 0.5) / height);
        let amount = match &map {
            Some((map, _)) if [map.width(), map.height()] == target => map.get_gray(i64::from(x), i64::from(y), false),
            Some((map, map_format)) => crate::texture_sampler::sample(map, [u, v], tiling, *map_format, None)[0],
            None => 1.0,
        };
        let half = reach * amount.clamp(0.0, 1.0);
        if half < 0.5 {
            return crate::texture_sampler::sample(&image, [u, v], tiling, format, None);
        }

        // An odd count keeps a sample on the pixel itself
        let samples = ((half * 2.0).ceil() as usize | 1).min(MAX_SAMPLES - 1) | 1;
        let mut sum = [0.0f32; 4];
        for index in 0..samples {
            let t = (index as f32 / (samples - 1) as f32).mul_add(2.0, -1.0) * half;
            let uv = [direction[0].mul_add(t / width, u), direction[1].mul_add(t / height, v)];
            let texel = crate::texture_sampler::sample(&image, uv, tiling, format, None);
            for (total, channel) in sum.iter_mut().zip(texel) {
                *total += channel;
            }
        }
        sum.map(|total| total / samples as f32)
    })])
}
