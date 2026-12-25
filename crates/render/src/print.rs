//! Pictures printed on things: packaging, posters, signs and screens. Each is a square drawn here with shapes and letters, and
//! shown by `Surface::Print` wherever a vertex says (see `MeshData::add_print`).

use crate::lettering::{advance, letter, text_width};
use glam::{Vec2, Vec3};
use rayon::prelude::*;

/// Texels each way.
pub const SIDE: usize = 256;
/// Halvings down to a single texel.
pub(crate) const LEVELS: u32 = 9;

/// A picture `SIDE` texels square. Places on it run from (0, 0) at the top left to (1, 1), and sizes are shares of its side.
#[derive(Clone)]
pub struct Print {
    /// Red, green, blue as they're seen on a screen, and how much of what it's printed on it hides.
    texels: Vec<[u8; 4]>,
}

fn encode(c: f32) -> f32 {
    if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

fn decode(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

impl Print {
    /// All one colour, as light (linear), like a `Material`'s.
    pub fn plain(color: Vec3) -> Print {
        let mut print = Print::clear();
        print.rect(Vec2::ZERO, Vec2::ONE, color);
        print
    }

    /// Nothing printed yet: what it's put on shows through.
    pub fn clear() -> Print {
        Print { texels: vec![[255, 255, 255, 0]; SIDE * SIDE] }
    }

    /// Lays `color` over the texels from `low` to `high`, as much of it at each place as `covers` says.
    pub fn paint(&mut self, low: Vec2, high: Vec2, color: Vec3, covers: impl Fn(Vec2) -> f32) {
        let ink = color.to_array().map(|c| encode(c.clamp(0.0, 1.0)) * 255.0);
        let first = (low * SIDE as f32).floor().max(Vec2::ZERO).as_uvec2();
        let last = (high * SIDE as f32).ceil().clamp(Vec2::ZERO, Vec2::splat(SIDE as f32)).as_uvec2();
        for y in first.y..last.y {
            for x in first.x..last.x {
                let share = covers((Vec2::new(x as f32, y as f32) + 0.5) / SIDE as f32).clamp(0.0, 1.0);
                if share <= 0.0 {
                    continue;
                }
                let texel = &mut self.texels[y as usize * SIDE + x as usize];
                // what's under it counts only for as much of it as there is
                let (over, under) = (share, texel[3] as f32 / 255.0 * (1.0 - share));
                for (channel, ink) in texel.iter_mut().zip(ink) {
                    *channel = ((ink * over + *channel as f32 * under) / (over + under)).round() as u8;
                }
                texel[3] = ((over + under) * 255.0).round() as u8;
            }
        }
    }

    pub fn rect(&mut self, low: Vec2, high: Vec2, color: Vec3) {
        let edge = SIDE as f32;
        self.paint(low, high, color, |p| ((p - low).min(high - p) * edge + 0.5).clamp(Vec2::ZERO, Vec2::ONE).min_element());
    }

    /// A rectangle with its corners rounded off.
    pub fn round_rect(&mut self, low: Vec2, high: Vec2, radius: f32, color: Vec3) {
        let (middle, half) = ((low + high) * 0.5, (high - low) * 0.5 - radius);
        self.paint(low, high, color, |p| {
            let out = ((p - middle).abs() - half).max(Vec2::ZERO).length() - radius;
            0.5 - out * SIDE as f32
        });
    }

    pub fn ellipse(&mut self, middle: Vec2, half: Vec2, color: Vec3) {
        self.paint(middle - half, middle + half, color, |p| {
            let from = (p - middle) / half;
            0.5 - (from.length() - 1.0) * half.min_element() * SIDE as f32
        });
    }

    /// A shape with straight sides, its corners in order.
    pub fn polygon(&mut self, corners: &[Vec2], color: Vec3) {
        let low = corners.iter().fold(Vec2::ONE, |a, &b| a.min(b));
        let high = corners.iter().fold(Vec2::ZERO, |a, &b| a.max(b));
        self.paint(low, high, color, |p| {
            // four looks at each texel are enough to soften its edges
            let inside = |p: Vec2| {
                let mut odd = false;
                for (k, &a) in corners.iter().enumerate() {
                    let b = corners[(k + 1) % corners.len()];
                    if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
                        odd = !odd;
                    }
                }
                odd as u32 as f32
            };
            let d = 0.25 / SIDE as f32;
            [Vec2::new(-d, -d), Vec2::new(d, -d), Vec2::new(-d, d), Vec2::new(d, d)].iter().map(|&o| inside(p + o)).sum::<f32>() / 4.0
        });
    }

    /// Writes `text` with letters `height` tall standing on `at`, its left end, with a pen `weight` of their height across, each
    /// letter `stretch` times as wide as it's drawn. Gives how long it came out.
    pub fn text(&mut self, at: Vec2, height: f32, weight: f32, stretch: f32, color: Vec3, text: &str) -> f32 {
        let mut x = at.x;
        for c in text.chars() {
            let letter = letter(c);
            if !letter.lengths.is_empty() {
                let pen = weight * 0.5;
                let low = Vec2::new(x - pen * height * stretch, at.y - height * (1.15 + pen));
                let high = Vec2::new(x + (letter.width + pen) * height * stretch, at.y + height * (0.35 + pen));
                self.paint(low, high, color, |p| {
                    let on = Vec2::new((p.x - x) / (height * stretch), (at.y - p.y) / height);
                    0.5 + (pen - letter.distance(on)) * height * SIDE as f32
                });
            }
            x += advance(&letter) * height * stretch;
        }
        x - at.x
    }

    /// Writes `text` in the middle of the space from `left` to `right`, standing on `y`, no more than `height` tall and narrowed
    /// or made smaller to fit.
    #[allow(clippy::too_many_arguments)]
    pub fn title(&mut self, left: f32, right: f32, y: f32, height: f32, weight: f32, color: Vec3, text: &str) {
        let wide = text_width(text) + weight;
        let room = right - left;
        let stretch = (room / (wide * height)).clamp(0.62, 1.0);
        let height = height.min(room / (wide * stretch));
        let long = text_width(text) * height * stretch;
        self.text(Vec2::new(0.5 * (left + right - long), y), height, weight, stretch, color, text);
    }

    /// Darkens or lightens every texel by `by` of its place: folds, sheen, the turn of a tin.
    pub fn shade(&mut self, by: impl Fn(Vec2) -> f32) {
        for (k, texel) in self.texels.iter_mut().enumerate() {
            let by = by((Vec2::new((k % SIDE) as f32, (k / SIDE) as f32) + 0.5) / SIDE as f32);
            for channel in &mut texel[..3] {
                *channel = (*channel as f32 * by).clamp(0.0, 255.0) as u8;
            }
        }
    }

    /// The average colour of what's from `low` to `high`, as light, for something too far off or too small to be printed.
    pub fn average(&self, low: Vec2, high: Vec2) -> Vec3 {
        let (mut sum, mut weight) = (Vec3::ZERO, 0.0);
        for y in (low.y * SIDE as f32) as usize..((high.y * SIDE as f32) as usize).min(SIDE) {
            for x in (low.x * SIDE as f32) as usize..((high.x * SIDE as f32) as usize).min(SIDE) {
                let [r, g, b, a] = self.texels[y * SIDE + x].map(|c| c as f32 / 255.0);
                sum += Vec3::new(decode(r), decode(g), decode(b)) * a;
                weight += a;
            }
        }
        sum / f32::max(weight, 1e-3)
    }

    /// The picture and every halving of it, one after another, largest first: each texel the average of the light of the four it
    /// covers, so print seen small keeps its brightness.
    pub(crate) fn levels(&self) -> Vec<Vec<[u8; 4]>> {
        let light: [f32; 256] = std::array::from_fn(|c| decode(c as f32 / 255.0));
        let mut levels = vec![self.texels.clone()];
        let mut side = SIDE;
        while side > 1 {
            let above = &levels[levels.len() - 1];
            let half = side / 2;
            let smaller = (0..half * half)
                .map(|k| {
                    let (x, y) = (k % half * 2, k / half * 2);
                    let four = [y * side + x, y * side + x + 1, (y + 1) * side + x, (y + 1) * side + x + 1].map(|i| above[i]);
                    let cover: f32 = four.iter().map(|t| t[3] as f32).sum();
                    let mut texel = [255, 255, 255, (cover / 4.0).round() as u8];
                    if cover > 0.0 {
                        for (channel, out) in texel[..3].iter_mut().enumerate() {
                            let sum: f32 = four.iter().map(|t| light[t[channel] as usize] * t[3] as f32).sum();
                            *out = (encode(sum / cover) * 255.0).round() as u8;
                        }
                    }
                    texel
                })
                .collect();
            levels.push(smaller);
            side = half;
        }
        levels
    }
}

/// Every print the renderer has, one to a layer, with room to spare.
pub(crate) struct Prints {
    texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
    count: u32,
}

impl Prints {
    /// How much one of them is, all its sizes together.
    pub const BYTES: u64 = (SIDE * SIDE * 4 * 4 / 3) as u64;

    pub fn new(device: &wgpu::Device) -> Prints {
        let repeat = wgpu::AddressMode::Repeat;
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("prints"),
            address_mode_u: repeat,
            address_mode_v: repeat,
            address_mode_w: repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            // shelves are seen along their length, where lettering would go soft long before it's small
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let texture = Prints::texture(device, 1);
        Prints { view: Prints::whole(&texture), texture, sampler, count: 0 }
    }

    pub fn count(&self) -> u32 {
        self.count
    }

    /// Forgets all but the first `kept` of them, for others to be put in their places.
    pub fn forget(&mut self, kept: u32) {
        self.count = self.count.min(kept);
    }

    fn texture(device: &wgpu::Device, layers: u32) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("prints"),
            size: wgpu::Extent3d { width: SIDE as u32, height: SIDE as u32, depth_or_array_layers: layers },
            mip_level_count: LEVELS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    }

    fn whole(texture: &wgpu::Texture) -> wgpu::TextureView {
        texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() })
    }

    /// Adds `prints` after what's there and gives the first one's number. `view` is another afterwards if there wasn't room.
    pub fn add(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, prints: &[Print]) {
        let first = self.count;
        self.count += prints.len() as u32;
        let layers = self.texture.depth_or_array_layers();
        if self.count > layers {
            let larger = Prints::texture(device, self.count.max(layers * 2).min(device.limits().max_texture_array_layers));
            let mut encoder = device.create_command_encoder(&Default::default());
            for level in 0..LEVELS {
                let side = SIDE as u32 >> level;
                let from = |texture| wgpu::TexelCopyTextureInfo { texture, mip_level: level, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All };
                encoder.copy_texture_to_texture(from(&self.texture), from(&larger), wgpu::Extent3d { width: side, height: side, depth_or_array_layers: layers });
            }
            queue.submit(Some(encoder.finish()));
            (self.view, self.texture) = (Prints::whole(&larger), larger);
        }
        let levels: Vec<_> = prints.par_iter().map(Print::levels).collect();
        for (k, levels) in levels.iter().enumerate() {
            for (level, texels) in levels.iter().enumerate() {
                let side = (SIDE >> level) as u32;
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &self.texture,
                        mip_level: level as u32,
                        origin: wgpu::Origin3d { x: 0, y: 0, z: first + k as u32 },
                        aspect: wgpu::TextureAspect::All,
                    },
                    bytemuck::cast_slice(texels),
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side * 4), rows_per_image: Some(side) },
                    wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_print_halves_down_to_its_average_and_keeps_its_brightness() {
        let mut print = Print::plain(Vec3::ZERO);
        print.rect(Vec2::ZERO, Vec2::new(0.5, 1.0), Vec3::ONE);
        let levels = print.levels();
        assert_eq!(levels.len(), LEVELS as usize);
        let last = levels[LEVELS as usize - 1][0];
        // half white and half black give back half the light, which is 188 of 255 on a screen, not 128
        assert!((last[0] as i32 - 188).abs() <= 1, "{last:?}");
    }

    #[test]
    fn letters_land_where_they_are_put() {
        let mut print = Print::plain(Vec3::ONE);
        print.text(Vec2::new(0.2, 0.7), 0.4, 0.16, 1.0, Vec3::ZERO, "I");
        let dark = |x: f32, y: f32| print.texels[(y * SIDE as f32) as usize * SIDE + (x * SIDE as f32) as usize][0] < 60;
        assert!(dark(0.2, 0.5) && dark(0.2, 0.32) && !dark(0.3, 0.5) && !dark(0.2, 0.8));
    }

    #[test]
    fn a_title_fits_the_space_it_is_given() {
        let mut print = Print::plain(Vec3::ONE);
        print.title(0.3, 0.7, 0.5, 0.3, 0.15, Vec3::ZERO, "A LONG NAME FOR A BISCUIT");
        for y in 0..SIDE {
            for x in (0..SIDE).filter(|&x| !(73..=183).contains(&x)) {
                assert_eq!(print.texels[y * SIDE + x][0], 255, "ink outside its space at {x}, {y}");
            }
        }
    }
}
