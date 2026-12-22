use sqlx::{QueryBuilder, Sqlite, SqliteConnection, SqlitePool};

use crate::{
    error::AppError,
    models::{Labels, Recipe, RecipeCard, RecipeDetails, RecipePage, RecipeQuery, Scope, Sort},
};

const PAGE_SIZE: u32 = 12;

pub async fn list(
    db: &SqlitePool,
    user_id: Option<&str>,
    query: &RecipeQuery,
) -> Result<RecipePage, AppError> {
    let mut count = QueryBuilder::new("SELECT COUNT(*)");
    push_filters(&mut count, user_id, query);
    let total: u32 = count.build_query_scalar().fetch_one(db).await?;

    let mut select = QueryBuilder::new(
        "SELECT r.id, r.title, c.name AS category, d.name AS difficulty,
                COALESCE(r.prep_time, 0) + COALESCE(r.cook_time, 0) AS total_time,
                r.image_url, r.shared",
    );
    push_filters(&mut select, user_id, query);
    select
        .push(match query.sort {
            Sort::Newest => " ORDER BY r.created_at DESC, r.id",
            Sort::Oldest => " ORDER BY r.created_at, r.id",
            Sort::TitleAsc => " ORDER BY r.title COLLATE NOCASE, r.id",
            Sort::TitleDesc => " ORDER BY r.title COLLATE NOCASE DESC, r.id",
        })
        .push(" LIMIT ")
        .push_bind(PAGE_SIZE)
        .push(" OFFSET ")
        .push_bind(i64::from(query.page.saturating_sub(1)) * i64::from(PAGE_SIZE));
    let recipes: Vec<RecipeCard> = select.build_query_as().fetch_all(db).await?;

    let everything = RecipeQuery {
        search: String::new(),
        category: String::new(),
        ..query.clone()
    };
    let mut names = QueryBuilder::new("SELECT DISTINCT c.name");
    push_filters(&mut names, user_id, &everything);
    names.push(" AND c.name IS NOT NULL ORDER BY c.name COLLATE NOCASE");

    Ok(RecipePage {
        recipes,
        categories: names.build_query_scalar().fetch_all(db).await?,
        total,
        pages: total.div_ceil(PAGE_SIZE),
    })
}

fn push_filters(builder: &mut QueryBuilder<Sqlite>, user_id: Option<&str>, query: &RecipeQuery) {
    builder.push(
        " FROM recipes r
          LEFT JOIN categories c ON c.id = r.category_id
          LEFT JOIN difficulties d ON d.id = r.difficulty_id
          WHERE ",
    );
    match query.scope {
        Scope::Shared => builder.push("r.shared = 1"),
        Scope::Mine => builder
            .push("r.user_id = ")
            .push_bind(user_id.map(str::to_owned)),
    };
    let search = query.search.trim();
    if !search.is_empty() {
        let pattern = format!("%{}%", escape_like(search));
        builder
            .push(" AND (r.title LIKE ")
            .push_bind(pattern.clone())
            .push(" ESCAPE '\\' OR r.description LIKE ")
            .push_bind(pattern)
            .push(" ESCAPE '\\')");
    }
    if !query.category.is_empty() {
        builder
            .push(" AND c.name = ")
            .push_bind(query.category.clone());
    }
}

fn escape_like(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

pub async fn get(
    db: &SqlitePool,
    user_id: Option<&str>,
    id: &str,
) -> Result<RecipeDetails, AppError> {
    let (owner_id, updated_at): (String, String) =
        sqlx::query_as("SELECT user_id, updated_at FROM recipes WHERE id = ?")
            .bind(id)
            .fetch_optional(db)
            .await?
            .ok_or(AppError::NotFound)?;

    let mut recipe: Recipe = sqlx::query_as(
        "SELECT r.title, r.description, c.name AS category, d.name AS difficulty,
                r.prep_time, r.cook_time, r.servings, r.image_url, r.shared
         FROM recipes r
         LEFT JOIN categories c ON c.id = r.category_id
         LEFT JOIN difficulties d ON d.id = r.difficulty_id
         WHERE r.id = ?",
    )
    .bind(id)
    .fetch_one(db)
    .await?;

    // Private recipes look the same as missing ones to everybody else.
    let is_owner = user_id == Some(owner_id.as_str());
    if !is_owner && !recipe.shared {
        return Err(AppError::NotFound);
    }

    recipe.ingredients = sqlx::query_as(
        "SELECT name, quantity, unit, notes FROM recipe_ingredients
         WHERE recipe_id = ? ORDER BY sort_order, id",
    )
    .bind(id)
    .fetch_all(db)
    .await?;
    recipe.steps = sqlx::query_as(
        "SELECT instructions, duration FROM recipe_steps WHERE recipe_id = ? ORDER BY step_number",
    )
    .bind(id)
    .fetch_all(db)
    .await?;
    recipe.nutrition = sqlx::query_as("SELECT * FROM recipe_nutrition WHERE recipe_id = ?")
        .bind(id)
        .fetch_optional(db)
        .await?;

    Ok(RecipeDetails {
        id: id.to_owned(),
        is_owner,
        updated_at,
        recipe,
    })
}

pub async fn save(
    db: &SqlitePool,
    user_id: &str,
    id: Option<String>,
    mut recipe: Recipe,
) -> Result<String, AppError> {
    recipe.normalize();
    recipe.validate()?;

    let mut tx = db.begin().await?;
    let id = match id {
        Some(id) => id,
        None => {
            let id = uuid::Uuid::new_v4().to_string();
            sqlx::query("INSERT INTO recipes (id, user_id, title) VALUES (?, ?, '')")
                .bind(&id)
                .bind(user_id)
                .execute(&mut *tx)
                .await?;
            id
        }
    };

    let category_id = label_id(&mut tx, Label::Category, user_id, &recipe.category).await?;
    let difficulty_id = label_id(&mut tx, Label::Difficulty, user_id, &recipe.difficulty).await?;
    let updated = sqlx::query(
        "UPDATE recipes SET category_id = ?, difficulty_id = ?, title = ?, description = ?,
                prep_time = ?, cook_time = ?, servings = ?, image_url = ?, shared = ?,
                updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
         WHERE id = ? AND user_id = ?",
    )
    .bind(category_id)
    .bind(difficulty_id)
    .bind(&recipe.title)
    .bind(&recipe.description)
    .bind(recipe.prep_time)
    .bind(recipe.cook_time)
    .bind(recipe.servings)
    .bind(&recipe.image_url)
    .bind(recipe.shared)
    .bind(&id)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }

    replace_contents(&mut tx, &id, &recipe).await?;
    tx.commit().await?;
    Ok(id)
}

