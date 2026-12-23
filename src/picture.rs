//! Bilddateien erkennen, laden und für das Terminal aufbereiten.

use std::{
    env,
    error::Error,
    fs::{self, File},
    io::{self, BufReader, Write},
    path::Path,
    time::{Duration, Instant},
};

use image::{
    DynamicImage, ImageDecoder, ImageFormat, ImageReader, ImageResult, Limits,
    metadata::Orientation,
};
use ratatui::layout::Size;
use ratatui_image::{
    FilterType, FontSize, Resize,
    errors::Errors,
    picker::{Picker, ProtocolType},
    protocol::Protocol,
};
use resvg::{tiny_skia, usvg};
use rustix::event::{PollFd, PollFlags, poll};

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

pub enum Picture {
    Raster(DynamicImage),
    Vector(Box<usvg::Tree>),
}

/// SVG-Dateien sind Text und daher nur an der Endung zu erkennen.
pub fn is_svg(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"))
}

pub fn load(path: &Path) -> Result<Picture, Box<dyn Error>> {
    // Ein Bild mit falscher Endung bleibt ein Bild.
    if is_svg(path) && inspect(path).is_none() {
        let tree = parse_svg(&fs::read(path)?)?;
        return Ok(Picture::Vector(Box::new(tree)));
    }
    Ok(Picture::Raster(load_raster(path)?))
}

fn parse_svg(data: &[u8]) -> Result<usvg::Tree, usvg::Error> {
    // Läuft erst, wenn das Bild Text enthält.
    let fonts = usvg::FontdbResolver::new(|| {
        let mut fonts = usvg::fontdb::Database::new();
        fonts.load_system_fonts();
        fonts
    });
    let resolvers = usvg::Resolvers {
        image_href: usvg::ImageHrefResolver {
            // Verknüpfte Dateien nicht laden, eingebettete Bilder schon.
            resolve_string: Box::new(|_, _, _| None),
            ..Default::default()
        },
        font: &fonts,
    };
    usvg::Tree::from_data(data, &usvg::Options::default(), &resolvers)
}

/// Lädt das Bild und wendet die in Fotos gespeicherte Drehung an.
fn load_raster(path: &Path) -> ImageResult<DynamicImage> {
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
    let picker = Picker::from_query_stdio().unwrap_or_else(|_| Picker::halfblocks());
    let is_iterm = env::var("TERM_PROGRAM").is_ok_and(|name| name == "iTerm.app");
    if !is_iterm || picker.protocol_type() == ProtocolType::Halfblocks {
        return picker;
    }
    // Je nach Version meldet iTerm2 die Zeichengröße auf Retina-Bildschirmen halb so groß.
    let font_size = query_iterm_font_size().unwrap_or(picker.font_size());
    #[allow(deprecated)] // Der einzige Weg, die Zeichengröße selbst festzulegen.
    let mut picker = Picker::from_fontsize(font_size);
    // iTerm2 meldet auch fremde Protokolle, am zuverlässigsten ist das eigene.
    picker.set_protocol_type(ProtocolType::Iterm2);
    picker
}

/// Zeichengröße in Gerätepixeln. Setzt voraus, dass das Terminal im Raw-Modus ist.
fn query_iterm_font_size() -> Option<FontSize> {
    let mut stdout = io::stdout();
    stdout.write_all(b"\x1b]1337;ReportCellSize\x07").ok()?;
    stdout.flush().ok()?;

    let deadline = Instant::now() + Duration::from_millis(500);
    let mut answer = Vec::new();
    while !answer.ends_with(b"\x1b\\") && !answer.ends_with(b"\x07") {
        let timeout = deadline
            .saturating_duration_since(Instant::now())
            .try_into()
            .ok()?;
        let stdin = rustix::stdio::stdin();
        let mut waiting = [PollFd::new(&stdin, PollFlags::IN)];
        if poll(&mut waiting, Some(&timeout)).ok()? == 0 {
            return None;
        }
        // Einzeln lesen, damit nachfolgende Tastendrücke erhalten bleiben.
        let mut byte = [0];
        if rustix::io::read(stdin, &mut byte).ok()? == 0 {
            return None;
        }
        answer.push(byte[0]);
    }
    parse_cell_size(&String::from_utf8_lossy(&answer))
}

