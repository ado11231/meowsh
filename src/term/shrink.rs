//! Shrinks a picture to the exact size a terminal shows it at, with a good filter.
//!
//! VS Code shrinks each picture to fit its cells with a quick, rough filter, which leaves
//! the cat's edges jagged before the screen blurs them. A picture already at that size is
//! shown as it is.

use super::picture::Pixels;
use anyhow::{Context, Result};
use fast_image_resize::images::{Image, ImageRef};
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};

/// The filter pictures are shrunk with. Lanczos keeps small round shapes crisp.
const FILTER: FilterType = FilterType::Lanczos3;

/// A picture's pixels after shrinking.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shrunk {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl Shrunk {
    /// The pixels, ready to send.
    pub fn pixels(&self) -> Pixels<'_> {
        Pixels {
            width: self.width,
            height: self.height,
            rgba: &self.rgba,
        }
    }
}

/// `pixels` shrunk to `width` by `height`, or `None` when the picture is not bigger than
/// that. A picture is never made bigger, because that adds no detail.
pub fn shrink(pixels: Pixels<'_>, width: u32, height: u32) -> Result<Option<Shrunk>> {
    let same = (width, height) == (pixels.width, pixels.height);
    let not_bigger = width >= pixels.width && height >= pixels.height;
    if same || not_bigger || width == 0 || height == 0 {
        return Ok(None);
    }
    let source = ImageRef::new(pixels.width, pixels.height, pixels.rgba, PixelType::U8x4)
        .context("could not read a picture to shrink")?;
    let mut shrunk = Image::new(width, height, PixelType::U8x4);
    // The colors are weighed by how see through they are, so the see through pixels around
    // the cat do not darken its edges.
    let options = ResizeOptions::new()
        .resize_alg(ResizeAlg::Convolution(FILTER))
        .use_alpha(true);
    Resizer::new()
        .resize(&source, &mut shrunk, &options)
        .context("could not shrink a picture")?;
    Ok(Some(Shrunk {
        width,
        height,
        rgba: shrunk.into_vec(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: [u8; 4] = [255, 255, 255, 255];
    const SEE_THROUGH: [u8; 4] = [0, 0, 0, 0];

    /// A `width` by `height` picture, white on the left half & see through on the right.
    fn half_white(width: u32, height: u32) -> Vec<u8> {
        let mut rgba = Vec::new();
        for _ in 0..height {
            for column in 0..width {
                let pixel = if column < width / 2 {
                    WHITE
                } else {
                    SEE_THROUGH
                };
                rgba.extend_from_slice(&pixel);
            }
        }
        rgba
    }

    fn pixels(width: u32, height: u32, rgba: &[u8]) -> Pixels<'_> {
        Pixels {
            width,
            height,
            rgba,
        }
    }

    #[test]
    fn a_picture_is_shrunk_to_the_size_asked() -> Result<()> {
        let rgba = half_white(8, 8);

        let shrunk = shrink(pixels(8, 8, &rgba), 4, 2)?.context("it should shrink")?;

        let pixels = shrunk.pixels();
        assert_eq!((pixels.width, pixels.height), (4, 2));
        assert_eq!(pixels.rgba.len(), 4 * 2 * 4);
        Ok(())
    }

    #[test]
    fn see_through_pixels_do_not_darken_the_edges() -> Result<()> {
        let rgba = half_white(8, 8);

        let shrunk = shrink(pixels(8, 8, &rgba), 3, 3)?.context("it should shrink")?;

        // Every pixel that shows at all is still white.
        for pixel in shrunk.pixels().rgba.chunks(4) {
            if let [red, green, blue, alpha] = *pixel
                && alpha > 0
            {
                assert!(red > 250 && green > 250 && blue > 250, "{pixel:?}");
            }
        }
        Ok(())
    }

    #[test]
    fn a_picture_is_never_made_bigger() -> Result<()> {
        let rgba = half_white(4, 4);

        assert_eq!(shrink(pixels(4, 4, &rgba), 4, 4)?, None);
        assert_eq!(shrink(pixels(4, 4, &rgba), 8, 6)?, None);
        assert_eq!(shrink(pixels(4, 4, &rgba), 0, 2)?, None);
        Ok(())
    }
}
