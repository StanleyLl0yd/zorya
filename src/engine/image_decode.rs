use rarog_resources::{DecodedImage, ImageResourceLimits};
use rarog_types::Color;

const MAX_PNG_PIXELS: u64 = 1024 * 1024;
const MAX_PNG_DIMENSION: u32 = 2048;
const MAX_PNG_INPUT_BYTES: usize = 2 * 1024 * 1024;
const PNG_DECODER_BYTES: usize = 8 * 1024 * 1024;

pub(super) fn decode_png(
    mime: &str,
    bytes: &[u8],
    limits: ImageResourceLimits,
    remaining_pixels: u64,
) -> Option<DecodedImage> {
    if mime != "image/png" || bytes.len() > MAX_PNG_INPUT_BYTES || !limits.is_valid() {
        return None;
    }
    let limit = MAX_PNG_PIXELS
        .min(limits.max_pixels_per_resource)
        .min(limits.max_total_pixels)
        .min(remaining_pixels);
    if limit == 0 {
        return None;
    }

    let mut decoder = png::Decoder::new(bytes);
    decoder.set_limits(png::Limits {
        bytes: PNG_DECODER_BYTES,
    });
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let header = decoder.read_header_info().ok()?;
    let (width, height) = (header.width, header.height);
    let pixels = u64::from(width).checked_mul(u64::from(height))?;
    if width == 0
        || height == 0
        || width > MAX_PNG_DIMENSION
        || height > MAX_PNG_DIMENSION
        || pixels > limit
    {
        return None;
    }
    let pixels = usize::try_from(pixels).ok()?;
    let mut reader = decoder.read_info().ok()?;
    if reader.info().animation_control.is_some() {
        return None;
    }

    let buffer_size = reader.output_buffer_size();
    if buffer_size == 0 || buffer_size > pixels.checked_mul(4)? {
        return None;
    }
    let mut buffer = Vec::new();
    buffer.try_reserve_exact(buffer_size).ok()?;
    buffer.resize(buffer_size, 0);
    let output = reader.next_frame(&mut buffer).ok()?;
    if output.width != width
        || output.height != height
        || output.bit_depth != png::BitDepth::Eight
        || output.color_type == png::ColorType::Indexed
    {
        return None;
    }
    let channels = output.color_type.samples();
    if output.buffer_size() != pixels.checked_mul(channels)? {
        return None;
    }
    let decoded = buffer.get(..output.buffer_size())?;
    reader.finish().ok()?;
    if reader.info().animation_control.is_some() {
        return None;
    }

    let mut colors = Vec::new();
    colors.try_reserve_exact(pixels).ok()?;
    for pixel in decoded.chunks_exact(channels) {
        colors.push(match pixel {
            [gray] => Color::rgb(*gray, *gray, *gray),
            [gray, a] => Color {
                r: *gray,
                g: *gray,
                b: *gray,
                a: *a,
            },
            [r, g, b] => Color::rgb(*r, *g, *b),
            [r, g, b, a] => Color {
                r: *r,
                g: *g,
                b: *b,
                a: *a,
            },
            _ => return None,
        });
    }
    DecodedImage::try_new(width, height, colors).ok()
}

#[cfg(any(test, target_os = "windows"))]
pub(crate) const PNG_SMOKE_FIXTURE: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x02, 0x08, 0x06, 0x00, 0x00, 0x00, 0x72, 0xb6, 0x0d,
    0x24, 0x00, 0x00, 0x00, 0x11, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x10, 0x2c, 0x7f, 0xfe,
    0x1f, 0x84, 0x19, 0x60, 0x0c, 0x00, 0x51, 0x16, 0x09, 0xb9, 0x05, 0x4f, 0xc6, 0x57, 0x00, 0x00,
    0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_static_png_to_exact_pixels() {
        let image = decode_png(
            "image/png",
            PNG_SMOKE_FIXTURE,
            ImageResourceLimits::default(),
            4,
        )
        .unwrap();
        assert_eq!((image.width(), image.height()), (2, 2));
        assert_eq!(image.pixels(), &[Color::rgb(17, 119, 231); 4]);
    }

    #[test]
    fn normalizes_grayscale_alpha_and_palette_pixels() {
        let limits = ImageResourceLimits::default();
        let mut grayscale = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut grayscale, 1, 1);
            encoder.set_color(png::ColorType::GrayscaleAlpha);
            encoder.set_depth(png::BitDepth::Eight);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&[127, 64])
                .unwrap();
        }
        let image = decode_png("image/png", &grayscale, limits, 1).unwrap();
        assert_eq!(
            image.pixels(),
            &[Color {
                r: 127,
                g: 127,
                b: 127,
                a: 64,
            }]
        );

        let mut indexed = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut indexed, 1, 1);
            encoder.set_color(png::ColorType::Indexed);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.set_palette(vec![17, 119, 231]);
            encoder.set_trns(vec![128]);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&[0])
                .unwrap();
        }
        let image = decode_png("image/png", &indexed, limits, 1).unwrap();
        assert_eq!(
            image.pixels(),
            &[Color {
                r: 17,
                g: 119,
                b: 231,
                a: 128,
            }]
        );
    }

    #[test]
    fn rejects_animation_and_images_outside_dimension_limit() {
        let limits = ImageResourceLimits::default();
        let mut animated = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut animated, 1, 1);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.set_animated(1, 0).unwrap();
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&[17, 119, 231, 255])
                .unwrap();
        }
        assert!(decode_png("image/png", &animated, limits, 1).is_none());

        let mut wide = Vec::new();
        {
            let width = MAX_PNG_DIMENSION + 1;
            let mut encoder = png::Encoder::new(&mut wide, width, 1);
            encoder.set_color(png::ColorType::Grayscale);
            encoder.set_depth(png::BitDepth::Eight);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&vec![0; width as usize])
                .unwrap();
        }
        assert!(decode_png("image/png", &wide, limits, MAX_PNG_PIXELS).is_none());
    }

    #[test]
    fn rejects_wrong_mime_truncated_input_and_insufficient_pixel_budget() {
        let limits = ImageResourceLimits::default();
        assert!(decode_png("image/jpeg", PNG_SMOKE_FIXTURE, limits, 4).is_none());
        assert!(decode_png("image/png", &PNG_SMOKE_FIXTURE[..50], limits, 4).is_none());
        assert!(
            decode_png(
                "image/png",
                &PNG_SMOKE_FIXTURE[..PNG_SMOKE_FIXTURE.len() - 12],
                limits,
                4,
            )
            .is_none()
        );
        assert!(decode_png("image/png", PNG_SMOKE_FIXTURE, limits, 3).is_none());
        let limits = ImageResourceLimits {
            max_pixels_per_resource: 3,
            ..limits
        };
        assert!(decode_png("image/png", PNG_SMOKE_FIXTURE, limits, 4).is_none());
    }
}
