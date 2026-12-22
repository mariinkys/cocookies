mod shapes;
mod text;

use krilla::{
    Data, Document,
    geom::{Path, Size, Transform},
    image::Image,
    metadata::Metadata,
    page::PageSettings,
    paint::FillRule,
    surface::Surface,
};

use super::{AppState, images};
use crate::{
    error::AppError,
    i18n::{Lang, Texts},
    models::{Ingredient, Recipe, format_number},
};
use shapes::{Area, Color, circles, fill, round_biscuit, steps};
use text::{Line, Style};

const LOGO: &[u8] = include_bytes!("../../../../public/android-chrome-192x192.png");

const WIDTH: f32 = 595.0;
const HEIGHT: f32 = 842.0;
const MARGIN: f32 = 56.0;
const CONTENT_WIDTH: f32 = WIDTH - 2.0 * MARGIN;
const LID_HEIGHT: f32 = 44.0;
const TOP: f32 = 82.0;
const BOTTOM: f32 = HEIGHT - 60.0;

const PHOTO_HEIGHT: f32 = 250.0;
const FRAME: f32 = 8.0;
const BUMP: f32 = 6.0;

const LINE_HEIGHT: f32 = 1.5;
const COLUMN_WIDTH: f32 = 90.0;
const COLUMN_GAP: f32 = 12.0;

const BLUE: Color = [29, 63, 174];
const PALE_BLUE: Color = [226, 233, 252];
const BUTTER: Color = [255, 211, 107];
const DOUGH: Color = [247, 213, 148];
const CRUST: Color = [219, 168, 80];
const COCOA: Color = [50, 24, 16];
const MUTED: Color = [107, 86, 80];
const WHITE: Color = [255; 3];

pub async fn render(state: &AppState, recipe: Recipe, lang: Lang) -> Result<Vec<u8>, AppError> {
    let photo = match &recipe.image {
        Some(name) => images::read(state, name).await,
        None => None,
    };
    let _slot = state
        .pdf_slots
        .acquire()
        .await
        .map_err(AppError::internal)?;
    tokio::task::spawn_blocking(move || draw(&recipe, photo, lang))
        .await
        .map_err(AppError::internal)?
        .map_err(AppError::internal)
}

fn draw(recipe: &Recipe, photo: Option<Vec<u8>>, lang: Lang) -> anyhow::Result<Vec<u8>> {
    let photo = photo.and_then(|jpeg| Image::from_jpeg(Data::from(jpeg), true).ok());
    let mut layout = Layout::new(recipe, lang.texts(), photo)?;
    layout.decorate(lang.texts())?;

    let mut document = Document::new();
    document.set_metadata(
        Metadata::new()
            .title(recipe.title.clone())
            .language(lang.code().to_owned())
            .creator("Cocookies".to_owned()),
    );
    let settings =
        PageSettings::from_wh(WIDTH, HEIGHT).ok_or_else(|| anyhow::anyhow!("invalid page size"))?;
    for items in &layout.pages {
        let mut page = document.start_page_with(settings.clone());
        let mut surface = page.surface();
        for item in items {
            item.draw(&mut surface);
        }
        surface.finish();
        page.finish();
    }
    document.finish().map_err(|e| anyhow::anyhow!("{e:?}"))
}

enum Item {
    Text(Line),
    Shape(Path, Color),
    Picture(Image, Area, f32),
}

impl Item {
    fn draw(&self, surface: &mut Surface) {
        match self {
            Self::Text(line) => line.draw(surface),
            Self::Shape(path, color) => {
                surface.set_fill(Some(fill(*color)));
                surface.draw_path(path);
            }
            Self::Picture(image, area, radius) => {
                let size = Size::from_wh(area.width, area.height);
                if let (Some(path), Some(size)) = (area.rounded(*radius), size) {
                    surface.push_clip_path(&path, &FillRule::NonZero);
                    surface.push_transform(&Transform::from_translate(area.x, area.y));
                    surface.draw_image(image.clone(), size);
                    surface.pop();
                    surface.pop();
                }
            }
        }
    }
}

