use serde_json::json;
use spatie_medialibrary::*;
use laravel::model::create;
use support::Article;
let article = create!(support::Article { title: "Guide example" }).await?;
let your_model = article.media_owner()?;
let another_model = ModelRef::new(&your_model.kind, 2);
let path_to_file = directory.path().join("image.png");
let path_to_image = directory.path().join("photo.png");
let path_to_another_image = directory.path().join("another.png");
for path in [&path_to_file, &path_to_image, &path_to_another_image] { std::fs::write(path, support::image())?; }
let mut library = MediaLibrary::new();
library.register_conversion(&your_model.kind, Conversion::new("thumb").width(32).non_queued().non_optimized());
let mut media = library.add_media_from_bytes(&your_model, "fixture.png", support::image())
    .with_custom_properties(json!({"primaryColor": "red"}))
    .to_media_collection("images", None).await?;
let mut media_item = media.clone();
let id = media.id;
