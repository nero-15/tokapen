//! One visible raster for all formats. Discard names, hidden layers, EXIF and paths.
use super::{Kind, Outcome, files::FAILED};
use photocraft_doc::Document;
use photocraft_io::pdf::{PrintImage, PrintPage, print_pdf};

pub(in crate::tokapen) const A4: (f64, f64) = (297. * 72. / 25.4, 210. * 72. / 25.4);

pub(in crate::tokapen) fn fit(width: u32, height: u32) -> (f64, f64, f64, f64) {
    let (w, h) = (f64::from(width), f64::from(height));
    let scale = (A4.0 / w).min(A4.1 / h);
    ((A4.0 - w * scale) / 2., (A4.1 - h * scale) / 2., w * scale, h * scale)
}

pub(in crate::tokapen) fn render(doc: &Document) -> Outcome<PrintImage> {
    let (width, height) = (doc.size.width, doc.size.height);
    let area = u64::from(width) * u64::from(height);
    if !(1..=16_000_000).contains(&area) {
        return Err(FAILED);
    }
    let pixels = photocraft_compose::flatten(doc);
    if pixels.px.len() as u64 != area {
        return Err(FAILED);
    }
    let mut data = Vec::with_capacity(area as usize * 3);
    for &[r, g, b, a] in &pixels.px {
        let channel = |v: f32| ((1. + (v - 1.) * a).clamp(0., 1.) * 255.).round() as u8;
        data.extend_from_slice(&[channel(r), channel(g), channel(b)]);
    }
    if data.iter().all(|v| *v == 255) {
        return Err("えを かいてから かきだそう");
    }
    Ok(PrintImage { width, height, channels: 3, data, icc: None })
}

pub(in crate::tokapen) fn encode(image: PrintImage, kind: Kind) -> Outcome<Vec<u8>> {
    use photocraft_codecs::{ChannelLayout, EncodeOptions, Format, Image};
    let format = match kind {
        Kind::Pdf => {
            let rect = fit(image.width, image.height);
            // This API serializes a single PDF in memory and never opens a print backend.
            let bytes = print_pdf(&PrintPage { paper: A4, rect, image: Some(image), ..Default::default() });
            return bytes.starts_with(b"%PDF-").then_some(bytes).ok_or(FAILED);
        }
        Kind::Png => Format::Png,
        Kind::Jpeg => Format::Jpeg,
    };
    let image = Image::from_u8(image.width, image.height, ChannelLayout::Rgb, image.data).map_err(|_| FAILED)?;
    let options = EncodeOptions { jpeg_quality: 95, jpeg_chroma_subsampling: false, ..Default::default() };
    photocraft_codecs::encode(&image, format, &options).map_err(|_| FAILED)
}
