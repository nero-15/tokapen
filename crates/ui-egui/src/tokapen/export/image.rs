//! One visible raster for all formats. Discard names, hidden layers, EXIF and paths.
use super::{
    Kind, Outcome,
    files::FAILED,
    plan::{Plan, fits},
};
use photocraft_doc::Document;
use photocraft_io::pdf::{PrintImage, PrintPage, print_pdf};

pub(in crate::tokapen) const A4: (f64, f64) = (297. * 72. / 25.4, 210. * 72. / 25.4);

#[cfg(test)]
pub(in crate::tokapen) fn fit(width: u32, height: u32) -> (f64, f64, f64, f64) {
    place(width, height, A4, 0.)
}

pub(super) fn place(width: u32, height: u32, paper: (f64, f64), margin: f64) -> (f64, f64, f64, f64) {
    let (w, h) = (width as f64, height as f64);
    let scale = ((paper.0 - 2. * margin) / w).min((paper.1 - 2. * margin) / h);
    ((paper.0 - w * scale) / 2., (paper.1 - h * scale) / 2., w * scale, h * scale)
}

pub(in crate::tokapen) fn render(doc: &Document) -> Outcome<PrintImage> {
    let plan = Plan::for_document(doc)?;
    let image = flatten(doc, &plan)?;
    if image.data.iter().all(|v| *v == 255) {
        return Err("絵を描いてから書き出してください。");
    }
    Ok(image)
}

pub(super) fn flatten(doc: &Document, plan: &Plan) -> Outcome<PrintImage> {
    let [width, height] = plan.source;
    let area = u64::from(width) * u64::from(height);
    let pixels = photocraft_compose::flatten(doc);
    if pixels.px.len() as u64 != area {
        return Err(FAILED);
    }
    let mut data = Vec::with_capacity(area as usize * 3);
    for &[r, g, b, a] in &pixels.px {
        let channel = |v: f32| ((1. + (v - 1.) * a).clamp(0., 1.) * 255.).round() as u8;
        data.extend_from_slice(&[channel(r), channel(g), channel(b)]);
    }
    Ok(PrintImage { width, height, channels: 3, data, icc: None })
}

pub(in crate::tokapen) fn encode(image: PrintImage, kind: Kind) -> Outcome<Vec<u8>> {
    let plan = Plan::new(image.width, image.height);
    encode_with(image, kind, &plan)
}

pub(super) fn encode_with(image: PrintImage, kind: Kind, plan: &Plan) -> Outcome<Vec<u8>> {
    use photocraft_codecs::{ChannelLayout, EncodeOptions, Format, Image};
    plan.validate()?;
    if plan.size != [image.width, image.height]
        || !matches!(image.channels, 3 | 4)
        || image.channels == 4 && !kind.alpha()
        || image.data.len() != (image.width * image.height) as usize * image.channels as usize
    {
        return Err(FAILED);
    }
    let format = match kind {
        Kind::Pdf => {
            let paper = plan.points();
            let rect = place(image.width, image.height, paper, plan.paper_margin());
            // This API serializes a single PDF in memory and never opens a print backend.
            let bytes = print_pdf(&PrintPage { paper, rect, image: Some(image), ..Default::default() });
            return bytes.starts_with(b"%PDF-").then_some(bytes).ok_or(FAILED);
        }
        Kind::Png => Format::Png,
        Kind::Jpeg => Format::Jpeg,
        Kind::Tiff => Format::Tiff,
        Kind::WebP => Format::WebP,
    };
    let layout = if image.channels == 4 { ChannelLayout::Rgba } else { ChannelLayout::Rgb };
    let image = Image::from_u8(image.width, image.height, layout, image.data).map_err(|_| FAILED)?;
    let options = EncodeOptions {
        jpeg_quality: plan.quality,
        jpeg_chroma_subsampling: false,
        webp_lossless: plan.lossless,
        webp_quality: plan.quality,
        ..Default::default()
    };
    photocraft_codecs::encode(&image, format, &options).map_err(|_| FAILED)
}

