use serde::{Deserialize, Serialize};

use crate::error::AppError;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct User {
    pub name: String,
    pub email: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub user: Option<User>,
    pub guest_access: bool,
    pub allow_registration: bool,
    pub ai_import: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "ssr", derive(sqlx::FromRow))]
pub struct Recipe {
    pub title: String,
    pub description: Option<String>,
    pub category: Option<String>,
    pub difficulty: Option<String>,
    pub prep_time: Option<u32>,
    pub cook_time: Option<u32>,
    pub servings: u32,
    pub image_url: Option<String>,
    pub shared: bool,
    #[cfg_attr(feature = "ssr", sqlx(skip))]
    pub ingredients: Vec<Ingredient>,
    #[cfg_attr(feature = "ssr", sqlx(skip))]
    pub steps: Vec<Step>,
    #[cfg_attr(feature = "ssr", sqlx(skip))]
    pub nutrition: Option<Nutrition>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "ssr", derive(sqlx::FromRow))]
pub struct Ingredient {
    pub name: String,
    pub quantity: Option<f64>,
    pub unit: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "ssr", derive(sqlx::FromRow))]
pub struct Step {
    pub instructions: String,
    pub duration: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "ssr", derive(sqlx::FromRow))]
pub struct Nutrition {
    pub serving_size_value: f64,
    pub serving_size_unit: String,
    pub calories: Option<f64>,
    pub protein_g: Option<f64>,
    pub carbs_g: Option<f64>,
    pub sugar_g: Option<f64>,
    pub fat_g: Option<f64>,
    pub saturated_fat_g: Option<f64>,
    pub fiber_g: Option<f64>,
    pub sodium_mg: Option<f64>,
}

impl Default for Nutrition {
    fn default() -> Self {
        Self {
            serving_size_value: 100.0,
            serving_size_unit: "g".into(),
            calories: None,
            protein_g: None,
            carbs_g: None,
            sugar_g: None,
            fat_g: None,
            saturated_fat_g: None,
            fiber_g: None,
            sodium_mg: None,
        }
    }
}

