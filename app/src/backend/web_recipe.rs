//! Reads the recipe that many websites publish for search engines, as JSON-LD of schema.org.

use serde_json::{Deserializer, Value};

use super::html::{self, Page};
use crate::{
    i18n::Lang,
    models::{Ingredient, Nutrition, Recipe, Step},
};

const DEFAULT_SERVINGS: u32 = 4;
const MAX_LINES: usize = 500;
const MAX_INGREDIENT_CHARS: usize = 1000;

const FRACTIONS: [(char, &str); 14] = [
    ('½', "1/2"),
    ('⅓', "1/3"),
    ('⅔', "2/3"),
    ('¼', "1/4"),
    ('¾', "3/4"),
    ('⅕', "1/5"),
    ('⅖', "2/5"),
    ('⅗', "3/5"),
    ('⅙', "1/6"),
    ('⅚', "5/6"),
    ('⅛', "1/8"),
    ('⅜', "3/8"),
    ('⅝', "5/8"),
    ('⅞', "7/8"),
];

const UNITS: &str = " \
    g gr grs gramo gramos kg kgs kilo kilos mg ml mililitro mililitros cc cl dl l lt litro litros \
    cucharada cucharadas cda cdas cucharadita cucharaditas cdta cdtas cdita cditas \
    taza tazas vaso vasos vasito vasitos copa copas chorro chorrito chorritos \
    pizca pizcas puñado puñados pellizco diente dientes hoja hojas rama ramas ramita ramitas \
    manojo manojos lata latas bote botes tarro tarros sobre sobres paquete paquetes \
    loncha lonchas rebanada rebanadas rodaja rodajas trozo trozos lámina láminas filete filetes \
    gram grams kilogram kilograms milliliter milliliters liter liters litre litres \
    tablespoon tablespoons tbsp tbsps tbs teaspoon teaspoons tsp tsps \
    cup cups ounce ounces oz pound pounds lb lbs pint pints quart quarts \
    pinch pinches dash dashes handful handfuls clove cloves sprig sprigs bunch bunches \
    can cans jar jars tin tins package packages packet packets pack packs \
    slice slices stick sticks sheet sheets ";
const UNIT_DETAILS: &str =
    " sopera soperas colmada colmadas rasa rasas pequeña pequeñas grande grandes heaping level ";

pub fn read(page: &Page, lang: Lang) -> Option<Recipe> {
    page.json_ld.iter().find_map(|json| {
        let json = json.replace(char::is_control, " ");
        let mut values = Deserializer::from_str(&json).into_iter::<Value>();
        to_recipe(find_recipe(&values.next()?.ok()?)?, lang)
    })
}

fn find_recipe(json: &Value) -> Option<&Value> {
    match json {
        Value::Array(items) => items.iter().find_map(find_recipe),
        Value::Object(fields) => {
            let kind = &json["@type"];
            let is_recipe = kind == "Recipe"
                || kind
                    .as_array()
                    .is_some_and(|k| k.contains(&"Recipe".into()));
            if is_recipe && !json["recipeIngredient"].is_null() {
                return Some(json);
            }
            fields.values().find_map(find_recipe)
        }
        _ => None,
    }
}

fn to_recipe(json: &Value, lang: Lang) -> Option<Recipe> {
    let first = |field: &str| texts(&json[field]).into_iter().next();
    let time = |field: &str| first(field).as_deref().and_then(minutes);
    let (prep_time, cook_time) = (time("prepTime"), time("cookTime"));
    let only_total = prep_time.is_none() && cook_time.is_none();

    let mut recipe = Recipe {
        title: shorten(&first("name")?, 255),
        description: first("description").map(|text| shorten(&text, 5000)),
        prep_time,
        cook_time: cook_time.or_else(|| only_total.then(|| time("totalTime")).flatten()),
        servings: servings(&json["recipeYield"]).unwrap_or(DEFAULT_SERVINGS),
        ingredients: lines(&json["recipeIngredient"])
            .iter()
            .map(|line| ingredient(line))
            .collect(),
        steps: lines(&json["recipeInstructions"])
            .into_iter()
            .map(|instructions| Step {
                instructions,
                duration: None,
            })
            .collect(),
        nutrition: nutrition(&json["nutrition"], lang),
        ..Default::default()
    };
    recipe.normalize();
    recipe.validate().ok()?;
    Some(recipe)
}

/// The texts of a field that can hold one or several, without HTML.
fn texts(json: &Value) -> Vec<String> {
    match json {
        Value::String(text) => vec![plain(text)],
        Value::Number(number) => vec![number.to_string()],
        Value::Array(items) => items.iter().flat_map(texts).collect(),
        _ => Vec::new(),
    }
}