// Construct a clean layer tree. White ink is paint, so deriving alpha from
// an already flattened white page would destroy both white and pale strokes.
pub(super) fn sticker(doc: &Document) -> Option<PrintImage> {
    let (line, color) = crate::tokapen::paper::child_layers(doc).ok()?;
    let (width, height) = (doc.size.width, doc.size.height);
    if line.is_none() || !fits([width, height]) {
        return None;
    }
    let mut sheet = Document::new("", doc.size, doc.mode, doc.depth);
    for layer in doc.layers.iter().filter(|l| l.visible && l.surface().is_some() && (Some(l.id) == line || Some(l.id) == color)) {
        sheet.layers.push(layer.clone());
    }
    if sheet.layers.is_empty() {
        return None;
    }
    let pixels = photocraft_compose::flatten(&sheet);
    if pixels.px.len() != (width * height) as usize {
        return None;
    }
    let mut visible = false;
    let mut data = Vec::with_capacity(pixels.px.len() * 4);
    for &[r, g, b, a] in &pixels.px {
        let u = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
        let alpha = u(a);
        if alpha == 0 {
            data.extend([0; 4]);
        } else {
            visible = true;
            data.extend([u(r), u(g), u(b), alpha]);
        }
    }
    visible.then_some(PrintImage { width, height, channels: 4, data, icc: None })
}

/// Resample the bounded crop only, using associated alpha while filtering.
/// The same integer geometry drives the drawing overlay and saved pixels.
pub(super) fn resize(src: &PrintImage, plan: &Plan) -> Outcome<PrintImage> {
    use ::image::{
        Rgba, RgbaImage,
        imageops::{FilterType, resize as scaled},
    };
    plan.validate()?;
    let c = src.channels as usize;
    if !matches!(c, 3 | 4) || plan.source != [src.width, src.height] || src.data.len() != (src.width * src.height) as usize * c {
        return Err(FAILED);
    }
    let region = plan.area();
    if plan.size == plan.source && region.size() == plan.source {
        return Ok(src.clone());
    }
    let [x, y, w, h] = plan.content();
    let [width, height] = plan.size;
    let mut data = vec![if c == 3 { 255 } else { 0 }; (width * height) as usize * c];
    let index = |a, b| ((b + region.y) * src.width + (a + region.x)) as usize * c;
    if region.size() == [w, h] {
        let count = w as usize * c;
        for row in 0..h {
            let start = index(0, row);
            let dst = ((y + row) * width + x) as usize * c;
            data[dst..dst + count].copy_from_slice(&src.data[start..start + count]);
        }
    } else {
        let cut = RgbaImage::from_fn(region.w, region.h, |a, b| {
            let i = index(a, b);
            let alpha = if c == 4 { src.data[i + 3] } else { 255 };
            let mul = |channel: u8| ((channel as u16 * alpha as u16 + 127) / 255) as u8;
            Rgba([mul(src.data[i]), mul(src.data[i + 1]), mul(src.data[i + 2]), alpha])
        });
        let samples = scaled(&cut, w, h, FilterType::Triangle);
        for (a, b, px) in samples.enumerate_pixels() {
            let i = ((y + b) * width + x + a) as usize * c;
            let alpha = px[3];
            if alpha > 0 {
                for channel in 0..3 {
                    data[i + channel] = ((px[channel] as u16 * 255 + alpha as u16 / 2) / alpha as u16).min(255) as u8;
                }
                if c == 4 {
                    data[i + 3] = alpha
                }
            }
        }
    }
    Ok(PrintImage { width, height, channels: src.channels, data, icc: None })
}

pub(super) fn texture(ctx: &egui::Context, image: &PrintImage) -> Outcome<egui::TextureHandle> {
    let c = image.channels as usize;
    let (w, h) = (image.width, image.height);
    if !fits([w, h]) || !matches!(c, 3 | 4) || image.data.len() != (w * h) as usize * c {
        return Err(FAILED);
    }
    let scale = (w.max(h) as f32 / 1024.).max(1.);
    let width = (w as f32 / scale).round().max(1.) as usize;
    let height = (h as f32 / scale).round().max(1.) as usize;
    let mut rgba = Vec::with_capacity(width * height * 4);
    let sample = |n: usize, src: u32, dst: usize| n * (src as usize - 1) / (dst - 1).max(1);
    for row in 0..height {
        for col in 0..width {
            let i = (sample(row, h, height) * w as usize + sample(col, w, width)) * c;
            rgba.extend_from_slice(&image.data[i..i + c]);
            if c == 3 {
                rgba.push(255);
            }
        }
    }
    Ok(ctx.load_texture("tokapen-copy", egui::ColorImage::from_rgba_unmultiplied([width, height], &rgba), egui::TextureOptions::LINEAR))
}