struct Layout {
    pages: Vec<Vec<Item>>,
    y: f32,
}

impl Layout {
    fn new(recipe: &Recipe, t: &Texts, photo: Option<Image>) -> anyhow::Result<Self> {
        let display = Style::display(30.0, BLUE)?;
        let title = if display.can_write(&recipe.title) {
            display
        } else {
            Style::body(800.0, 28.0, BLUE)?
        };
        let heading = Style::display(17.0, BLUE)?;
        let body = Style::body(400.0, 11.5, COCOA)?;
        let strong = Style::body(700.0, 11.5, COCOA)?;

        let mut layout = Self {
            pages: vec![Vec::new()],
            y: TOP,
        };
        if let Some(photo) = photo {
            layout.photo(photo);
        }
        layout.text(&recipe.title, &title, 0.0)?;
        if let Some(description) = &recipe.description {
            layout.text(description, &body, 0.0)?;
        }
        layout.space(8.0);
        layout.tags(recipe, t)?;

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
            layout.checkbox(&body);
            layout.row((amount, &strong), (&text, &body), 18.0, column)?;
            layout.space(2.0);
        }

        layout.heading(t.steps, &heading)?;
        for (number, step) in recipe.steps.iter().enumerate() {
            let mut text = step.instructions.clone();
            if let Some(duration) = step.duration {
                text.push_str(&format!(" ({duration} min)"));
            }
            layout.step_number(number + 1)?;
            layout.text(&text, &body, 34.0)?;
            layout.space(11.0);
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
                    layout.row((&value, &strong), (label, &body), 0.0, COLUMN_WIDTH)?;
                }
            }
        }
        Ok(layout)
    }

    fn space(&mut self, height: f32) {
        self.y += height;
    }

    fn reserve(&mut self, height: f32) {
        if self.y + height > BOTTOM {
            self.pages.push(Vec::new());
            self.y = TOP;
        }
    }

    fn push(&mut self, item: Item) {
        if let Some(page) = self.pages.last_mut() {
            page.push(item);
        }
    }

    fn shape(&mut self, path: Option<Path>, color: Color) {
        if let Some(path) = path {
            self.push(Item::Shape(path, color));
        }
    }

    /// The whole photo, framed like a butter biscuit.
    fn photo(&mut self, photo: Image) {
        let (width, height) = photo.size();
        let (width, height) = (width as f32, height as f32);
        let edge = FRAME + BUMP;
        let scale = ((CONTENT_WIDTH - 2.0 * edge) / width)
            .min(PHOTO_HEIGHT / height)
            .min(1.0);
        let area = Area {
            x: (WIDTH - width * scale) / 2.0,
            y: self.y + edge,
            width: width * scale,
            height: height * scale,
        };
        self.shape(area.grow(FRAME).scalloped(BUMP), CRUST);
        self.shape(area.grow(FRAME).rounded(3.0), DOUGH);
        self.push(Item::Picture(photo, area, 4.0));
        self.space(area.height + 2.0 * edge + 14.0);
    }

    fn tags(&mut self, recipe: &Recipe, t: &Texts) -> anyhow::Result<()> {
        let style = Style::body(600.0, 10.0, COCOA)?;
        let time = |label: &str, minutes: Option<u32>| minutes.map(|m| format!("{label}: {m} min"));
        let tags = [
            (recipe.category.clone(), BUTTER),
            (recipe.difficulty.clone(), BUTTER),
            (time(t.prep_time, recipe.prep_time), PALE_BLUE),
            (time(t.cook_time, recipe.cook_time), PALE_BLUE),
            (
                Some(format!("{}: {}", t.servings, recipe.servings)),
                PALE_BLUE,
            ),
        ];

        let mut x = MARGIN;
        for (text, color) in tags {
            let lines = style.wrap(&text.unwrap_or_default(), CONTENT_WIDTH - 20.0)?;
            let Some(text) = lines.first() else {
                continue;
            };
            let width = style.width(text)? + 20.0;
            if x + width > MARGIN + CONTENT_WIDTH {
                x = MARGIN;
                self.space(26.0);
            }
            self.reserve(26.0);
            let area = Area {
                x,
                y: self.y,
                width,
                height: 20.0,
            };
            self.shape(area.rounded(10.0), color);
            self.push(Item::Text(style.line(text, x + 10.0, self.y + 13.5)?));
            x += width + 7.0;
        }
        self.space(26.0);
        Ok(())
    }

    fn heading(&mut self, text: &str, style: &Style) -> anyhow::Result<()> {
        self.space(14.0);
        self.reserve(70.0);
        self.text(text, style, 0.0)?;
        self.space(5.0);
        Ok(())
    }

    fn checkbox(&mut self, style: &Style) {
        self.reserve(style.size * LINE_HEIGHT);
        let area = Area {
            x: MARGIN,
            y: self.y + 2.0,
            width: 10.0,
            height: 10.0,
        };
        self.shape(area.rounded(3.0), BLUE);
        self.shape(area.grow(-1.2).rounded(2.0), WHITE);
    }

    fn step_number(&mut self, number: usize) -> anyhow::Result<()> {
        self.reserve(26.0);
        let style = Style::body(800.0, 10.0, COCOA)?;
        let number = number.to_string();
        let (x, y) = (MARGIN + 11.0, self.y + 7.5);
        self.shape(round_biscuit(x, y, 10.0), BUTTER);
        let left = x - style.width(&number)? / 2.0;
        self.push(Item::Text(style.line(&number, left, y + 3.5)?));
        Ok(())
    }

    fn text(&mut self, text: &str, style: &Style, indent: f32) -> anyhow::Result<()> {
        let height = style.size * LINE_HEIGHT;
        for line in style.wrap(text, CONTENT_WIDTH - indent)? {
            self.reserve(height);
            let line = style.line(&line, MARGIN + indent, self.y + style.size)?;
            self.push(Item::Text(line));
            self.space(height);
        }
        Ok(())
    }

    /// Two texts side by side. The second one starts `column` after the first.
    fn row(
        &mut self,
        (label, label_style): (&str, &Style),
        (text, style): (&str, &Style),
        indent: f32,
        column: f32,
    ) -> anyhow::Result<()> {
        let labels = label_style.wrap(label, column - COLUMN_GAP)?;
        let texts = style.wrap(text, CONTENT_WIDTH - indent - column)?;
        let x = MARGIN + indent;
        for number in 0..labels.len().max(texts.len()) {
            self.reserve(style.size * LINE_HEIGHT);
            let y = self.y + style.size;
            if let Some(line) = labels.get(number) {
                self.push(Item::Text(label_style.line(line, x, y)?));
            }
            if let Some(line) = texts.get(number) {
                self.push(Item::Text(style.line(line, x + column, y)?));
            }
            self.space(style.size * LINE_HEIGHT);
        }
        Ok(())
    }

    /// The lid of the tin on top of every page, and the signature at the bottom.
    fn decorate(&mut self, t: &Texts) -> anyhow::Result<()> {
        let brand = Style::display(19.0, BUTTER)?;
        let small = Style::body(600.0, 9.0, MUTED)?;
        let logo = Image::from_png(Data::from(LOGO), true).map_err(|e| anyhow::anyhow!(e))?;
        let lid = Area {
            x: 0.0,
            y: 0.0,
            width: WIDTH,
            height: LID_HEIGHT,
        };
        let logo_area = Area {
            x: MARGIN - 7.0,
            width: LID_HEIGHT,
            ..lid
        };
        let bumps: Vec<_> = steps(0.0, WIDTH, 7.5)
            .map(|x| (x, LID_HEIGHT, 7.5))
            .collect();
        let (x, y) = (MARGIN + 6.0, HEIGHT - 32.0);
        let chips = [
            (x - 2.0, y - 2.0, 1.2),
            (x + 2.2, y - 0.8, 1.2),
            (x - 0.4, y + 2.6, 1.2),
        ];

        let total = self.pages.len();
        for (number, page) in self.pages.iter_mut().enumerate() {
            let shapes = [
                (circles(&bumps), BLUE),
                (lid.rounded(0.0), BLUE),
                (circles(&[(x, y, 6.0)]), CRUST),
                (circles(&chips), COCOA),
            ];
            page.extend(
                shapes
                    .into_iter()
                    .filter_map(|(path, color)| Some(Item::Shape(path?, color))),
            );
            page.push(Item::Picture(logo.clone(), logo_area, 0.0));
            page.push(Item::Text(brand.line("Cocookies", MARGIN + 38.0, 29.0)?));
            page.push(Item::Text(small.line(t.made_with, x + 11.0, y + 3.0)?));
            let count = format!("{} / {total}", number + 1);
            let left = MARGIN + CONTENT_WIDTH - small.width(&count)?;
            page.push(Item::Text(small.line(&count, left, y + 3.0)?));
        }
        Ok(())
    }
}

