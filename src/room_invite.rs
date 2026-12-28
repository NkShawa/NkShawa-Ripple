//! Room links grant access. Render them in memory and only expose the QR on request.
use qrcodegen::{QrCode, QrCodeEcc};
use slint::{Image, Rgb8Pixel, SharedPixelBuffer};

const QUIET: i32 = 4;

fn raster(invite: &str) -> Option<(u32, Vec<u8>)> {
    if !invite.starts_with("nk10://") || invite.len() > 96 || !invite.is_ascii() {
        return None;
    }
    let qr = QrCode::encode_text(invite, QrCodeEcc::Medium).ok()?;
    let modules = qr.size() + 2 * QUIET;
    // Keep the quiet zone white in both themes. Scale by whole modules.
    let scale = 266 / modules;
    let side = modules * scale;
    let mut pixels = vec![255; (side * side * 3) as usize];
    for row in 0..side {
        for col in 0..side {
            if qr.get_module(col / scale - QUIET, row / scale - QUIET) {
                let pos = ((row * side + col) * 3) as usize;
                pixels[pos..pos + 3].fill(0);
            }
        }
    }
    Some((side as u32, pixels))
}

pub(crate) fn image(invite: &str) -> Image {
    let Some((side, bytes)) = raster(invite) else { return Image::default() };
    Image::from_rgb8(SharedPixelBuffer::<Rgb8Pixel>::clone_from_slice(&bytes, side, side))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_only_and_bounded() {
        assert!(raster("").is_none());
        assert!(raster("https://example.org/").is_none());
        assert!(raster(&format!("nk10://{}", "x".repeat(90))).is_none());
    }

    #[test]
    fn invite_preserves_modules_and_four_module_margin() {
        let link = "nk10://192.168.254.254:56789/0123456789abcdef0123456789abcdef";
        let (side, rgb) = raster(link).unwrap();
        let qr = QrCode::encode_text(link, QrCodeEcc::Medium).unwrap();
        let pitch = side as i32 / (qr.size() + 8);
        assert_eq!(pitch * (qr.size() + 8), side as i32);
        assert!(pitch >= 4 && side <= 266);
        for y in 0..side as i32 {
            for x in 0..side as i32 {
                let index = 3 * (y * side as i32 + x) as usize;
                let dark = qr.get_module(x / pitch - 4, y / pitch - 4);
                assert_eq!(rgb[index..index+3], [if dark {0} else {255}; 3]);
            }
        }
    }
}
