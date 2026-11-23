use image::{ImageFormat, Rgb, RgbImage};
use serde::{Deserialize, Serialize};
use spatie_laravel_contracts::{
    Disk,
    database::{Database, Model, Models, Table},
    http::Upload,
};
use spatie_laravel_standin::{adapters::LocalEvents, database::SqliteDatabase};
use spatie_medialibrary::{Downloader, MediaMigration, Result};
use std::{io::Cursor, path::Path};

#[derive(Serialize, Deserialize)]
pub struct YourModel {
    id: Option<i64>,
}

impl Model for YourModel {
    const TABLE: &'static str = "your_models";

    fn id(&self) -> Option<i64> {
        self.id
    }

    fn set_id(&mut self, id: i64) {
        self.id = Some(id);
    }
}

pub fn database(path: &Path) -> Result<SqliteDatabase> {
    let mut database = SqliteDatabase::open(path)?;
    database.migrate(&[&MediaMigration])?;
    database.create_table(&Table {
        name: "your_models".into(),
        columns: vec![],
        unique: vec![],
    })?;
    let events = LocalEvents::default();
    let mut models = Models::<YourModel>::new(&mut database, &events);
    models.save(&mut YourModel { id: None })?;
    models.save(&mut YourModel { id: None })?;
    Ok(database)
}

pub fn image() -> Result<Vec<u8>> {
    let mut bytes = Cursor::new(Vec::new());
    RgbImage::from_fn(96, 64, |x, y| Rgb([x as u8, y as u8, 180]))
        .write_to(&mut bytes, ImageFormat::Jpeg)?;
    Ok(bytes.into_inner())
}

pub fn files(directory: &Path) -> Result<()> {
    for name in ["image.jpg", "photo.jpg", "another.jpg"] {
        std::fs::write(directory.join(name), image()?)?;
    }
    for name in ["report.pdf", "small.pdf", "big.pdf"] {
        std::fs::write(directory.join(name), include_bytes!("../fixtures/test.pdf"))?;
    }
    std::fs::write(directory.join("spreadsheet.csv"), b"name,total\nAda,42\n")?;
    Ok(())
}

pub struct ExampleDownloader;

impl Downloader for ExampleDownloader {
    fn download(&self, _url: &str, _maximum: u64) -> Result<(String, Vec<u8>)> {
        Ok(("mountain.jpg".into(), image()?))
    }
}

pub fn upload() -> Result<Upload> {
    Ok(Upload {
        file_name: "image.jpg".into(),
        content_type: Some("image/jpeg".into()),
        reader: Box::new(Cursor::new(image()?)),
    })
}

pub fn response(
    mut response: spatie_laravel_contracts::http::Response,
    archive: bool,
) -> Result<()> {
    let mut bytes = Vec::new();
    assert_eq!(response.status, 200);
    assert!(response.write_body(&mut bytes)? > 0);
    if archive {
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
        assert_eq!(zip.len(), 2);
        for index in 0..zip.len() {
            let mut file = zip.by_index(index)?;
            let mut contents = String::new();
            std::io::Read::read_to_string(&mut file, &mut contents)?;
            assert_eq!(contents, "document");
        }
    } else {
        assert!(image::load_from_memory(&bytes).is_ok());
    }
    Ok(())
}

#[derive(Default)]
pub struct ExampleDisk(spatie_laravel_standin::adapters::MemoryDisk);

impl Disk for ExampleDisk {
    fn get(&self, path: &str) -> spatie_laravel_contracts::Result<Vec<u8>> {
        self.0.get(path)
    }

    fn put(&mut self, path: &str, contents: &[u8]) -> spatie_laravel_contracts::Result<()> {
        self.0.put(path, contents)
    }

    fn delete(&mut self, path: &str) -> spatie_laravel_contracts::Result<()> {
        self.0.delete(path)
    }

    fn url(&self, path: &str) -> spatie_laravel_contracts::Result<String> {
        Ok(format!("https://example.com/media/{path}"))
    }

    fn temporary_url(
        &self,
        path: &str,
        expires_at: u64,
    ) -> spatie_laravel_contracts::Result<String> {
        Ok(format!("{}?expires={expires_at}", self.url(path)?))
    }
}
