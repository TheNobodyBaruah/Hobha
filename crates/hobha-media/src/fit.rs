//! Makes a picture of the window fit into the video: as large as possible, never stretched, with black around it.

use fast_image_resize::images::{Image, ImageRef};
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};

use crate::seen::Picture;

pub(crate) const WIDTH: u32 = 1920;
pub(crate) const HEIGHT: u32 = 1080;
/// How many bytes one picture of the video has.
pub(crate) const BYTES: usize = (WIDTH * HEIGHT * 4) as usize;

/// The colour of a covered picture (LIV-06): blue, green, red. Dark, but not black, so that it does not look broken.
pub(crate) const COVER: [u8; 4] = [38, 28, 24, 255];

/// Keeps its memory between two pictures.
#[derive(Default)]
pub(crate) struct Fitter {
    resizer: Resizer,
    fitted: Option<Image<'static>>,
}

/// The largest size with the same shape that fits. The video stores its colours for four pixels at a time, so the
/// numbers are even.
fn largest(width: u32, height: u32) -> (u32, u32) {
    let (w, h) = (u64::from(width), u64::from(height));
    let (most_w, most_h) = (u64::from(WIDTH), u64::from(HEIGHT));
    let (fit_w, fit_h) = if w * most_h > h * most_w {
        (most_w, h * most_w / w)
    } else {
        (w * most_h / h, most_h)
    };
    let even = |n: u64| (n as u32 & !1).max(2);
    (even(fit_w), even(fit_h))
}

impl Fitter {
    /// Fills `out`, which has [`BYTES`].
    pub fn fit(&mut self, picture: &Picture, out: &mut [u8]) -> Result<(), String> {
        let (width, height) = largest(picture.width.max(1), picture.height.max(1));
        let from = ImageRef::new(
            picture.width,
            picture.height,
            &picture.bgra,
            PixelType::U8x4,
        )
        .map_err(|error| error.to_string())?;
        let same = |image: &Image| (image.width(), image.height()) == (width, height);
        let fitted = match self.fitted.take().filter(same) {
            Some(image) => self.fitted.insert(image),
            None => self
                .fitted
                .insert(Image::new(width, height, PixelType::U8x4)),
        };
        // The fourth byte means nothing here, so it must not change the colours.
        let options = ResizeOptions::new()
            .resize_alg(ResizeAlg::Convolution(FilterType::Bilinear))
            .use_alpha(false);
        self.resizer
            .resize(&from, fitted, &options)
            .map_err(|error| error.to_string())?;

        let left = (((WIDTH - width) / 2) & !1) as usize * 4;
        let above = (((HEIGHT - height) / 2) & !1) as usize;
        let (row, whole) = (width as usize * 4, WIDTH as usize * 4);
        out.fill(0);
        let rows = out.chunks_exact_mut(whole).skip(above);
        for (to, from) in rows.zip(fitted.buffer().chunks_exact(row)) {
            to[left..left + row].copy_from_slice(from);
        }
        Ok(())
    }
}

pub(crate) fn cover(out: &mut [u8]) {
    for pixel in out.as_chunks_mut::<4>().0 {
        *pixel = COVER;
    }
}

/// The picture that the video shows while the user holds it back (LIV-07), as one picture of the video. `ui/holding` makes it.
pub(crate) fn holding() -> Result<Vec<u8>, String> {
    let file = include_bytes!("../../../assets/pictures/holding.png");
    let mut reader = png::Decoder::new(std::io::Cursor::new(file))
        .read_info()
        .map_err(|error| error.to_string())?;
    let mut picture = vec![0; BYTES];
    let info = reader
        .next_frame(&mut picture)
        .map_err(|error| error.to_string())?;
    if (info.width, info.height) != (WIDTH, HEIGHT) || info.buffer_size() != BYTES {
        return Err("the holding screen has the wrong size".into());
    }
    for pixel in picture.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2); // a file has red first, and the video blue
    }
    Ok(picture)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each pixel has the colour that `colour` gives for its place.
    fn picture(width: u32, height: u32, colour: impl Fn(u32, u32) -> u8) -> Picture {
        let places = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
        Picture {
            width,
            height,
            bgra: places.flat_map(|(x, y)| [colour(x, y); 4]).collect(),
        }
    }

    fn fitted(picture: &Picture) -> Vec<u8> {
        let mut out = vec![9; BYTES];
        Fitter::default().fit(picture, &mut out).unwrap();
        out
    }

    fn at(out: &[u8], x: u32, y: u32) -> u8 {
        out[((y * WIDTH + x) * 4) as usize]
    }

    #[test]
    fn rec_02_the_picture_keeps_its_shape() {
        assert_eq!(largest(1920, 1080), (1920, 1080));
        assert_eq!(largest(1280, 720), (1920, 1080));
        assert_eq!(largest(2498, 1600), (1686, 1080));
        assert_eq!(largest(3440, 1440), (1920, 802));
        assert_eq!(largest(1, 5000), (2, 1080));
        assert_eq!(largest(u32::MAX, 1), (1920, 2));
    }

    #[test]
    fn rec_02_what_is_left_over_is_black_on_both_sides() {
        let out = fitted(&picture(1200, 1000, |_, _| 200));
        // 1296 of 1920 pixels.
        for (x, expected) in [
            (0, 0),
            (311, 0),
            (312, 200),
            (1607, 200),
            (1608, 0),
            (1919, 0),
        ] {
            assert_eq!(at(&out, x, 500), expected, "at {x}");
        }
        assert_eq!((at(&out, 960, 0), at(&out, 960, 1079)), (200, 200));
    }

    #[test]
    fn rec_02_a_picture_of_the_right_size_is_not_changed() {
        let same = picture(WIDTH, HEIGHT, |x, y| (x * 7 + y * 13) as u8);
        assert!(fitted(&same) == same.bgra);
    }

    #[test]
    fn rec_02_thin_lines_do_not_vanish() {
        // On a Mac, a window has more pixels than the video. Leaving some out would eat thin letters.
        let lines = picture(3840, 2160, |x, _| if x % 8 == 1 { 255 } else { 0 });
        let out = fitted(&lines);
        for line in 10..400 {
            let bright = (0..4)
                .map(|x| u32::from(at(&out, line * 4 + x, 500)))
                .sum::<u32>();
            assert!(bright > 90, "line {line} has {bright}");
        }
    }
}
