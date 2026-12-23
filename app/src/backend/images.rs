use std::io::Cursor;

use base64::{Engine, engine::general_purpose::STANDARD};
use image::{
    DynamicImage, ImageDecoder, ImageEncoder, ImageReader, Rgba, RgbaImage,
    codecs::jpeg::JpegEncoder,
    imageops::{self, FilterType},
};

use super::{AppState, fetch};
use crate::error::AppError;

const STORED_SIDE: u32 = 1200;
const READABLE_SIDE: u32 = 1600;
const QUALITY: u8 = 80;
const MAX_DECODED_BYTES: u64 = 200 * 1024 * 1024;
const MAX_DOWNLOAD_BYTES: usize = 20 * 1024 * 1024;

pub async fn store(state: &AppState, photo: Vec<u8>) -> Result<String, AppError> {
    let image = shrink(state, photo, STORED_SIDE).await?;
    let name = format!("{}.jpg", uuid::Uuid::new_v4());
    tokio::fs::write(state.config.images.join(&name), image)
        .await
        .map_err(AppError::internal)?;
    Ok(name)
}

/// Large enough to read the text of a page, small enough for a model.
pub async fn for_reading(state: &AppState, photo: Vec<u8>) -> Result<Vec<u8>, AppError> {
    shrink(state, photo, READABLE_SIDE).await
}

async fn shrink(state: &AppState, photo: Vec<u8>, max_side: u32) -> Result<Vec<u8>, AppError> {
    let _slot = state
        .image_slots
        .acquire()
        .await
        .map_err(AppError::internal)?;
    tokio::task::spawn_blocking(move || compress(&photo, max_side))
        .await
        .map_err(AppError::internal)?
        .map_err(|error| {
            tracing::info!(%error, "photo not readable");
            AppError::InvalidPhoto
        })
}

pub async fn read(state: &AppState, name: &str) -> Option<Vec<u8>> {
    tokio::fs::read(state.config.images.join(name))
        .await
        .inspect_err(|error| tracing::warn!(%error, name, "photo not available"))
        .ok()
}

pub async fn remove(state: &AppState, name: &str) {
    if let Err(error) = tokio::fs::remove_file(state.config.images.join(name)).await {
        tracing::warn!(%error, name, "photo not removed");
    }
}

/// Encoding again also drops the metadata, such as the place where the photo was taken.
fn compress(photo: &[u8], max_side: u32) -> anyhow::Result<Vec<u8>> {
    let mut decoder = ImageReader::new(Cursor::new(photo))
        .with_guessed_format()?
        .into_decoder()?;
    anyhow::ensure!(
        decoder.total_bytes() <= MAX_DECODED_BYTES,
        "too many pixels"
    );
    let orientation = decoder.orientation()?;
    let color_profile = decoder.icc_profile()?;

    let mut image = DynamicImage::from_decoder(decoder)?;
    if image.width().max(image.height()) > max_side {
        image = image.resize(max_side, max_side, FilterType::CatmullRom);
    }
    image.apply_orientation(orientation);

    let white = Rgba([255; 4]);
    let mut canvas = RgbaImage::from_pixel(image.width(), image.height(), white);
    imageops::overlay(&mut canvas, &image, 0, 0);

    let mut jpeg = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut jpeg, QUALITY);
    if let Some(profile) = color_profile.filter(|profile| profile.get(16..20) == Some(b"RGB ")) {
        encoder.set_icc_profile(profile)?;
    }
    encoder.encode_image(&DynamicImage::from(canvas).into_rgb8())?;
    Ok(jpeg)
}

/// Earlier versions kept links to photos. Those that fail are tried again on the next start.
pub async fn import_links(state: AppState) -> Result<(), AppError> {
    let links: Vec<(String, String)> = sqlx::query_as(
        "SELECT id, image_url FROM recipes WHERE image IS NULL AND image_url IS NOT NULL",
    )
    .fetch_all(&state.db)
    .await?;

    for (id, link) in links {
        let photo = match load(&state, &link).await {
            Ok(photo) => photo,
            Err(error) => {
                tracing::warn!(%error, recipe = id, "photo link not available");
                continue;
            }
        };
        let Ok(name) = store(&state, photo).await else {
            continue;
        };
        let updated = sqlx::query(
            "UPDATE recipes SET image = ?, image_url = NULL
             WHERE id = ? AND image IS NULL AND image_url = ?",
        )
        .bind(&name)
        .bind(&id)
        .bind(&link)
        .execute(&state.db)
        .await?;
        if updated.rows_affected() == 0 {
            remove(&state, &name).await;
        }
    }
    Ok(())
}

async fn load(state: &AppState, link: &str) -> anyhow::Result<Vec<u8>> {
    let inline = link
        .strip_prefix("data:")
        .and_then(|link| link.split_once(";base64,"));
    match inline {
        Some((_, data)) => Ok(STANDARD.decode(data)?),
        None => fetch::download(&state.http, link, MAX_DOWNLOAD_BYTES).await,
    }
}

#[cfg(test)]
mod tests {
    use image::{ImageFormat, RgbImage};

    use super::*;
    use crate::backend::tests::TestState;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut png = Cursor::new(Vec::new());
        RgbaImage::new(width, height)
            .write_to(&mut png, ImageFormat::Png)
            .unwrap();
        png.into_inner()
    }

    #[test]
    fn photos_are_shrunk_and_turned() {
        let jpeg = compress(&png(2400, 600), 1200).unwrap();
        let image = image::load_from_memory_with_format(&jpeg, ImageFormat::Jpeg).unwrap();
        assert_eq!((image.width(), image.height()), (1200, 300));
        assert_eq!(image.into_rgb8().get_pixel(0, 0).0, [255; 3]);

        let turned_right = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
        let mut photo = Vec::new();
        let mut encoder = JpegEncoder::new(&mut photo);
        encoder.set_exif_metadata(turned_right.to_vec()).unwrap();
        encoder.encode_image(&RgbImage::new(40, 20)).unwrap();
        let jpeg = compress(&photo, 1200).unwrap();
        let image = image::load_from_memory(&jpeg).unwrap();
        assert_eq!((image.width(), image.height()), (20, 40));
        assert!(!jpeg.windows(4).any(|bytes| bytes == b"Exif"));

        assert!(compress(b"not a photo", 1200).is_err());
    }

    #[tokio::test]
    async fn links_become_files() {
        let test = TestState::new().await;
        let state = test.state.clone();
        let link = format!("data:image/png;base64,{}", STANDARD.encode(png(10, 10)));
        sqlx::query("INSERT INTO users (id, name, email, password) VALUES ('u', 'Ana', 'a@b', '')")
            .execute(&state.db)
            .await
            .unwrap();
        for (id, link) in [("good", link.as_str()), ("bad", "http://127.0.0.1/x.jpg")] {
            sqlx::query(
                "INSERT INTO recipes (id, user_id, title, image_url) VALUES (?, 'u', 'Flan', ?)",
            )
            .bind(id)
            .bind(link)
            .execute(&state.db)
            .await
            .unwrap();
        }

        import_links(state.clone()).await.unwrap();
        let recipes: Vec<(Option<String>, Option<String>)> =
            sqlx::query_as("SELECT image, image_url FROM recipes ORDER BY id")
                .fetch_all(&state.db)
                .await
                .unwrap();
        assert_eq!(recipes[0], (None, Some("http://127.0.0.1/x.jpg".into())));
        let (Some(name), None) = &recipes[1] else {
            panic!("the link was not converted");
        };
        assert!(read(&state, name).await.is_some());
    }
}
