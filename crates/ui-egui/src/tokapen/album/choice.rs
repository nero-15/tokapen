//! The preview and the committed paper use the same rotation, crop and tracing.
use super::*;
use image::{RgbaImage, imageops};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Subject {
    Photo(u128),
    Background(usize),
}

impl Subject {
    pub(super) fn photo(self) -> Option<u128> {
        match self {
            Self::Photo(id) => Some(id),
            Self::Background(_) => None,
        }
    }
    pub(super) fn open(self, album: &Album) -> Result<Document, String> {
        match self {
            Self::Photo(id) => files::open(&album.root, id).map_err(|_| FAILED.into()),
            Self::Background(index) => backgrounds::document(index).ok_or_else(|| FAILED.into()),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Use {
    Paper,
    Coloring,
    Sticker,
    Reference,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Plan {
    pub use_as: Use,
    pub crop: bool,
    pub turns: u8,
}

fn pixels(image: RgbaImage) -> Result<Document, String> {
    let size = Size::new(image.width(), image.height());
    let mut doc = Document::with_background("写真", size, ColorMode::Rgb, SampleType::U8, Color::WHITE);
    let bounds = doc.bounds();
    doc.layers[0].surface_mut().ok_or(FAILED)?.try_write_interleaved(bounds, image.as_raw()).map_err(|_| FAILED)?;
    Ok(doc)
}

impl Plan {
    fn transform(self, source: Document, size: Size) -> Result<Document, String> {
        if !self.crop && self.turns == 0 {
            return Ok(source);
        }
        let data = source.layers.first().and_then(|l| l.surface()).ok_or(FAILED)?.try_to_interleaved(source.bounds()).map_err(|_| FAILED)?;
        let image = RgbaImage::from_raw(source.size.width, source.size.height, data).ok_or(FAILED)?;
        drop(source);
        let rotated = match self.turns % 4 {
            1 => imageops::rotate90(&image),
            2 => imageops::rotate180(&image),
            3 => imageops::rotate270(&image),
            _ => image,
        };
        if !self.crop {
            return pixels(rotated);
        }
        let (w, h) = rotated.dimensions();
        let scale = (w as f64 / size.width as f64).min(h as f64 / size.height as f64);
        let cw = ((scale * size.width as f64).round() as u32).clamp(1, w);
        let ch = ((scale * size.height as f64).round() as u32).clamp(1, h);
        pixels(imageops::crop_imm(&rotated, (w - cw) / 2, (h - ch) / 2, cw, ch).to_image())
    }

    pub(super) fn render(self, source: Document, size: Size) -> Result<Document, String> {
        let image = self.transform(source, size)?;
        let mode = match self.use_as {
            Use::Coloring => photo::Mode::Coloring,
            Use::Paper => photo::Mode::Photo,
            Use::Sticker | Use::Reference => return Ok(image),
        };
        photo::on_paper(&image, size, mode, self.crop).ok_or_else(|| FAILED.into())
    }
}

pub(super) struct Choice {
    pub subject: Subject,
    pub name: String,
    pub plan: Plan,
    pub preview: TextureHandle,
    // Retain only a reduced rendering between edits. Originals and paths never
    // enter the album, and rotating four times cannot accumulate resampling loss.
    source: Document,
}

impl Choice {
    pub(super) fn new(ctx: &Context, album: &Album, subject: Subject, name: String) -> Result<Self, String> {
        let source = match subject {
            Subject::Background(index) => backgrounds::preview(index).ok_or(FAILED)?,
            Subject::Photo(_) => subject.open(album)?,
        };
        let source = if source.size.width.max(source.size.height) > 1240 {
            let t = photocraft_compose::thumbnail(&source, 1240);
            pixels(RgbaImage::from_raw(t.width, t.height, t.pixels).ok_or(FAILED)?)?
        } else {
            source
        };
        let use_as = if album.from_drawing && subject.photo().is_some() { Use::Sticker } else { Use::Paper };
        let plan = Plan { use_as, crop: false, turns: 0 };
        let preview = Self::texture(ctx, plan, &source)?;
        Ok(Self { subject, name, plan, preview, source })
    }

    fn texture(ctx: &Context, plan: Plan, source: &Document) -> Result<TextureHandle, String> {
        let doc = plan.render(source.clone(), Size::new(1240, 877))?;
        let t = photocraft_compose::thumbnail(&doc, 900);
        Ok(ctx.load_texture(
            "album-choice",
            egui::ColorImage::from_rgba_unmultiplied([t.width as usize, t.height as usize], &t.pixels),
            egui::TextureOptions::LINEAR,
        ))
    }

    pub(super) fn update(&mut self, ctx: &Context, plan: Plan) -> Result<(), String> {
        if self.plan != plan {
            self.preview = Self::texture(ctx, plan, &self.source)?;
            self.plan = plan;
            ctx.request_repaint();
        }
        Ok(())
    }
}