fn plain(text: &str) -> String {
    one_line(&without_html(text))
}

fn one_line(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ")
}

/// Many websites write the HTML inside the JSON escaped, so it is read twice.
fn without_html(text: &str) -> String {
    let read = |text: &str| {
        if text.contains(['<', '&']) {
            html::read(text).text
        } else {
            text.to_owned()
        }
    };
    read(&read(text)).replace("**", "")
}

fn shorten(text: &str, max_chars: usize) -> String {
    text.chars().take(max_chars).collect()
}

/// Durations look like `PT1H30M`.
fn minutes(text: &str) -> Option<u32> {
    let (days, time) = text
        .strip_prefix('P')?
        .split_once('T')
        .unwrap_or((text, ""));
    let amount = |text: &str, unit: char| -> f64 {
        let before = text.split(unit).next().filter(|before| *before != text);
        let start = |before: &str| before.rfind(char::is_alphabetic).map_or(0, |i| i + 1);
        before
            .and_then(|before| before[start(before)..].parse().ok())
            .unwrap_or_default()
    };
    let total = amount(days, 'D') * 1440.0
        + amount(time, 'H') * 60.0
        + amount(time, 'M')
        + amount(time, 'S') / 60.0;
    let total = total.round();
    (1.0..100_000.0).contains(&total).then_some(total as u32)
}

fn servings(json: &Value) -> Option<u32> {
    texts(json).iter().find_map(|text| {
        let servings = first_number(text)?.round();
        (1.0..=1000.0)
            .contains(&servings)
            .then_some(servings as u32)
    })
}

fn first_number(text: &str) -> Option<f64> {
    let start = text.find(|c: char| c.is_ascii_digit())?;
    let end = text[start..]
        .find(|c: char| !is_number(c))
        .map_or(text.len(), |end| start + end);
    number(&text[start..end])
}

