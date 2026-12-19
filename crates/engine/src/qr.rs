use crate::Result;
use base64::{Engine, engine::general_purpose::STANDARD};
use chuma_model::MAX_IMAGE;
use image::{ImageReader, Limits};
use qrcode::{QrCode, render::svg};
use std::io::Cursor;

pub fn encode(link: &str) -> Result<String> {
    let code =
        QrCode::new(link).map_err(|_| "Профиль слишком большой для QR-кода. Скопируйте JSON.")?;
    let svg = code
        .render::<svg::Color>()
        .min_dimensions(512, 512)
        .quiet_zone(true)
        .build();
    Ok(format!(
        "data:image/svg+xml;base64,{}",
        STANDARD.encode(svg)
    ))
}
pub fn decode(encoded: &str) -> Result<String> {
    if encoded.len() > MAX_IMAGE.div_ceil(3) * 4 {
        return Err("Размер изображения превышает 10 МБ.".into());
    }
    let bytes = STANDARD
        .decode(encoded)
        .map_err(|_| "Не удалось прочитать изображение.")?;
    let mut limits = Limits::default();
    limits.max_image_height = Some(5000);
    limits.max_image_width = Some(5000);
    limits.max_alloc = Some(96 * 1024 * 1024);
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| "Неизвестный тип файла.")?;
    reader.limits(limits);
    let img = reader
        .decode()
        .map_err(|_| "Выберите PNG, JPEG или WebP размером до 5000 × 5000.")?
        .into_luma8();
    let mut image = rqrr::PreparedImage::prepare(img);
    let codes: Vec<String> = image
        .detect_grids()
        .into_iter()
        .filter_map(|g| g.decode().ok().map(|(_, text)| text))
        .collect();
    if codes.is_empty() {
        return Err("Не удалось распознать QR-код. Попробуйте более крупное изображение.".into());
    }
    Ok(codes.join("\n"))
}

#[test]
fn qr_png_roundtrip() {
    let text = "socks5://example.org:8080#Example";
    let code = QrCode::new(text).unwrap();
    let n = code.width() as u32;
    let img = image::GrayImage::from_fn((n + 8) * 6, (n + 8) * 6, |x, y| {
        let (x, y) = (x / 6, y / 6);
        let black = (4..n + 4).contains(&x)
            && (4..n + 4).contains(&y)
            && code[((x - 4) as usize, (y - 4) as usize)] == qrcode::Color::Dark;
        image::Luma([if black { 0 } else { 255 }])
    });
    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png).unwrap();
    assert_eq!(decode(&STANDARD.encode(buf.into_inner())).unwrap(), text);
    assert!(
        encode(text)
            .unwrap()
            .starts_with("data:image/svg+xml;base64,")
    );
}
