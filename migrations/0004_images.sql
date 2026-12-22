-- File name of the photo. Links in image_url are turned into files when the server starts.
ALTER TABLE recipes ADD COLUMN image TEXT;

CREATE UNIQUE INDEX idx_recipes_image ON recipes(image);
