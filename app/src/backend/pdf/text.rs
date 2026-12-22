use krilla::{
    Data,
    geom::Point,
    surface::Surface,
    text::{Font, GlyphId, KrillaGlyph, Tag},
};
use skrifa::{
    FontRef, MetadataProvider,
    instance::{Location, Size},
};

use super::shapes::{Color, fill};

const DISPLAY: &[u8] = include_bytes!("../../../assets/fonts/BagelFatOne.ttf");
const BODY: &[u8] = include_bytes!("../../../assets/fonts/Figtree.ttf");

pub struct Style {
    data: &'static [u8],
    font: Font,
    weight: f32,
    pub size: f32,
    pub color: Color,
}

impl Style {
    pub fn display(size: f32, color: Color) -> anyhow::Result<Self> {
        Self::new(DISPLAY, 400.0, size, color)
    }

    pub fn body(weight: f32, size: f32, color: Color) -> anyhow::Result<Self> {
        Self::new(BODY, weight, size, color)
    }

    fn new(data: &'static [u8], weight: f32, size: f32, color: Color) -> anyhow::Result<Self> {
        let font = Font::new_variable(Data::from(data), 0, &[(Tag::new(b"wght"), weight)])
            .ok_or_else(|| anyhow::anyhow!("the embedded font is not valid"))?;
        Ok(Self {
            data,
            font,
            weight,
            size,
            color,
        })
    }

    pub fn can_write(&self, text: &str) -> bool {
        FontRef::new(self.data).is_ok_and(|font| {
            text.chars()
                .filter(|character| character.is_alphabetic())
                .all(|character| font.charmap().map(character).is_some())
        })
    }

    pub fn line(&self, text: &str, x: f32, y: f32) -> anyhow::Result<Line> {
        Ok(Line {
            x,
            y,
            size: self.size,
            color: self.color,
            font: self.font.clone(),
            glyphs: self.glyphs(text)?,
            text: text.to_owned(),
        })
    }

    pub fn width(&self, text: &str) -> anyhow::Result<f32> {
        Ok(self.line(text, 0.0, 0.0)?.width())
    }

    pub fn wrap(&self, text: &str, max_width: f32) -> anyhow::Result<Vec<String>> {
        let mut lines = Vec::new();
        for paragraph in text.lines() {
            let glyphs = self.glyphs(paragraph)?;
            let wrapped = wrap(paragraph, &glyphs, max_width / self.size);
            lines.extend(wrapped.into_iter().map(str::to_owned));
        }
        Ok(lines)
    }

    fn glyphs(&self, text: &str) -> anyhow::Result<Vec<KrillaGlyph>> {
        let font = FontRef::new(self.data)?;
        let location: Location = font.axes().location([("wght", self.weight)]);
        let units = f32::from(font.metrics(Size::unscaled(), &location).units_per_em);
        let metrics = font.glyph_metrics(Size::unscaled(), &location);
        let charmap = font.charmap();

        let glyphs = text.char_indices().filter_map(|(start, character)| {
            let id = charmap.map(character)?;
            let advance = metrics.advance_width(id)? / units;
            let range = start..start + character.len_utf8();
            let id = GlyphId::new(id.to_u32());
            Some(KrillaGlyph::new(id, advance, 0.0, 0.0, 0.0, range, None))
        });
        Ok(glyphs.collect())
    }
}

pub struct Line {
    pub x: f32,
    pub y: f32,
    pub text: String,
    size: f32,
    color: Color,
    font: Font,
    glyphs: Vec<KrillaGlyph>,
}

impl Line {
    pub fn width(&self) -> f32 {
        let width: f32 = self.glyphs.iter().map(|glyph| glyph.x_advance).sum();
        width * self.size
    }

    pub fn draw(&self, surface: &mut Surface) {
        surface.set_fill(Some(fill(self.color)));
        surface.draw_glyphs(
            Point::from_xy(self.x, self.y),
            &self.glyphs,
            self.font.clone(),
            &self.text,
            self.size,
            false,
        );
    }
}

/// Breaks at the last space that fits, or in the middle of a word that is too long.
fn wrap<'a>(text: &'a str, glyphs: &[KrillaGlyph], max_width: f32) -> Vec<&'a str> {
    let mut lines = Vec::new();
    let (mut start, mut last_space, mut width) = (0, None, 0.0);
    let mut index = 0;
    while index < glyphs.len() {
        let glyph = &glyphs[index];
        let position = glyph.text_range.start;
        if text[position..].starts_with(' ') {
            last_space = Some(index);
        }
        width += glyph.x_advance;
        if width > max_width && position > start {
            let (end, next) = match last_space {
                Some(space) => (glyphs[space].text_range.start, space + 1),
                None => (position, index),
            };
            lines.push(&text[start..end]);
            start = glyphs
                .get(next)
                .map_or(text.len(), |glyph| glyph.text_range.start);
            (index, last_space, width) = (next, None, 0.0);
            continue;
        }
        index += 1;
    }
    lines.push(&text[start..]);
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_text() -> anyhow::Result<()> {
        let style = Style::body(400.0, 1.0, [0; 3])?;
        assert_eq!(style.wrap("corto", 5.0)?, ["corto"]);
        assert_eq!(style.wrap("a\n\nb", 5.0)?, ["a", "", "b"]);

        let text = "Añade la harina y el azúcar";
        let lines = style.wrap(text, 5.0)?;
        assert!(lines.len() > 1);
        assert_eq!(lines.join(" "), text);

        let word = "supercalifragilístico".repeat(3);
        assert_eq!(style.wrap(&word, 5.0)?.concat(), word);
        Ok(())
    }

    #[test]
    fn knows_which_letters_it_has() -> anyhow::Result<()> {
        let display = Style::display(1.0, [0; 3])?;
        assert!(display.can_write("¡Piñata de crème brûlée, 2 €! 🥘"));
        assert!(!display.can_write("Żurek"));
        assert!(Style::body(400.0, 1.0, [0; 3])?.can_write("Żurek"));
        Ok(())
    }
}