/// Every line of a list, whether it comes as one text, as several or as nested sections.
fn lines(json: &Value) -> Vec<String> {
    match json {
        Value::String(text) => without_html(text)
            .lines()
            .map(one_line)
            .filter(|line| !line.is_empty())
            .take(MAX_LINES)
            .collect(),
        Value::Array(items) => items.iter().flat_map(lines).take(MAX_LINES).collect(),
        Value::Object(fields) => ["itemListElement", "text", "name", "description"]
            .iter()
            .find_map(|field| fields.get(*field).filter(|value| !is_empty(value)))
            .map(lines)
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

fn is_empty(json: &Value) -> bool {
    json.is_null() || json == "" || json.as_array().is_some_and(Vec::is_empty)
}

fn nutrition(json: &Value, lang: Lang) -> Option<Nutrition> {
    let amount = |field: &str| {
        let text = texts(&json[field]).into_iter().next()?;
        first_number(&text).map(|number| (number, text))
    };
    let grams = |field: &str| amount(field).map(|(number, _)| number);
    let nutrition = Nutrition {
        serving_size_value: 1.0,
        serving_size_unit: match lang {
            Lang::Es => "ración".into(),
            Lang::En => "serving".into(),
        },
        calories: grams("calories"),
        protein_g: grams("proteinContent"),
        carbs_g: grams("carbohydrateContent"),
        sugar_g: grams("sugarContent"),
        fat_g: grams("fatContent"),
        saturated_fat_g: grams("saturatedFatContent"),
        fiber_g: grams("fiberContent"),
        sodium_mg: amount("sodiumContent").map(|(number, text)| {
            let is_in_grams = text.contains('g') && !text.contains("mg") && !text.contains("milli");
            if is_in_grams { number * 1000.0 } else { number }
        }),
    };
    let has_data = nutrition.nutrients().iter().flatten().any(|n| *n > 0.0);
    has_data.then_some(nutrition)
}

/// Splits texts such as `1 ½ tazas de harina (tamizada)`. What it does not understand stays in the
/// name, so nothing is lost.
fn ingredient(text: &str) -> Ingredient {
    if text.len() > MAX_INGREDIENT_CHARS {
        return Ingredient {
            name: text.to_owned(),
            ..Default::default()
        };
    }
    let mut text = text.replace('⁄', "/");
    for (symbol, fraction) in FRACTIONS {
        text = text.replace(symbol, &format!(" {fraction} "));
    }
    let text = text.trim_start_matches(|c: char| !c.is_alphanumeric() && c != '(');

    let (quantity, rest) = quantity(text);
    let (unit, rest) = unit(rest);
    let (quantity, unit, rest) = match (quantity, unit) {
        (None, None) => match spelled_amount(text) {
            Some((quantity, unit, rest)) => (Some(quantity), Some(unit), rest),
            None => (None, None, text),
        },
        (None, Some(_)) => (None, None, text),
        (quantity, unit) => (quantity, unit, rest),
    };

    let (name, mut notes) = take_parentheses(rest);
    let mut name = match unit {
        Some(_) => without_link(&name).to_owned(),
        None => name,
    };
    if quantity.is_some()
        && let Some((before, after)) = name.clone().split_once(", ")
    {
        name = before.to_owned();
        notes.insert(0, after.to_owned());
    }
    let name = name.trim_end_matches(',').to_owned();
    if name.is_empty() {
        return Ingredient {
            name: text.to_owned(),
            ..Default::default()
        };
    }
    Ingredient {
        name,
        quantity,
        unit,
        notes: Some(notes.join(", ")),
    }
}

fn quantity(text: &str) -> (Option<f64>, &str) {
    let split = |text: &str| text.find(|c: char| !is_number(c)).unwrap_or(text.len());
    let (digits, rest) = text.split_at(split(text));
    let Some(quantity) = number(digits) else {
        return (None, text);
    };

    let next = rest.trim_start();
    let is_range = ["-", "–", "—", "a ", "o ", "to ", "or "]
        .iter()
        .any(|link| {
            next.strip_prefix(link)
                .is_some_and(|next| next.trim_start().starts_with(|c: char| c.is_ascii_digit()))
        });
    if is_range {
        return (None, text);
    }
    let (fraction, after) = next.split_at(split(next));
    match number(fraction) {
        Some(fraction) if next.len() < rest.len() && fraction < 1.0 => {
            (Some(quantity + fraction), after)
        }
        _ => (Some(quantity), rest),
    }
}

fn is_number(c: char) -> bool {
    c.is_ascii_digit() || matches!(c, '.' | ',' | '/')
}

fn number(text: &str) -> Option<f64> {
    let text = text.trim_end_matches(['.', ',']);
    if let Some((top, bottom)) = text.split_once('/') {
        let (top, bottom): (f64, f64) = (top.parse().ok()?, bottom.parse().ok()?);
        return (bottom > 0.0).then_some(top / bottom);
    }
    let has_thousands = text
        .split_once(['.', ','])
        .is_some_and(|(whole, rest)| !whole.starts_with('0') && rest.len() == 3);
    let text = if has_thousands {
        text.replace(['.', ','], "")
    } else {
        text.replace(',', ".")
    };
    text.parse().ok()
}

fn unit(text: &str) -> (Option<String>, &str) {
    let text = text.trim_start();
    let (word, rest) = first_word(text);
    if word == "count" {
        return (None, rest);
    }
    if !is_listed(word, UNITS) {
        return (None, text);
    }
    let (detail, after) = first_word(rest);
    if is_listed(detail, UNIT_DETAILS) {
        return (Some(format!("{word} {detail}")), after);
    }
    (Some(word.to_owned()), rest)
}

/// Texts such as `una pizca de sal` or `media taza de leche`.
fn spelled_amount(text: &str) -> Option<(f64, String, &str)> {
    let (word, rest) = first_word(text);
    let quantity = match word.to_lowercase().as_str() {
        "un" | "una" | "a" | "an" | "one" => 1.0,
        "medio" | "media" | "half" => 0.5,
        _ => return None,
    };
    let (unit, rest) = unit(rest);
    Some((quantity, unit?, rest))
}

/// The first word without its final dot, and what follows.
fn first_word(text: &str) -> (&str, &str) {
    let text = text.trim_start();
    let end = text
        .find(|c: char| !c.is_alphabetic())
        .unwrap_or(text.len());
    let (word, rest) = text.split_at(end);
    let rest = rest.strip_prefix('.').unwrap_or(rest);
    (word, rest.trim_start())
}

fn is_listed(word: &str, list: &str) -> bool {
    !word.is_empty() && list.contains(&format!(" {} ", word.to_lowercase()))
}

fn without_link(text: &str) -> &str {
    ["de ", "del ", "d'", "of "]
        .iter()
        .find_map(|link| text.strip_prefix(link))
        .unwrap_or(text)
}

/// Separates the name from what is between parentheses, nested ones included.
fn take_parentheses(text: &str) -> (String, Vec<String>) {
    let mut name = text.to_owned();
    let mut notes = Vec::new();
    while let Some(end) = name.find(')')
        && let Some(start) = name[..end].rfind('(')
    {
        let note = name[start + 1..end].trim().to_owned();
        name.replace_range(start..=end, " ");
        if !note.is_empty() {
            notes.push(note);
        }
    }
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    (name.replace(" ,", ","), notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(text: &str) -> (Option<f64>, Option<String>, String, String) {
        let ingredient = ingredient(text);
        let notes = ingredient.notes.unwrap_or_default();
        (ingredient.quantity, ingredient.unit, ingredient.name, notes)
    }

    #[test]
    fn splits_ingredients() {
        for (text, quantity, unit, name, notes) in [
            ("200 g de harina", 200.0, "g", "harina", ""),
            ("250ml de leche entera", 250.0, "ml", "leche entera", ""),
            ("1.000 g de tomate", 1000.0, "g", "tomate", ""),
            ("1,5 kg de patatas", 1.5, "kg", "patatas", ""),
            ("1 ½ tazas de azúcar", 1.5, "tazas", "azúcar", ""),
            ("½ cucharadita de sal", 0.5, "cucharadita", "sal", ""),
            (
                "2 cucharadas soperas de miel",
                2.0,
                "cucharadas soperas",
                "miel",
                "",
            ),
            ("una pizca de sal", 1.0, "pizca", "sal", ""),
            (
                "1/2 tsp. salt (or more), sifted",
                0.5,
                "tsp",
                "salt",
                "sifted, or more",
            ),
            ("- 1 lata (400 g) de tomate", 1.0, "lata", "tomate", "400 g"),
        ] {
            let expected = (Some(quantity), Some(unit.into()), name.into(), notes.into());
            assert_eq!(split(text), expected, "{text}");
        }
        let eggs = (
            Some(3.0),
            None,
            "huevos".into(),
            "a temperatura ambiente".into(),
        );
        assert_eq!(split("3 huevos, a temperatura ambiente"), eggs);
        for text in [
            "Sal, pimienta y aceite",
            "2-3 dientes de ajo",
            "Un limón",
            "12",
        ] {
            assert_eq!(split(text), (None, None, text.into(), String::new()));
        }
    }

    #[test]
    fn reads_durations_and_servings() {
        assert_eq!(minutes("PT1H30M"), Some(90));
        assert_eq!(minutes("P1DT2H"), Some(1560));
        assert_eq!(minutes("PT90S"), Some(2));
        for text in ["PT0M", "P1M", "30 min", "", "P", "PTM"] {
            assert_eq!(minutes(text), None, "{text}");
        }
        assert_eq!(
            servings(&["", "Para 6 personas"].as_slice().into()),
            Some(6)
        );
        assert_eq!(servings(&0.into()), None);
    }

    #[test]
    fn reads_the_recipe_of_a_page() {
        let page = r#"<script type="application/ld+json">{"@type":"WebSite"}</script>
            <script type="application/ld+json">{"@graph":[{"@type":["Recipe","NewsArticle"],
              "name":"Flan &amp; nata","description":"<p>Muy
              fácil</p>","totalTime":"PT45M","recipeYield":["4","4 raciones"],
              "recipeIngredient":["4 huevos","500 ml de leche"],
              "recipeInstructions":[{"@type":"HowToSection","itemListElement":[
                {"@type":"HowToStep","name":"Batir","text":"Bate **los huevos**."},
                {"@type":"HowToStep","text":"<p>Hornea.</p><p>Enfría.</p>"}]}],
              "nutrition":{"calories":"180 kcal","sodiumContent":"0,2 g"}}]};</script>"#;
        let recipe = read(&html::read(page), Lang::Es).unwrap();
        assert_eq!(recipe.title, "Flan & nata");
        assert_eq!(recipe.description.as_deref(), Some("Muy fácil"));
        assert_eq!((recipe.cook_time, recipe.servings), (Some(45), 4));
        assert_eq!(recipe.ingredients[1].unit.as_deref(), Some("ml"));
        let steps: Vec<&str> = recipe
            .steps
            .iter()
            .map(|s| s.instructions.as_str())
            .collect();
        assert_eq!(steps, ["Bate los huevos.", "Hornea.", "Enfría."]);
        let nutrition = recipe.nutrition.unwrap();
        assert_eq!(nutrition.serving_size_unit, "ración");
        assert_eq!(
            (nutrition.calories, nutrition.sodium_mg),
            (Some(180.0), Some(200.0))
        );

        for page in [
            "<h1>Flan</h1>",
            r#"<script type="application/ld+json">{"@type":"Recipe","name":"Flan"}</script>"#,
            r#"<script type="application/ld+json">{not json}</script>"#,
        ] {
            assert_eq!(read(&html::read(page), Lang::Es), None);
        }
    }
}
