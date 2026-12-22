use krilla::{
    Data, Document,
    color::rgb,
    geom::{PathBuilder, Point, Rect, Size, Transform},
    image::Image,
    metadata::Metadata,
    num::NormalizedF32,
    page::PageSettings,
    paint::{Fill, FillRule},
    surface::Surface,
    text::{Font, GlyphId, KrillaGlyph, Tag},
};
use skrifa::{
    FontRef, MetadataProvider,
    instance::{Location, Size as FontSize},
};

use super::{AppState, images};
use crate::{
    error::AppError,
    i18n::{Lang, Texts},
    models::{Ingredient, Recipe, format_number},
};

const FONT: &[u8] = include_bytes!("../../assets/fonts/Gelasio.ttf");

const WIDTH: f32 = 595.0;
const HEIGHT: f32 = 842.0;
const MARGIN: f32 = 56.0;
const CONTENT_WIDTH: f32 = WIDTH - 2.0 * MARGIN;
const IMAGE_HEIGHT: f32 = 210.0;
const LINE_HEIGHT: f32 = 1.5;
const COLUMN_WIDTH: f32 = 90.0;
const COLUMN_GAP: f32 = 12.0;

const BLUE: [u8; 3] = [29, 63, 174];
const COCOA: [u8; 3] = [59, 29, 20];

pub async fn render(state: &AppState, recipe: Recipe, lang: Lang) -> Result<Vec<u8>, AppError> {
    let image = match &recipe.image {
        Some(name) => images::read(state, name).await,
        None => None,
    };
    let _slot = state
        .pdf_slots
        .acquire()
        .await
        .map_err(AppError::internal)?;
    tokio::task::spawn_blocking(move || draw(&recipe, image, lang))
        .await
        .map_err(AppError::internal)?
        .map_err(AppError::internal)
}

fn draw(recipe: &Recipe, image: Option<Vec<u8>>, lang: Lang) -> anyhow::Result<Vec<u8>> {
    let image = image.and_then(|jpeg| Image::from_jpeg(Data::from(jpeg), true).ok());
    let layout = Layout::new(recipe, lang.texts(), image.is_some())?;

    let mut document = Document::new();
    document.set_metadata(
        Metadata::new()
            .title(recipe.title.clone())
            .language(lang.code().to_owned())
            .creator("Cocookies".to_owned()),
    );
    let settings =
        PageSettings::from_wh(WIDTH, HEIGHT).ok_or_else(|| anyhow::anyhow!("invalid page size"))?;
    for (number, lines) in layout.pages.iter().enumerate() {
        let mut page = document.start_page_with(settings.clone());
        let mut surface = page.surface();
        if let (0, Some(image)) = (number, &image) {
            draw_image(&mut surface, image);
        }
        for line in lines {
            line.draw(&mut surface);
        }
        surface.finish();
        page.finish();
    }
    document.finish().map_err(|e| anyhow::anyhow!("{e:?}"))
}

fn draw_image(surface: &mut Surface, image: &Image) {
    let (width, height) = image.size();
    let (width, height) = (width as f32, height as f32);
    let scale = (CONTENT_WIDTH / width).max(IMAGE_HEIGHT / height);
    let (Some(frame), Some(size)) = (
        Rect::from_xywh(MARGIN, MARGIN, CONTENT_WIDTH, IMAGE_HEIGHT),
        Size::from_wh(width * scale, height * scale),
    ) else {
        return;
    };
    let mut path = PathBuilder::new();
    path.push_rect(frame);
    let Some(path) = path.finish() else {
        return;
    };

    surface.push_clip_path(&path, &FillRule::NonZero);
    surface.push_transform(&Transform::from_translate(
        MARGIN + (CONTENT_WIDTH - size.width()) / 2.0,
        MARGIN + (IMAGE_HEIGHT - size.height()) / 2.0,
    ));
    surface.draw_image(image.clone(), size);
    surface.pop();
    surface.pop();
}

struct Face {
    font: Font,
    weight: f32,
}

impl Face {
    fn new(weight: f32) -> anyhow::Result<Self> {
        let font = Font::new_variable(Data::from(FONT), 0, &[(Tag::new(b"wght"), weight)])
            .ok_or_else(|| anyhow::anyhow!("the embedded font is not valid"))?;
        Ok(Self { font, weight })
    }