impl Nutrition {
    pub fn nutrients(&self) -> [Option<f64>; 8] {
        [
            self.calories,
            self.protein_g,
            self.carbs_g,
            self.sugar_g,
            self.fat_g,
            self.saturated_fat_g,
            self.fiber_g,
            self.sodium_mg,
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecipeDetails {
    pub id: String,
    pub is_owner: bool,
    pub updated_at: String,
    pub recipe: Recipe,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ssr", derive(sqlx::FromRow))]
pub struct RecipeCard {
    pub id: String,
    pub title: String,
    pub category: Option<String>,
    pub difficulty: Option<String>,
    pub total_time: u32,
    pub image_url: Option<String>,
    pub shared: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Scope {
    Mine,
    Shared,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum Sort {
    #[default]
    Newest,
    Oldest,
    TitleAsc,
    TitleDesc,
}

impl Sort {
    pub const ALL: [Self; 4] = [Self::Newest, Self::Oldest, Self::TitleAsc, Self::TitleDesc];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Newest => "newest",
            Self::Oldest => "oldest",
            Self::TitleAsc => "title",
            Self::TitleDesc => "title-desc",
        }
    }

    pub fn parse(value: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|sort| sort.as_str() == value)
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecipeQuery {
    pub scope: Scope,
    pub search: String,
    pub category: String,
    pub sort: Sort,
    pub page: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecipePage {
    pub recipes: Vec<RecipeCard>,
    pub categories: Vec<String>,
    pub total: u32,
    pub pages: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Labels {
    pub categories: Vec<String>,
    pub difficulties: Vec<String>,
}

fn fits(text: &str, max: usize) -> bool {
    text.chars().count() <= max
}

fn optional_fits(text: &Option<String>, max: usize) -> bool {
    text.as_deref().is_none_or(|text| fits(text, max))
}

fn is_amount(value: f64) -> bool {
    value.is_finite() && value >= 0.0
}

fn ensure(valid: bool, error: AppError) -> Result<(), AppError> {
    if valid { Ok(()) } else { Err(error) }
}

fn trim(text: &mut String) {
    *text = text.trim().to_owned();
}

fn trim_optional(text: &mut Option<String>) {
    *text = text
        .take()
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty());
}

impl Recipe {
    pub fn normalize(&mut self) {
        trim(&mut self.title);
        trim_optional(&mut self.description);
        trim_optional(&mut self.category);
        trim_optional(&mut self.difficulty);
        trim_optional(&mut self.image_url);
        for ingredient in &mut self.ingredients {
            trim(&mut ingredient.name);
            trim_optional(&mut ingredient.unit);
            trim_optional(&mut ingredient.notes);
        }
        for step in &mut self.steps {
            trim(&mut step.instructions);
        }
        self.ingredients.retain(|i| !i.name.is_empty());
        self.steps.retain(|s| !s.instructions.is_empty());
    }

    pub fn validate(&self) -> Result<(), AppError> {
        ensure(
            !self.title.is_empty() && fits(&self.title, 255),
            AppError::InvalidTitle,
        )?;
        ensure(
            (1..=1000).contains(&self.servings),
            AppError::InvalidServings,
        )?;
        ensure(
            self.image_url.as_deref().is_none_or(is_image_url),
            AppError::InvalidImageUrl,
        )?;
        ensure(!self.ingredients.is_empty(), AppError::MissingIngredients)?;
        ensure(!self.steps.is_empty(), AppError::MissingSteps)?;

        let texts_fit = optional_fits(&self.description, 5_000)
            && optional_fits(&self.category, 100)
            && optional_fits(&self.difficulty, 100)
            && self.ingredients.len() <= 200
            && self.ingredients.iter().all(|i| {
                fits(&i.name, 150) && optional_fits(&i.unit, 50) && optional_fits(&i.notes, 500)
            })
            && self.steps.len() <= 200
            && self.steps.iter().all(|s| fits(&s.instructions, 5_000))
            && self
                .nutrition
                .as_ref()
                .is_none_or(|n| fits(&n.serving_size_unit, 50));
        ensure(texts_fit, AppError::TooLong)?;

        let numbers_valid = self
            .ingredients
            .iter()
            .filter_map(|i| i.quantity)
            .all(is_amount)
            && self.nutrition.as_ref().is_none_or(|n| {
                is_amount(n.serving_size_value)
                    && n.nutrients().into_iter().flatten().all(is_amount)
            });
        ensure(numbers_valid, AppError::InvalidNumber)
    }
}

fn is_image_url(url: &str) -> bool {
    let allowed = ["https://", "http://", "data:image/"];
    fits(url, 4096) && allowed.iter().any(|prefix| url.starts_with(prefix))
}

pub fn validate_profile(name: &str, email: &str) -> Result<(), AppError> {
    ensure(
        (2..=100).contains(&name.chars().count()),
        AppError::InvalidName,
    )?;
    let valid_email = fits(email, 254)
        && !email.contains(char::is_whitespace)
        && email
            .split_once('@')
            .is_some_and(|(user, domain)| !user.is_empty() && !domain.is_empty());
    ensure(valid_email, AppError::InvalidEmail)
}

/// bcrypt ignores everything after 72 bytes, so longer passwords are rejected.
pub fn validate_password(password: &str) -> Result<(), AppError> {
    ensure(
        password.chars().count() >= 8 && password.len() <= 72,
        AppError::InvalidPassword,
    )
}

pub fn parse_number(text: &str) -> Option<f64> {
    text.trim()
        .replace(',', ".")
        .parse()
        .ok()
        .filter(|n| is_amount(*n))
}

pub fn format_number(value: f64) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    rounded.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recipe() -> Recipe {
        Recipe {
            title: "  Tortilla ".into(),
            servings: 4,
            ingredients: vec![
                Ingredient {
                    name: " Huevos ".into(),
                    ..Default::default()
                },
                Ingredient::default(),
            ],
            steps: vec![Step {
                instructions: "Batir".into(),
                duration: None,
            }],
            ..Default::default()
        }
    }

    #[test]
    fn normalizes_and_validates_recipes() {
        let mut recipe = recipe();
        recipe.normalize();
        assert_eq!(recipe.title, "Tortilla");
        assert_eq!(recipe.ingredients.len(), 1);
        assert_eq!(recipe.validate(), Ok(()));

        recipe.image_url = Some("javascript:alert(1)".into());
        assert_eq!(recipe.validate(), Err(AppError::InvalidImageUrl));

        recipe.image_url = None;
        recipe.ingredients[0].quantity = Some(f64::NAN);
        assert_eq!(recipe.validate(), Err(AppError::InvalidNumber));

        recipe.steps.clear();
        assert_eq!(recipe.validate(), Err(AppError::MissingSteps));
    }

    #[test]
    fn validates_accounts() {
        assert_eq!(validate_profile("Ana", "ana@example.com"), Ok(()));
        assert_eq!(validate_profile("Ana", "ana@"), Err(AppError::InvalidEmail));
        assert!(validate_password("short").is_err());
        assert!(validate_password(&"x".repeat(73)).is_err());
    }

    #[test]
    fn numbers_accept_decimal_commas() {
        assert_eq!(parse_number(" 1,5 "), Some(1.5));
        assert_eq!(parse_number("-1"), None);
        assert_eq!(parse_number("inf"), None);
        assert_eq!(format_number(1.0 / 3.0), "0.33");
        assert_eq!(format_number(200.0), "200");
    }
}
