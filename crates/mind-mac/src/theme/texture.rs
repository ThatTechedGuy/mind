//! What: This file is responsible for the textures that a theme can draw over the app, such as the
//! grain of newsprint.
//! Why: a theme can feel like a material, such as paper, and not only a set of flat colours.
//! How: the app makes the tile of a texture one time, when it first draws it, and keeps it.
//! Each frame then repeats the same tile over the window: a few image sprites from one GPU
//! texture, and no new noise.

use std::sync::{Arc, OnceLock};

use gpui_kit::{
    Bounds, Corners, IntoElement, Pixels, RenderImage, Styled as _, Window, canvas, point, px, size,
};
use image::{Frame, Rgba, RgbaImage};

/// A texture that a theme draws over the whole app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Texture {
    /// The grain of newsprint: fine specks and soft blotches of ink and of light. The same tile
    /// suits a light and a dark paper: the ink shows on light paper, the light on dark paper.
    PaperGrain,
}

impl Texture {
    /// An element that draws the texture over all of its parent. Put it last in the parent,
    /// thus it draws over the other children. It has no hitbox, thus clicks go through it.
    pub fn overlay(self) -> impl IntoElement {
        canvas(
            |_, _, _| {},
            move |bounds, (), window, _| self.paint(bounds, window),
        )
        .absolute()
        .inset_0()
    }

    /// Repeats the tile over `bounds`. The tiles at the edges are cut to `bounds`.
    fn paint(self, bounds: Bounds<Pixels>, window: &mut Window) {
        let tile = self.tile();
        // One pixel of the tile on one pixel of the screen keeps the grain sharp.
        let side = px(TILE_SIDE as f32 / window.scale_factor());
        let mut y = bounds.origin.y;
        while y < bounds.bottom() {
            let mut x = bounds.origin.x;
            while x < bounds.right() {
                let tile_bounds = Bounds::new(point(x, y), size(side, side));
                // An error means that the GPU atlas has no space. A texture is decoration, thus
                // the frame continues without it.
                let _ = window.paint_image(
                    bounds,
                    tile_bounds,
                    Corners::default(),
                    tile.clone(),
                    0,
                    false,
                );
                x += side;
            }
            y += side;
        }
    }

    /// The tile of the texture. The first call makes it, and the next calls share it.
    fn tile(self) -> Arc<RenderImage> {
        static PAPER_GRAIN: OnceLock<Arc<RenderImage>> = OnceLock::new();
        match self {
            Texture::PaperGrain => PAPER_GRAIN.get_or_init(|| Arc::new(paper_grain())).clone(),
        }
    }
}

/// The width and height of a tile, in pixels of the screen.
const TILE_SIDE: u32 = 512;

/// The colour of the ink specks and of the light specks, as `[blue, green, red]`: GPUI keeps
/// images in BGRA order.
const INK: [u8; 3] = [0x10, 0x18, 0x20];
const LIGHT: [u8; 3] = [0xF0, 0xFA, 0xFF];

/// The alpha of the strongest fine grain, of the strongest blotch, and of a fleck.
const GRAIN_ALPHA: f32 = 0.06;
const BLOTCH_ALPHA: f32 = 0.025;
const FLECK_ALPHA: f32 = 0.22;

/// The part of the pixels that are flecks of ink, as dust in the pulp of the paper.
const FLECK_CHANCE: f32 = 0.0015;

/// Makes the newsprint tile. Each pixel is ink or light with a small alpha: fine grain, soft
/// blotches of two sizes, and a few dark flecks. The blotches wrap at the edges, thus the
/// tiles join with no seam.
fn paper_grain() -> RenderImage {
    // A fixed seed gives the same paper at each start.
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let large = ValueNoise::new(128, &mut random);
    let small = ValueNoise::new(32, &mut random);
    let image = RgbaImage::from_fn(TILE_SIDE, TILE_SIDE, |x, y| {
        let blotch = large.at(x, y) * 0.65 + small.at(x, y) * 0.35 - 0.5;
        // The sum of two random values is more often near the middle: a soft grain.
        let grain = random.unit() + random.unit() - 1.;
        let fleck = if random.unit() < FLECK_CHANCE {
            -FLECK_ALPHA
        } else {
            0.
        };
        // Below zero is ink, above zero is light.
        let value = blotch * 2. * BLOTCH_ALPHA + grain * GRAIN_ALPHA + fleck;
        let [blue, green, red] = if value < 0. { INK } else { LIGHT };
        Rgba([blue, green, red, (value.abs().min(1.) * 255.) as u8])
    });
    RenderImage::new([Frame::new(image)])
}

/// Smooth random values on a square grid that wraps at the edges of the tile.
struct ValueNoise {
    /// The side of a grid cell, in pixels. `TILE_SIDE` is a multiple of it.
    cell: u32,
    /// The number of cells on each side.
    cells: u32,
    /// One random value at each grid point, row by row.
    values: Vec<f32>,
}

impl ValueNoise {
    fn new(cell: u32, random: &mut Random) -> Self {
        let cells = TILE_SIDE / cell;
        let values = (0..cells * cells).map(|_| random.unit()).collect();
        Self {
            cell,
            cells,
            values,
        }
    }

    /// The value at pixel `(x, y)`, from 0 to 1: a smooth mix of the four grid points around it.
    fn at(&self, x: u32, y: u32) -> f32 {
        let (column, row) = (x / self.cell, y / self.cell);
        let fraction = |offset: u32| {
            let t = (offset % self.cell) as f32 / self.cell as f32;
            // Smoothstep: no sharp change of slope at the grid lines.
            t * t * (3. - 2. * t)
        };
        let (along, down) = (fraction(x), fraction(y));
        let point = |column: u32, row: u32| {
            self.values[((row % self.cells) * self.cells + column % self.cells) as usize]
        };
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        mix(
            mix(point(column, row), point(column + 1, row), along),
            mix(point(column, row + 1), point(column + 1, row + 1), along),
            down,
        )
    }
}

/// A small fast random number generator (xorshift64). The grain needs no better randomness.
struct Random(u64);

impl Random {
    /// A random value from 0 to 1.
    fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        // The top 24 bits fill the mantissa of an `f32`.
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}
