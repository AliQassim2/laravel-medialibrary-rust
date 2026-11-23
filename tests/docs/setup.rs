use serde_json::json;
use spatie_laravel_contracts::{database::{Database, Model, Models}, Disk};
use spatie_laravel_standin::{adapters::{LocalEvents, MemoryDisk}, database::SqliteDatabase, filesystem::SystemClock};
use spatie_medialibrary::*;

let directory = tempfile::tempdir()?;
let database_path = directory.path().join("database.sqlite");
let mut model_database = support::database(&database_path)?;
let mut database = SqliteDatabase::open(&database_path)?;
let events = LocalEvents::default();
let mut your_models = Models::<support::YourModel>::new(&mut model_database, &events);
let your_model = your_models.find(1)?.unwrap().reference()?;
let another_model = your_models.find(2)?.unwrap().reference()?;
let path_to_file = directory.path().join("image.jpg");
let path_to_image = directory.path().join("photo.jpg");
let path_to_another_image = directory.path().join("another.jpg");
let path_to_pdf_file = directory.path().join("report.pdf");
let path_to_an_excel_file = directory.path().join("spreadsheet.csv");
let small_file = directory.path().join("small.pdf");
let big_file = directory.path().join("big.pdf");
support::files(directory.path())?;
let mut public_disk = support::ExampleDisk::default();
let mut local_disk = support::ExampleDisk::default();
let mut s3_disk = support::ExampleDisk::default();
s3_disk.put("images/mountain.jpg", &support::image()?)?;
let mut storage = Storage::new();
storage.add("public", &mut public_disk);
storage.add("local", &mut local_disk);
storage.add("s3", &mut s3_disk);
let mut library = MediaLibrary::new(&mut database, &events, &SystemClock, storage);
library.register_conversion("your_models", Conversion::new("thumb").width(32).non_queued().non_optimized());
library.register_conversion("your_models", Conversion::new("thumbnail").width(32).non_queued().non_optimized());
library.downloader(support::ExampleDownloader);
let mut media = library.add_media_from_bytes(&your_model, "fixture.jpg", support::image()?)
    .with_custom_properties(json!({"primaryColor": "red"}))
    .to_media_collection("images", None)?;
library.add_media_from_string(&your_model, "invoice").to_media_collection("invoice", None)?;
for index in 3..=26 {
    let collection = if index <= 4 { "downloads" } else { "default" };
    library.add_media_from_string(&your_model, "document").to_media_collection(collection, None)?;
}
let mut media_item = media.clone();
let id = media.id;
let uploads = [support::upload()?];
let upload = support::upload()?;
let mut message = Vec::<u8>::new();
let stream = std::io::Cursor::new(b"my string");