async fn replace_contents(
    db: &mut SqliteConnection,
    id: &str,
    recipe: &Recipe,
) -> Result<(), AppError> {
    for delete in [
        "DELETE FROM recipe_ingredients WHERE recipe_id = ?",
        "DELETE FROM recipe_steps WHERE recipe_id = ?",
        "DELETE FROM recipe_nutrition WHERE recipe_id = ?",
    ] {
        sqlx::query(delete).bind(id).execute(&mut *db).await?;
    }

    for (order, ingredient) in (0u32..).zip(&recipe.ingredients) {
        sqlx::query(
            "INSERT INTO recipe_ingredients (recipe_id, name, quantity, unit, notes, sort_order)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(&ingredient.name)
        .bind(ingredient.quantity)
        .bind(&ingredient.unit)
        .bind(&ingredient.notes)
        .bind(order)
        .execute(&mut *db)
        .await?;
    }

    for (number, step) in (1u32..).zip(&recipe.steps) {
        sqlx::query(
            "INSERT INTO recipe_steps (recipe_id, step_number, instructions, duration)
             VALUES (?, ?, ?, ?)",
        )
        .bind(id)
        .bind(number)
        .bind(&step.instructions)
        .bind(step.duration)
        .execute(&mut *db)
        .await?;
    }

    if let Some(nutrition) = &recipe.nutrition {
        sqlx::query(
            "INSERT INTO recipe_nutrition (recipe_id, serving_size_value, serving_size_unit,
                    calories, protein_g, carbs_g, sugar_g, fat_g, saturated_fat_g, fiber_g, sodium_mg)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(nutrition.serving_size_value)
        .bind(&nutrition.serving_size_unit)
        .bind(nutrition.calories)
        .bind(nutrition.protein_g)
        .bind(nutrition.carbs_g)
        .bind(nutrition.sugar_g)
        .bind(nutrition.fat_g)
        .bind(nutrition.saturated_fat_g)
        .bind(nutrition.fiber_g)
        .bind(nutrition.sodium_mg)
        .execute(&mut *db)
        .await?;
    }
    Ok(())
}

pub async fn delete(db: &SqlitePool, user_id: &str, id: &str) -> Result<(), AppError> {
    let deleted = sqlx::query("DELETE FROM recipes WHERE id = ? AND user_id = ?")
        .bind(id)
        .bind(user_id)
        .execute(db)
        .await?;
    if deleted.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

pub async fn labels(db: &SqlitePool, user_id: &str) -> Result<Labels, AppError> {
    let categories =
        sqlx::query_scalar("SELECT name FROM categories WHERE user_id = ? ORDER BY name");
    let difficulties =
        sqlx::query_scalar("SELECT name FROM difficulties WHERE user_id = ? ORDER BY name");
    Ok(Labels {
        categories: categories.bind(user_id).fetch_all(db).await?,
        difficulties: difficulties.bind(user_id).fetch_all(db).await?,
    })
}

enum Label {
    Category,
    Difficulty,
}

async fn label_id(
    db: &mut SqliteConnection,
    label: Label,
    user_id: &str,
    name: &Option<String>,
) -> Result<Option<String>, AppError> {
    let Some(name) = name else {
        return Ok(None);
    };
    let (insert, select) = match label {
        Label::Category => (
            "INSERT OR IGNORE INTO categories (id, user_id, name) VALUES (?, ?, ?)",
            "SELECT id FROM categories WHERE user_id = ? AND name = ?",
        ),
        Label::Difficulty => (
            "INSERT OR IGNORE INTO difficulties (id, user_id, name) VALUES (?, ?, ?)",
            "SELECT id FROM difficulties WHERE user_id = ? AND name = ?",
        ),
    };
    sqlx::query(insert)
        .bind(uuid::Uuid::new_v4().to_string())
        .bind(user_id)
        .bind(name)
        .execute(&mut *db)
        .await?;
    let id = sqlx::query_scalar(select)
        .bind(user_id)
        .bind(name)
        .fetch_one(&mut *db)
        .await?;
    Ok(Some(id))
}
