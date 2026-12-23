use leptos::prelude::*;

use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lang {
    Es,
    En,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Self::Es => "es",
            Self::En => "en",
        }
    }

    pub fn parse(code: &str) -> Self {
        if code.trim_start().starts_with("es") {
            Self::Es
        } else {
            Self::En
        }
    }

    pub fn texts(self) -> &'static Texts {
        match self {
            Self::Es => &ES,
            Self::En => &EN,
        }
    }
}

pub fn use_texts() -> &'static Texts {
    expect_context::<Lang>().texts()
}

macro_rules! texts {
    ($($name:ident: $es:expr, $en:expr;)*) => {
        pub struct Texts {
            lang: Lang,
            $(pub $name: &'static str,)*
            pub nutrients: [&'static str; 8],
        }

        const ES: Texts = Texts {
            lang: Lang::Es,
            $($name: $es,)*
            nutrients: [
                "Calorías (kcal)", "Proteínas (g)", "Hidratos (g)", "Azúcares (g)",
                "Grasas (g)", "Grasas saturadas (g)", "Fibra (g)", "Sodio (mg)",
            ],
        };

        const EN: Texts = Texts {
            lang: Lang::En,
            $($name: $en,)*
            nutrients: [
                "Calories (kcal)", "Protein (g)", "Carbohydrates (g)", "Sugars (g)",
                "Fat (g)", "Saturated fat (g)", "Fibre (g)", "Sodium (mg)",
            ],
        };
    };
}

texts! {
    my_recipes: "Mis recetas", "My recipes";
    shared_recipes: "Recetas compartidas", "Shared recipes";
    shared: "Compartidas", "Shared";
    shared_badge: "Compartida", "Shared";
    new_recipe: "Nueva receta", "New recipe";
    edit_recipe: "Editar receta", "Edit recipe";
    delete_recipe: "Eliminar receta", "Delete recipe";
    delete_recipe_question: "¿Eliminar esta receta?", "Delete this recipe?";
    delete_recipe_warning: "La receta se borrará para siempre.", "The recipe will be gone for good.";
    account: "Tu cuenta", "Your account";
    preferences: "Preferencias", "Preferences";
    preferences_hint: "Se guardan en este navegador.", "They are saved in this browser.";
    language: "Idioma", "Language";
    theme: "Tema", "Theme";
    theme_system: "Como el sistema", "Match system";
    theme_light: "Claro", "Light";
    theme_dark: "Oscuro", "Dark";

    login: "Iniciar sesión", "Sign in";
    login_intro: "Tus recetas te esperan dentro de la lata.", "Your recipes are waiting inside the tin.";
    logout: "Cerrar sesión", "Sign out";
    sessions: "Sesiones abiertas", "Open sessions";
    sessions_hint: "Si has perdido un dispositivo o has entrado desde uno que no es tuyo, cierra la sesión en todos. También se cerrará en este.", "If you lost a device or signed in on one that is not yours, sign out of all of them. This one included.";
    logout_everywhere: "Cerrar todas las sesiones", "Sign out everywhere";
    register: "Crear cuenta", "Create account";
    register_intro: "Guarda tus recetas y comparte las que quieras.", "Keep your recipes and share the ones you like.";
    no_account: "¿Aún no tienes cuenta?", "No account yet?";
    have_account: "¿Ya tienes cuenta?", "Already have an account?";
    browse_shared: "Ver recetas compartidas sin cuenta", "Browse shared recipes without an account";
    name: "Nombre", "Name";
    email: "Correo electrónico", "Email";
    password: "Contraseña", "Password";
    password_hint: "8 caracteres como mínimo", "At least 8 characters";
    repeat_password: "Repite la contraseña", "Repeat the password";
    profile: "Perfil", "Profile";
    save_changes: "Guardar cambios", "Save changes";
    saved: "Cambios guardados", "Changes saved";
    change_password: "Cambiar contraseña", "Change password";
    change_password_hint: "Se cerrará la sesión en tus otros dispositivos.", "Your other devices will be signed out.";
    current_password: "Contraseña actual", "Current password";
    new_password: "Contraseña nueva", "New password";
    password_changed: "Contraseña cambiada", "Password changed";
    delete_account: "Eliminar cuenta", "Delete account";
    delete_account_hint: "Se borrará junto con todas tus recetas.", "It will be deleted along with all your recipes.";
    delete_account_question: "¿Eliminar tu cuenta?", "Delete your account?";
    delete_account_warning: "Se borrarán tu cuenta y todas tus recetas, también las compartidas. No se puede deshacer.", "Your account and all your recipes, shared ones included, will be deleted. This cannot be undone.";

    search: "Buscar", "Search";
    search_recipes: "Buscar por título o descripción", "Search by title or description";
    category: "Categoría", "Category";
    all_categories: "Todas las categorías", "All categories";
    sort: "Ordenar", "Sort";
    sort_newest: "Más recientes", "Newest first";
    sort_oldest: "Más antiguas", "Oldest first";
    sort_title: "Título, A–Z", "Title, A–Z";
    sort_title_desc: "Título, Z–A", "Title, Z–A";
    recipe_one: "receta", "recipe";
    recipe_many: "recetas", "recipes";
    no_results: "Ninguna receta coincide con la búsqueda", "No recipe matches your search";
    clear_filters: "Quitar filtros", "Clear filters";
    empty_mine: "La lata está vacía", "The tin is empty";
    empty_mine_hint: "Escribe tu primera receta o impórtala desde una web.", "Write your first recipe, or import it from a website.";
    empty_mine_ai_hint: "Escribe tu primera receta o impórtala desde una foto, un PDF o una web.", "Write your first recipe, or import it from a photo, a PDF or a website.";
    empty_shared: "Nadie ha compartido recetas todavía", "Nobody has shared a recipe yet";
    empty_shared_hint: "Marca una de las tuyas como compartida y aparecerá aquí.", "Mark one of yours as shared and it will show up here.";
    pages: "Páginas", "Pages";
    previous: "Anterior", "Previous";
    next: "Siguiente", "Next";

    title: "Título", "Title";
    description: "Descripción", "Description";
    difficulty: "Dificultad", "Difficulty";
    delete: "Eliminar", "Delete";
    label_deleted: "Eliminada de la lista", "Removed from the list";
    first_label_hint: "Escríbela y la próxima vez podrás elegirla", "Type it and you can pick it next time";
    label_hint: "Elige una o escribe una nueva", "Pick one or type a new one";
    photo: "Foto", "Photo";
    photo_hint: "JPG, PNG o WebP, hasta 20\u{a0}MB. Sin foto, la receta lleva su propia galleta.", "JPG, PNG or WebP, up to 20\u{a0}MB. Without a photo, the recipe gets its own cookie.";
    choose_photo: "Elegir foto", "Choose photo";
    change_photo: "Cambiar", "Change";
    remove_photo: "Quitar", "Remove";
    prep_time: "Preparación", "Prep";
    cook_time: "Cocción", "Cooking";
    total_time: "Total", "Total";
    minutes: "minutos", "minutes";
    servings: "Raciones", "Servings";
    fewer_servings: "Menos raciones", "Fewer servings";
    more_servings: "Más raciones", "More servings";
    share_recipe: "Compartir esta receta", "Share this recipe";
    share_hint: "La verá cualquiera que pueda entrar en este Cocookies.", "Anyone who can reach this Cocookies will see it.";
    ingredients: "Ingredientes", "Ingredients";
    ingredient: "Ingrediente", "Ingredient";
    quantity: "Cantidad", "Quantity";
    unit: "Unidad", "Unit";
    notes: "Notas", "Notes";
    add_ingredient: "Añadir ingrediente", "Add ingredient";
    steps: "Pasos", "Steps";
    step: "Paso", "Step";
    add_step: "Añadir paso", "Add step";
    move_up: "Subir", "Move up";
    move_down: "Bajar", "Move down";
    remove: "Quitar", "Remove";
    nutrition: "Información nutricional", "Nutrition facts";
    add_nutrition: "Añadir información nutricional", "Add nutrition facts";
    portion: "Valores por", "Values per";
    per: "Por", "Per";
    whole_recipe: "Todas las raciones", "All servings";
    recipe_saved: "Receta guardada", "Recipe saved";
    recipe_deleted: "Receta eliminada", "Recipe deleted";
    save_recipe: "Guardar receta", "Save recipe";
    close: "Cerrar", "Close";
    cancel: "Cancelar", "Cancel";
    download_pdf: "Descargar PDF", "Download PDF";
    made_with: "Hecho con Cocookies", "Made with Cocookies";
    updated: "Actualizada el", "Updated on";

    import_title: "Importar una receta", "Import a recipe";
    import_web: "Desde una web", "From a website";
    import_web_hint: "Copia la receta tal como la publica la web, al momento. No se envía nada a ninguna IA.", "Copies the recipe as the website publishes it, right away. Nothing is sent to an AI.";
    import_url: "Enlace", "Link";
    import_submit: "Importar", "Import";
    import_reading: "Leyendo la web.", "Reading the website.";
    import_ai: "Desde una foto o un PDF", "From a photo or a PDF";
    import_file: "Foto o PDF", "Photo or PDF";
    import_ai_reading: "Leyendo la receta con IA. Puede tardar unos minutos.", "Reading the recipe with AI. This can take a few minutes.";
    without_ai: "Sin IA", "No AI";
    with_ai: "Con IA", "With AI";
    imported: "Receta copiada de la web, sin IA. Revísala antes de guardarla.", "Recipe copied from the website, without AI. Check it before saving.";
    imported_with_ai: "Receta leída con IA. Revisa bien las cantidades: se puede equivocar.", "Recipe read with AI. Check the amounts carefully: it can make mistakes.";

    not_found_title: "Aquí solo quedan migas", "Only crumbs left here";
    not_found_hint: "Esta página no existe o la receta es privada.", "This page does not exist, or the recipe is private.";
    go_home: "Volver al inicio", "Back to the start";
}

impl Texts {
    pub fn import_ai_hint(&self, service: &str) -> String {
        match self.lang {
            Lang::Es => format!(
                "Lo que subas se enviará a {service}, que escribe la receta y estima la nutrición y las raciones si faltan."
            ),
            Lang::En => format!(
                "What you upload will be sent to {service}, which writes the recipe and estimates the nutrition and the servings if they are missing."
            ),
        }
    }

    pub fn import_web_needs_ai(&self, service: &str) -> String {
        match self.lang {
            Lang::Es => format!(
                "Esta web no se puede leer sin IA. Si quieres, se enviará su texto a {service} para que lo intente."
            ),
            Lang::En => format!(
                "This website cannot be read without AI. If you want, its text will be sent to {service} to try."
            ),
        }
    }

    pub fn import_ai_submit(&self, service: &str) -> String {
        match self.lang {
            Lang::Es => format!("Leer con {service}"),
            Lang::En => format!("Read with {service}"),
        }
    }

    pub fn delete_label_question(&self, name: &str) -> String {
        match self.lang {
            Lang::Es => format!("¿Eliminar «{name}»?"),
            Lang::En => format!("Delete “{name}”?"),
        }
    }

    pub fn label_usage(&self, recipes: u32) -> String {
        match (self.lang, recipes) {
            (Lang::Es, 0) => "No la usa ninguna receta.".to_owned(),
            (Lang::Es, 1) => "La usa 1 receta. No se borrará, pero se quedará sin ella.".to_owned(),
            (Lang::Es, _) => {
                format!("La usan {recipes} recetas. No se borrarán, pero se quedarán sin ella.")
            }
            (Lang::En, 0) => "No recipe uses it.".to_owned(),
            (Lang::En, 1) => "1 recipe uses it. It will stay, without this label.".to_owned(),
            (Lang::En, _) => {
                format!("{recipes} recipes use it. They will stay, without this label.")
            }
        }
    }

    pub fn error(&self, error: &AppError) -> &'static str {
        let (es, en) = match error {
            AppError::Unauthorized => ("Inicia sesión para continuar.", "Sign in to continue."),
            AppError::NotFound => (
                "Esa receta no existe o es privada.",
                "That recipe does not exist, or it is private.",
            ),
            AppError::InvalidCredentials => (
                "Correo o contraseña incorrectos. Tras 5 intentos fallidos, la cuenta se bloquea 15 minutos.",
                "Wrong email or password. After 5 failed attempts the account is locked for 15 minutes.",
            ),
            AppError::WrongPassword => (
                "La contraseña actual no es correcta.",
                "The current password is not correct.",
            ),
            AppError::EmailTaken => (
                "Ya hay una cuenta con ese correo.",
                "There is already an account with that email.",
            ),
            AppError::RegistrationClosed => (
                "Este servidor no admite cuentas nuevas.",
                "This server does not accept new accounts.",
            ),
            AppError::TooManyAttempts => (
                "Demasiados intentos. Espera un minuto y vuelve a probar.",
                "Too many attempts. Wait a minute and try again.",
            ),
            AppError::InvalidName => (
                "El nombre debe tener entre 2 y 100 caracteres.",
                "The name must have between 2 and 100 characters.",
            ),
            AppError::InvalidEmail => (
                "Escribe un correo válido, como ana@ejemplo.com.",
                "Enter a valid email, like ana@example.com.",
            ),
            AppError::InvalidPassword => (
                "La contraseña debe tener entre 8 y 72 caracteres.",
                "The password must have between 8 and 72 characters.",
            ),
            AppError::PasswordMismatch => (
                "Las contraseñas no coinciden.",
                "The passwords do not match.",
            ),
            AppError::InvalidTitle => (
                "Ponle un título de 255 caracteres como máximo.",
                "Add a title of up to 255 characters.",
            ),
            AppError::InvalidServings => (
                "Las raciones deben ser un número entre 1 y 1000.",
                "Servings must be a number between 1 and 1000.",
            ),
            AppError::InvalidPhoto => (
                "No se ha podido leer la foto. Prueba con otra JPG, PNG o WebP de hasta 20 MB.",
                "The photo could not be read. Try another JPG, PNG or WebP of up to 20 MB.",
            ),
            AppError::InvalidNumber => (
                "Revisa los números: hay alguno que no es válido.",
                "Check the numbers: one of them is not valid.",
            ),
            AppError::MissingIngredients => (
                "Añade al menos un ingrediente.",
                "Add at least one ingredient.",
            ),
            AppError::MissingSteps => ("Añade al menos un paso.", "Add at least one step."),
            AppError::TooLong => (
                "Algún texto es demasiado largo. Acórtalo e inténtalo otra vez.",
                "One of the texts is too long. Shorten it and try again.",
            ),
            AppError::ImportNeedsAi => (
                "Esa web no publica la receta de una forma que se pueda leer. Prueba con otra o cópiala a mano.",
                "That website does not publish the recipe in a way that can be read. Try another one or copy it by hand.",
            ),
            AppError::ImportSource => (
                "No se ha podido leer. Prueba con otra foto JPG, PNG o WebP, un PDF con texto u otro enlace.",
                "It could not be read. Try another JPG, PNG or WebP photo, a PDF with text, or another link.",
            ),
            AppError::ImportUnreadable => (
                "La IA no ha encontrado una receta. Prueba con otro archivo o enlace.",
                "The AI did not find a recipe. Try another file or link.",
            ),
            AppError::ImportUnavailable => (
                "El servicio de IA no responde. Inténtalo más tarde.",
                "The AI service is not responding. Try again later.",
            ),
            AppError::Connection => (
                "No hay conexión con el servidor. Inténtalo otra vez.",
                "The server cannot be reached. Try again.",
            ),
            AppError::Internal => (
                "Algo ha fallado en el servidor. Inténtalo otra vez.",
                "Something failed on the server. Try again.",
            ),
        };
        match self.lang {
            Lang::Es => es,
            Lang::En => en,
        }
    }
}
