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
use materialcraft_core::Value;

/// Intensity is in pixels at this side length, as for the other blurs
const BASE_RESOLUTION: f32 = 256.0;
/// Taps on each side of a pixel before longer segments space them wider than a pixel apart
const MAX_SIDE_TAPS: f32 = 128.0;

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

    // Half the segment at full intensity, in pixels: Stretch scales each axis by its own side, Square by the shorter
    let [width, height] = target.map(|side| side as f32);
    let stretched = target[0] != target[1] && context.vars.get("$pixelratio").and_then(Value::as_i32) == Some(0);
    let half_extent = |side: f32| context.f("intensity").max(0.0) * side / BASE_RESOLUTION * 0.5;
    let [extent_x, extent_y] = if stretched { [half_extent(width), half_extent(height)] } else { [half_extent(width.min(height)); 2] };
    // Clockwise turns from horizontal, with y pointing down
    let reach = [radians.cos() * extent_x, radians.sin() * extent_y];
    let full_radius = reach[0].hypot(reach[1]);
    let direction = if full_radius > 0.0 { reach.map(|component| component / full_radius) } else { [1.0, 0.0] };

    Ok(vec![Image::generate(context.w, context.h, image.kind(), |x, y| {
        let (u, v) = ((x as f32 + 0.5) / width, (y as f32 + 0.5) / height);
        let amount = match &map {
            Some((map, _)) if [map.width(), map.height()] == target => map.get_gray(i64::from(x), i64::from(y), false),
            Some((map, map_format)) => crate::texture_sampler::sample(map, [u, v], tiling, *map_format, None)[0],
            None => 1.0,
        };

        // Taps sit a pixel apart until there are too many, then spread evenly over the segment
        let radius = full_radius * amount.clamp(0.0, 1.0);
        let step = (radius / MAX_SIDE_TAPS).max(1.0);
        let radius_in_steps = radius / step;
        let side_taps = (radius_in_steps - 0.5).ceil().max(0.0) as i32;
        if side_taps == 0 {
            return crate::texture_sampler::sample(&image, [u, v], tiling, format, None);
        }

        let mut sum = [0.0f32; 4];
        let mut total_weight = 0.0;
        for i in -side_taps..=side_taps {
            // Each tap weighs the part of the segment nearest to it, so the average changes smoothly with the length
            let weight = (radius_in_steps.min(i as f32 + 0.5) - (-radius_in_steps).max(i as f32 - 0.5)).max(0.0);
            if weight == 0.0 {
                continue;
            }

            let t = i as f32 * step;
            let uv = [direction[0].mul_add(t / width, u), direction[1].mul_add(t / height, v)];
            let texel = crate::texture_sampler::sample(&image, uv, tiling, format, None);
            for (channel_sum, channel) in sum.iter_mut().zip(texel) {
                *channel_sum += channel * weight;
            }
            total_weight += weight;
        }
        sum.map(|channel_sum| channel_sum / total_weight)
    })])
}