    fn glyphs(&self, text: &str) -> anyhow::Result<Vec<KrillaGlyph>> {
        let font = FontRef::new(FONT)?;
        let location: Location = font.axes().location([("wght", self.weight)]);
        let units = f32::from(font.metrics(FontSize::unscaled(), &location).units_per_em);
        let metrics = font.glyph_metrics(FontSize::unscaled(), &location);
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

struct Style {
    face: Face,
    size: f32,
    color: [u8; 3],
}

impl Style {
    fn width(&self, text: &str) -> anyhow::Result<f32> {
        let glyphs = self.face.glyphs(text)?;
        Ok(glyphs.iter().map(|glyph| glyph.x_advance).sum::<f32>() * self.size)
    }

    fn lines(&self, text: &str, max_width: f32) -> anyhow::Result<Vec<String>> {
        let mut lines = Vec::new();
        for paragraph in text.lines() {
            let glyphs = self.face.glyphs(paragraph)?;
            let wrapped = wrap(paragraph, &glyphs, max_width / self.size);
            lines.extend(wrapped.into_iter().map(str::to_owned));
        }
        Ok(lines)
    }
}

struct Line {
    x: f32,
    y: f32,
    size: f32,
    color: [u8; 3],
    font: Font,
    text: String,
    glyphs: Vec<KrillaGlyph>,
}

impl Line {
    fn draw(&self, surface: &mut Surface) {
        let [red, green, blue] = self.color;
        surface.set_fill(Some(Fill {
            paint: rgb::Color::new(red, green, blue).into(),
            opacity: NormalizedF32::ONE,
            rule: FillRule::NonZero,
        }));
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

struct Layout {
    pages: Vec<Vec<Line>>,
    y: f32,
}

impl Layout {
    fn new(recipe: &Recipe, t: &Texts, has_image: bool) -> anyhow::Result<Self> {
        let style = |weight, size, color| -> anyhow::Result<Style> {
            Ok(Style {
                face: Face::new(weight)?,
                size,
                color,
            })
        };
        let title = style(700.0, 28.0, BLUE)?;
        let heading = style(700.0, 16.0, BLUE)?;
        let body = style(400.0, 11.5, COCOA)?;
        let strong = style(700.0, 11.5, COCOA)?;

        let mut layout = Self {
            pages: vec![Vec::new()],
            y: MARGIN,
        };
        if has_image {
            layout.y += IMAGE_HEIGHT + 20.0;
        }
        layout.text(&recipe.title, &title)?;
        if let Some(description) = &recipe.description {
            layout.text(description, &body)?;
        }
        layout.space(4.0);
        layout.text(&summary(recipe, t), &strong)?;

        layout.heading(t.ingredients, &heading)?;
        let amounts: Vec<String> = recipe.ingredients.iter().map(amount).collect();
        let mut column = COLUMN_WIDTH;
        for amount in &amounts {
            column = column.max(strong.width(amount)? + COLUMN_GAP);
        }
        let column = column.min(CONTENT_WIDTH / 3.0);
        for (ingredient, amount) in recipe.ingredients.iter().zip(&amounts) {
            let mut text = ingredient.name.clone();
            if let Some(notes) = &ingredient.notes {
                text.push_str(&format!(" ({notes})"));
            }
            layout.row((amount, &strong), (&text, &body), column)?;
        }

        layout.heading(t.steps, &heading)?;
        for (number, step) in recipe.steps.iter().enumerate() {
            let mut text = step.instructions.clone();
            if let Some(duration) = step.duration {
                text.push_str(&format!(" ({duration} min)"));
            }
            let number = format!("{}.", number + 1);
            layout.row((&number, &strong), (&text, &body), 36.0)?;
            layout.space(5.0);
        }

        if let Some(nutrition) = &recipe.nutrition {
            let portion = format_number(nutrition.serving_size_value);
            let title = format!(
                "{} ({portion} {})",
                t.nutrition, nutrition.serving_size_unit
            );
            layout.heading(&title, &heading)?;
            for (label, value) in t.nutrients.iter().zip(nutrition.nutrients()) {
                if let Some(value) = value {
                    let value = format_number(value);
                    layout.row((&value, &strong), (label, &body), COLUMN_WIDTH)?;
                }
            }
        }
        Ok(layout)
    }

    fn space(&mut self, height: f32) {
        self.y += height;
    }

    fn reserve(&mut self, height: f32) {
        if self.y + height > HEIGHT - MARGIN {
            self.pages.push(Vec::new());
            self.y = MARGIN;
        }
    }

    fn heading(&mut self, text: &str, style: &Style) -> anyhow::Result<()> {
        self.space(16.0);
        self.reserve(70.0);
        self.text(text, style)?;
        self.space(4.0);
        Ok(())
    }

    fn text(&mut self, text: &str, style: &Style) -> anyhow::Result<()> {
        for line in style.lines(text, CONTENT_WIDTH)? {
            self.reserve(style.size * LINE_HEIGHT);
            self.push_line(&line, style, 0.0)?;
            self.space(style.size * LINE_HEIGHT);
        }
        Ok(())
    }

    /// Two texts side by side. The second one starts at `column`.
    fn row(
        &mut self,
        (label, label_style): (&str, &Style),
        (text, style): (&str, &Style),
        column: f32,
    ) -> anyhow::Result<()> {
        let labels = label_style.lines(label, column - COLUMN_GAP)?;
        let texts = style.lines(text, CONTENT_WIDTH - column)?;
        for number in 0..labels.len().max(texts.len()) {
            self.reserve(style.size * LINE_HEIGHT);
            if let Some(line) = labels.get(number) {
                self.push_line(line, label_style, 0.0)?;
            }
            if let Some(line) = texts.get(number) {
                self.push_line(line, style, column)?;
            }
            self.space(style.size * LINE_HEIGHT);
        }
        Ok(())
    }

    fn push_line(&mut self, text: &str, style: &Style, indent: f32) -> anyhow::Result<()> {
        let line = Line {
            x: MARGIN + indent,
            y: self.y + style.size,
            size: style.size,
            color: style.color,
            font: style.face.font.clone(),
            text: text.to_owned(),
            glyphs: style.face.glyphs(text)?,
        };
        if let Some(page) = self.pages.last_mut() {
            page.push(line);
        }
        Ok(())
    }
}

fn amount(ingredient: &Ingredient) -> String {
    let quantity = ingredient.quantity.map(format_number);
    let amount = [quantity, ingredient.unit.clone()];
    amount.into_iter().flatten().collect::<Vec<_>>().join(" ")
}

fn summary(recipe: &Recipe, t: &Texts) -> String {
    let time = |label: &str, minutes: Option<u32>| minutes.map(|m| format!("{label}: {m} min"));
    [
        time(t.prep_time, recipe.prep_time),
        time(t.cook_time, recipe.cook_time),
        Some(format!("{}: {}", t.servings, recipe.servings)),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join("     ")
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
    use crate::models::{Nutrition, Step};

    #[test]
    fn wraps_text() -> anyhow::Result<()> {
        let face = Face::new(400.0)?;
        let wrapped = |text: &str| -> anyhow::Result<Vec<String>> {
            let glyphs = face.glyphs(text)?;
            let lines = wrap(text, &glyphs, 5.0);
            Ok(lines.into_iter().map(str::to_owned).collect())
        };
        assert_eq!(wrapped("corto")?, ["corto"]);
        assert_eq!(wrapped("")?, [""]);

        let text = "Añade la harina y el azúcar";
        let lines = wrapped(text)?;
        assert!(lines.len() > 1);
        assert_eq!(lines.join(" "), text);

        let word = "supercalifragilístico".repeat(3);
        assert_eq!(wrapped(&word)?.concat(), word);
        Ok(())
    }

    #[test]
    fn amounts_do_not_overlap_names() -> anyhow::Result<()> {
        let units = [
            "g",
            "cucharadita",
            "cucharadas soperas bien colmadas y prensadas",
        ];
        let recipe = Recipe {
            ingredients: units
                .map(|unit| Ingredient {
                    name: "Levadura".into(),
                    quantity: Some(0.5),
                    unit: Some(unit.into()),
                    notes: None,
                })
                .into(),
            ..Default::default()
        };
        let layout = Layout::new(&recipe, Lang::Es.texts(), false)?;
        let lines = &layout.pages[0];
        let names: Vec<&Line> = lines
            .iter()
            .filter(|line| line.text == "Levadura")
            .collect();
        assert_eq!(names.len(), 3);
        for amount in lines
            .iter()
            .filter(|line| line.x < names[0].x && line.y >= names[0].y)
        {
            let width: f32 = amount.glyphs.iter().map(|glyph| glyph.x_advance).sum();
            assert!(
                amount.x + width * amount.size < names[0].x,
                "{}",
                amount.text
            );
        }
        Ok(())
    }

    #[test]
    fn long_recipes_use_several_pages() -> anyhow::Result<()> {
        let recipe = Recipe {
            title: "Paella 🥘".into(),
            servings: 4,
            ingredients: vec![Ingredient {
                name: "Arroz".into(),
                quantity: Some(400.0),
                unit: Some("g".into()),
                notes: Some("bomba".into()),
            }],
            steps: vec![
                Step {
                    instructions: "Remover sin parar. ".repeat(30),
                    duration: Some(5),
                };
                20
            ],
            nutrition: Some(Nutrition::default()),
            ..Default::default()
        };
        assert!(Layout::new(&recipe, Lang::Es.texts(), true)?.pages.len() > 2);

        assert!(draw(&recipe, Some(b"not an image".to_vec()), Lang::En)?.starts_with(b"%PDF"));
        Ok(())
    }
}