/// Antwort: `ReportCellSize=<Höhe>;<Breite>;<Skalierung>` in Punkten, ältere Versionen ohne Skalierung.
fn parse_cell_size(answer: &str) -> Option<FontSize> {
    let (_, values) = answer.split_once("ReportCellSize=")?;
    let mut values = values
        .trim_end_matches(['\x1b', '\\', '\x07'])
        .split(';')
        .map(|value| value.parse::<f64>().ok().filter(|value| *value > 0.0));
    let height = values.next()??;
    let width = values.next()??;
    let scale = values.next().flatten()?;
    let pixels = |points: f64| (points * scale).round() as u16;
    Some(FontSize::new(pixels(width), pixels(height)))
}

/// Mehr Vergrößerung würde kleine Bilder zu unscharf machen.
const MAX_ENLARGEMENT: f64 = 2.0;

/// Passt das Bild in `size` Zeichen ein und kodiert es für das Terminal.
pub fn fit(picker: &Picker, picture: &Picture, size: Size) -> Result<Protocol, Errors> {
    let resize = Resize::Fit(Some(FilterType::Triangle));
    let picture = match picture {
        Picture::Raster(picture) => {
            enlarged(picture, picker.font_size(), size).unwrap_or_else(|| picture.clone())
        }
        Picture::Vector(tree) => draw_svg(tree, picker.font_size(), size),
    };
    let mut protocol = picker.new_protocol(picture, size, resize)?;
    if let Protocol::ITerm2(iterm) = &mut protocol {
        size_in_cells(&mut iterm.data, iterm.size);
    }
    Ok(protocol)
}

/// Liefert `None`, wenn das Bild die Fläche schon in Breite oder Höhe ausfüllt.
fn enlarged(picture: &DynamicImage, font_size: FontSize, size: Size) -> Option<DynamicImage> {
    let (width, height) = (f64::from(picture.width()), f64::from(picture.height()));
    let factor = fill_factor(width, height, font_size, size).min(MAX_ENLARGEMENT);
    (factor > 1.0).then(|| {
        picture.resize_exact(
            (width * factor) as u32,
            (height * factor) as u32,
            FilterType::Triangle,
        )
    })
}

/// Zeichnet passend zur Fläche, damit das Bild in jeder Größe scharf ist.
fn draw_svg(tree: &usvg::Tree, font_size: FontSize, size: Size) -> DynamicImage {
    let (width, height) = (
        f64::from(tree.size().width()),
        f64::from(tree.size().height()),
    );
    let factor = fill_factor(width, height, font_size, size);
    // Mindestens ein Pixel, auch bei extremen Seitenverhältnissen.
    let pixels = |length: f64| ((length * factor).round() as u32).max(1);
    let mut canvas =
        tiny_skia::Pixmap::new(pixels(width), pixels(height)).expect("Fläche ist begrenzt");
    // Dunkle Zeichnungen ohne Hintergrund wären auf schwarzen Terminals unsichtbar.
    canvas.fill(tiny_skia::Color::WHITE);
    let scale = tiny_skia::Transform::from_scale(factor as f32, factor as f32);
    resvg::render(tree, scale, &mut canvas.as_mut());
    // Der deckende Hintergrund macht das Umrechnen der Transparenz überflüssig.
    image::RgbaImage::from_raw(canvas.width(), canvas.height(), canvas.data().to_vec())
        .expect("Puffer passt zur Größe")
        .into()
}

/// Faktor, mit dem das Bild die Fläche in Breite oder Höhe genau ausfüllt.
fn fill_factor(width: f64, height: f64, font_size: FontSize, size: Size) -> f64 {
    let available_width = f64::from(size.width) * f64::from(font_size.width);
    let available_height = f64::from(size.height) * f64::from(font_size.height);
    (available_width / width).min(available_height / height)
}