fn amount(ingredient: &Ingredient) -> String {
    let quantity = ingredient.quantity.map(format_number);
    let amount = [quantity, ingredient.unit.clone()];
    amount.into_iter().flatten().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Nutrition, Step};

    fn lines(items: &[Item]) -> impl Iterator<Item = &Line> {
        items.iter().filter_map(|item| match item {
            Item::Text(line) => Some(line),
            _ => None,
        })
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
        let layout = Layout::new(&recipe, Lang::Es.texts(), None)?;
        let names: Vec<&Line> = lines(&layout.pages[0])
            .filter(|line| line.text == "Levadura")
            .collect();
        assert_eq!(names.len(), 3);
        for amount in
            lines(&layout.pages[0]).filter(|line| line.x < names[0].x && line.y >= names[0].y)
        {
            assert!(amount.x + amount.width() < names[0].x, "{}", amount.text);
        }
        Ok(())
    }

    #[test]
    fn photos_are_never_cut() -> anyhow::Result<()> {
        for (width, height) in [(1200, 300), (300, 1200), (1200, 1200), (20, 10)] {
            let mut jpeg = Vec::new();
            image::codecs::jpeg::JpegEncoder::new(&mut jpeg)
                .encode_image(&image::RgbImage::new(width, height))?;
            let photo = Image::from_jpeg(Data::from(jpeg), true).map_err(|e| anyhow::anyhow!(e))?;
            let layout = Layout::new(&Recipe::default(), Lang::Es.texts(), Some(photo))?;
            let area = layout.pages[0].iter().find_map(|item| match item {
                Item::Picture(_, area, _) => Some(*area),
                _ => None,
            });
            let area = area.expect("the photo is on the first page");
            let ratio = width as f32 / height as f32;
            assert!((area.width / area.height - ratio).abs() < 0.01);
            assert!(area.width < CONTENT_WIDTH && area.height <= PHOTO_HEIGHT);
        }
        Ok(())
    }

    #[test]
    fn long_recipes_use_several_pages() -> anyhow::Result<()> {
        let recipe = Recipe {
            title: "Paella 🥘".into(),
            servings: 4,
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
        let layout = Layout::new(&recipe, Lang::Es.texts(), None)?;
        assert!(layout.pages.len() > 2);
        for line in layout.pages.iter().flat_map(|page| lines(page)) {
            assert!(line.y <= BOTTOM && line.x + line.width() <= WIDTH - MARGIN + 1.0);
        }
        assert!(draw(&recipe, Some(b"not a photo".to_vec()), Lang::En)?.starts_with(b"%PDF"));
        Ok(())
    }
}
