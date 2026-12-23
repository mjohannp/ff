//! Bilddateien erkennen, laden und für das Terminal aufbereiten.

use std::{env, fs::File, io::BufReader, path::Path};

use image::{
    DynamicImage, ImageDecoder, ImageFormat, ImageReader, ImageResult, Limits,
    metadata::Orientation,
};
use ratatui::layout::Size;
use ratatui_image::{
    FilterType, Resize,
    errors::Errors,
    picker::{Picker, ProtocolType},
    protocol::Protocol,
};

pub struct PictureInfo {
    pub format: &'static str,
    /// Breite und Höhe in Pixeln, wie das Bild angezeigt wird.
    pub dimensions: (u32, u32),
}

/// Liest nur die Kopfdaten. Liefert `None`, wenn es kein lesbares Bild eines bekannten Formats ist.
pub fn inspect(path: &Path) -> Option<PictureInfo> {
    let reader = open(path).ok()?;
    let format = match reader.format()? {
        ImageFormat::Png => "PNG",
        ImageFormat::Jpeg => "JPEG",
        ImageFormat::Gif => "GIF",
        ImageFormat::WebP => "WebP",
        ImageFormat::Bmp => "BMP",
        ImageFormat::Tiff => "TIFF",
        _ => return None,
    };
    let mut decoder = reader.into_decoder().ok()?;
    let (width, height) = decoder.dimensions();
    let dimensions = match orientation(&mut decoder) {
        Orientation::Rotate90
        | Orientation::Rotate270
        | Orientation::Rotate90FlipH
        | Orientation::Rotate270FlipH => (height, width),
        _ => (width, height),
    };
    Some(PictureInfo { format, dimensions })
}

/// Lädt das Bild und wendet die in Fotos gespeicherte Drehung an.
pub fn load(path: &Path) -> ImageResult<DynamicImage> {
    let mut decoder = open(path)?.into_decoder()?;
    // Schützt vor beschädigten Dateien, die riesige Abmessungen angeben.
    Limits::default().reserve(decoder.total_bytes())?;
    let orientation = orientation(&mut decoder);
    let mut picture = DynamicImage::from_decoder(decoder)?;
    picture.apply_orientation(orientation);
    Ok(picture)
}

/// Fragt das Terminal nach Bildprotokoll und Zeichengröße, ersatzweise gelten Halbblöcke.
pub fn query_terminal() -> Picker {
    let mut picker = Picker::from_query_stdio().unwrap_or_else(|_| Picker::halfblocks());
    // iTerm2 meldet auch fremde Protokolle, am zuverlässigsten ist das eigene.
    let is_iterm = env::var("TERM_PROGRAM").is_ok_and(|name| name == "iTerm.app");
    if is_iterm && picker.protocol_type() != ProtocolType::Halfblocks {
        picker.set_protocol_type(ProtocolType::Iterm2);
    }
    picker
}

/// Verkleinert das Bild bei Bedarf auf `size` Zeichen und kodiert es für das Terminal.
pub fn fit(picker: &Picker, picture: &DynamicImage, size: Size) -> Result<Protocol, Errors> {
    let resize = Resize::Fit(Some(FilterType::Triangle));
    picker.new_protocol(picture.clone(), size, resize)
}

fn open(path: &Path) -> ImageResult<ImageReader<BufReader<File>>> {
    Ok(ImageReader::open(path)?.with_guessed_format()?)
}

fn orientation(decoder: &mut impl ImageDecoder) -> Orientation {
    decoder.orientation().unwrap_or(Orientation::NoTransforms)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn recognizes_formats_by_content() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("falsche_endung.txt");
        for (format, name) in [
            (ImageFormat::Png, "PNG"),
            (ImageFormat::Jpeg, "JPEG"),
            (ImageFormat::Gif, "GIF"),
            (ImageFormat::WebP, "WebP"),
            (ImageFormat::Bmp, "BMP"),
            (ImageFormat::Tiff, "TIFF"),
        ] {
            let picture = DynamicImage::new_rgb8(30, 20);
            let picture = match format {
                ImageFormat::Gif | ImageFormat::WebP => picture.to_rgba8().into(),
                _ => picture,
            };
            picture.save_with_format(&path, format).unwrap();
            let info = inspect(&path).unwrap();
            assert_eq!((info.format, info.dimensions), (name, (30, 20)));
            assert_eq!(load(&path).unwrap().width(), 30);
        }
    }

    #[test]
    fn respects_orientation() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("a.jpg");
        DynamicImage::new_rgb8(30, 20).save(&path).unwrap();
        let jpeg = fs::read(&path).unwrap();
        // EXIF-Block mit Orientation = 6 (90 Grad im Uhrzeigersinn) nach dem Startkennzeichen.
        let exif = b"\xff\xe1\x00\x22Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        fs::write(&path, [&jpeg[..2], exif, &jpeg[2..]].concat()).unwrap();
        assert_eq!(inspect(&path).unwrap().dimensions, (20, 30));
        assert_eq!(load(&path).unwrap().height(), 30);
    }

    #[test]
    fn damaged_picture_fails_to_load() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("a.png");
        DynamicImage::new_rgb8(300, 200).save(&path).unwrap();
        let png = fs::read(&path).unwrap();
        fs::write(&path, &png[..60]).unwrap();
        assert!(load(&path).is_err());
        fs::write(&path, &png[..10]).unwrap();
        assert!(inspect(&path).is_none());
    }

    #[test]
    fn shrinks_large_but_never_enlarges_small_pictures() {
        // Halbblöcke rechnen mit 10 x 20 Pixeln je Zeichen.
        let picker = Picker::halfblocks();
        let size = |width, height| {
            fit(
                &picker,
                &DynamicImage::new_rgb8(width, height),
                Size::new(80, 20),
            )
            .unwrap()
            .size()
        };
        assert_eq!(size(4000, 1000), Size::new(80, 10));
        assert_eq!(size(100, 100), Size::new(10, 5));
    }

    /// `cargo test --release -- --ignored --nocapture --test-threads=1`
    #[test]
    #[ignore]
    fn measures_loading() {
        use std::time::Instant;
        let root = tempfile::tempdir().unwrap();
        let picture: DynamicImage = image::RgbImage::from_fn(4032, 3024, |x, y| {
            image::Rgb([(x / 9) as u8, (y / 7) as u8, ((x * y) >> 9) as u8])
        })
        .into();
        for name in ["foto.jpg", "foto.png"] {
            let path = root.path().join(name);
            picture.save(&path).unwrap();
            let start = Instant::now();
            inspect(&path).unwrap();
            println!("{name}: Kopfdaten {:?}", start.elapsed());
            let start = Instant::now();
            let picture = load(&path).unwrap();
            println!("{name}: Laden {:?}", start.elapsed());
            let start = Instant::now();
            fit(&Picker::halfblocks(), &picture, Size::new(200, 60)).unwrap();
            println!("{name}: Einpassen {:?}", start.elapsed());
        }
    }
}