/// Ersetzt die Pixelmaße durch Zeichen, damit die Anzeigegröße nicht von der Skalierung abhängt.
fn size_in_cells(sequence: &mut String, size: Size) {
    if let Some(start) = sequence.find(";width=")
        && let Some(length) = sequence[start..].find(";doNotMoveCursor")
    {
        let cells = format!(";width={};height={}", size.width, size.height);
        sequence.replace_range(start..start + length, &cells);
    }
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
            assert_eq!(load_raster(&path).unwrap().width(), 30);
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
        assert_eq!(load_raster(&path).unwrap().height(), 30);
    }

    fn svg(content: &str) -> Picture {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("a.SVG");
        let head = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10""#;
        fs::write(&path, format!("{head}>{content}</svg>")).unwrap();
        load(&path).unwrap()
    }

    fn drawn(content: &str) -> image::RgbaImage {
        let Picture::Vector(tree) = svg(content) else {
            panic!("keine SVG-Datei");
        };
        draw_svg(&tree, FontSize::new(10, 20), Size::new(80, 40)).to_rgba8()
    }

    #[test]
    fn svg_fills_the_area_on_white_background() {
        let picture = drawn(r#"<rect width="10" height="10"/>"#);
        assert_eq!(picture.dimensions(), (800, 400));
        assert_eq!(picture.get_pixel(390, 200).0, [0, 0, 0, 255]);
        assert_eq!(picture.get_pixel(410, 200).0, [255, 255, 255, 255]);
        let protocol = fit(&Picker::halfblocks(), &svg(""), Size::new(80, 40)).unwrap();
        assert_eq!(protocol.size(), Size::new(80, 20));
    }

    #[test]
    fn svg_draws_text_but_no_linked_files() {
        let is_dark = |picture: image::RgbaImage| picture.pixels().any(|pixel| pixel.0[0] < 100);
        assert!(is_dark(drawn(r#"<text y="9">MM</text>"#)));
        let root = tempfile::tempdir().unwrap();
        let linked = root.path().join("schwarz.png");
        DynamicImage::new_rgb8(20, 10).save(&linked).unwrap();
        let image = |href: &str| format!(r#"<image width="20" height="10" href="{href}"/>"#);
        assert!(!is_dark(drawn(&image(linked.to_str().unwrap()))));
    }

    #[test]
    fn damaged_svg_fails_to_load() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("a.svg");
        fs::write(&path, "<svg><rect").unwrap();
        assert!(load(&path).is_err());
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
    fn fills_the_area_but_enlarges_at_most_twice() {
        // Halbblöcke rechnen mit 10 x 20 Pixeln je Zeichen.
        let picker = Picker::halfblocks();
        let size = |width, height| {
            fit(
                &picker,
                &Picture::Raster(DynamicImage::new_rgb8(width, height)),
                Size::new(80, 20),
            )
            .unwrap()
            .size()
        };
        assert_eq!(size(4000, 1000), Size::new(80, 10));
        assert_eq!(size(600, 100), Size::new(80, 7));
        assert_eq!(size(100, 100), Size::new(20, 10));
    }

    #[test]
    fn iterm_size_is_given_in_cells_and_device_pixels() {
        let font = parse_cell_size("\x1b]1337;ReportCellSize=17;8.5;2\x1b\\").unwrap();
        assert_eq!((font.width, font.height), (17, 34));
        assert!(parse_cell_size("\x1b]1337;ReportCellSize=17;8.5\x1b\\").is_none());

        #[allow(deprecated)]
        let mut picker = Picker::from_fontsize(font);
        picker.set_protocol_type(ProtocolType::Iterm2);
        let picture = Picture::Raster(DynamicImage::new_rgb8(3400, 1700));
        let Protocol::ITerm2(iterm) = fit(&picker, &picture, Size::new(100, 40)).unwrap() else {
            panic!("falsches Protokoll");
        };
        assert_eq!(iterm.size, Size::new(100, 25));
        assert!(iterm.data.contains(";width=100;height=25;"));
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
            #[allow(deprecated)]
            let mut picker = Picker::from_fontsize(FontSize::new(17, 34));
            picker.set_protocol_type(ProtocolType::Iterm2);
            let start = Instant::now();
            fit(&picker, &picture, Size::new(168, 52)).unwrap();
            println!("{name}: Einpassen iTerm2 Retina {:?}", start.elapsed());
        }
    }
}
