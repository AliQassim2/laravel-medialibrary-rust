use crate::{Error, Media, Result};
use spatie_laravel_contracts::Disk;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
};

pub trait PathGenerator: Send + Sync {
    fn directory(&self, media: &Media) -> String;
    fn conversions_directory(&self, media: &Media) -> String {
        format!("{}/conversions", self.directory(media))
    }
    fn responsive_directory(&self, media: &Media) -> String {
        format!("{}/responsive-images", self.directory(media))
    }
}

#[derive(Default)]
pub struct DefaultPathGenerator {
    pub prefix: String,
}
impl PathGenerator for DefaultPathGenerator {
    fn directory(&self, media: &Media) -> String {
        if self.prefix.is_empty() {
            media.id.to_string()
        } else {
            format!("{}/{}", self.prefix.trim_matches('/'), media.id)
        }
    }
}

pub trait FileNamer: Send + Sync {
    fn conversion_file_name(&self, media: &Media, conversion: &str, extension: &str) -> String;
    fn download_file_name(&self, media: &Media) -> String {
        media.file_name.clone()
    }
}
pub struct DefaultFileNamer;
impl FileNamer for DefaultFileNamer {
    fn conversion_file_name(&self, media: &Media, conversion: &str, extension: &str) -> String {
        let stem = std::path::Path::new(&media.file_name)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy();
        format!("{stem}-{conversion}.{extension}")
    }
}

pub trait FileRemover: Send + Sync {
    fn remove(&self, media: &Media, storage: &mut Storage<'_>) -> Result<()>;
}

pub struct ExactFileRemover;
impl FileRemover for ExactFileRemover {
    fn remove(&self, media: &Media, storage: &mut Storage<'_>) -> Result<()> {
        let paths: BTreeSet<_> = std::iter::once((&media.disk, &media.original_path))
            .chain(
                media
                    .generated_conversions
                    .values()
                    .map(|path| (&media.conversions_disk, path)),
            )
            .chain(
                media
                    .responsive_images
                    .values()
                    .flatten()
                    .map(|image| (&media.conversions_disk, &image.path)),
            )
            .collect();
        for (disk, path) in paths {
            storage.delete(disk, path)?;
        }
        Ok(())
    }
}

pub trait UrlGenerator: Send + Sync {
    fn url(&self, disk: &str, path: &str, version: Option<u64>) -> Result<String>;
    fn temporary_url(&self, _disk: &str, _path: &str, _expires_at: u64) -> Result<String> {
        Err(Error::Invalid(
            "temporary URLs require a signing adapter".into(),
        ))
    }
}

/// A named registry of framework disks. Ownership stays with the application.
#[derive(Default)]
pub struct Storage<'a> {
    disks: BTreeMap<String, &'a mut dyn Disk>,
}
impl<'a> Storage<'a> {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn add(&mut self, name: impl Into<String>, disk: &'a mut dyn Disk) {
        self.disks.insert(name.into(), disk);
    }
    pub fn read(&self, disk: &str, path: &str) -> Result<Box<dyn Read + Send>> {
        validate_path(path)?;
        Ok(self
            .disks
            .get(disk)
            .ok_or_else(|| Error::Disk(disk.into()))?
            .read(path)?)
    }
    pub fn write(&mut self, disk: &str, path: &str, reader: &mut dyn Read) -> Result<u64> {
        validate_path(path)?;
        Ok(self
            .disks
            .get_mut(disk)
            .ok_or_else(|| Error::Disk(disk.into()))?
            .write(path, reader)?)
    }
    pub fn write_with_headers(
        &mut self,
        disk: &str,
        path: &str,
        reader: &mut dyn Read,
        headers: &BTreeMap<String, String>,
    ) -> Result<u64> {
        validate_path(path)?;
        Ok(self
            .disks
            .get_mut(disk)
            .ok_or_else(|| Error::Disk(disk.into()))?
            .write_with_headers(path, reader, headers)?)
    }
    pub fn files(&self, disk: &str, prefix: &str) -> Result<Vec<String>> {
        if !prefix.is_empty() {
            validate_path(prefix)?;
        }
        Ok(self
            .disks
            .get(disk)
            .ok_or_else(|| Error::Disk(disk.into()))?
            .files(prefix)?)
    }
    pub fn get(&self, disk: &str, path: &str) -> Result<Vec<u8>> {
        validate_path(path)?;
        Ok(self
            .disks
            .get(disk)
            .ok_or_else(|| Error::Disk(disk.into()))?
            .get(path)?)
    }
    pub fn put(&mut self, disk: &str, path: &str, bytes: &[u8]) -> Result<()> {
        validate_path(path)?;
        Ok(self
            .disks
            .get_mut(disk)
            .ok_or_else(|| Error::Disk(disk.into()))?
            .put(path, bytes)?)
    }
    pub fn delete(&mut self, disk: &str, path: &str) -> Result<()> {
        validate_path(path)?;
        Ok(self
            .disks
            .get_mut(disk)
            .ok_or_else(|| Error::Disk(disk.into()))?
            .delete(path)?)
    }
    pub fn contains_disk(&self, disk: &str) -> bool {
        self.disks.contains_key(disk)
    }
    pub fn url(&self, disk: &str, path: &str) -> Result<String> {
        validate_path(path)?;
        Ok(self
            .disks
            .get(disk)
            .ok_or_else(|| Error::Disk(disk.into()))?
            .url(path)?)
    }
    pub fn temporary_url(&self, disk: &str, path: &str, expires_at: u64) -> Result<String> {
        validate_path(path)?;
        Ok(self
            .disks
            .get(disk)
            .ok_or_else(|| Error::Disk(disk.into()))?
            .temporary_url(path, expires_at)?)
    }
}

pub(crate) fn validate_path(path: &str) -> Result<()> {
    if path.is_empty()
        || path.starts_with('/')
        || path.contains(['\\', '\0', ':'])
        || path.split('/').any(|part| {
            part.is_empty() || part == "." || part == ".." || part.chars().any(char::is_control)
        })
    {
        return Err(Error::Invalid(format!("unsafe storage path: {path}")));
    }
    Ok(())
}

pub(crate) fn validate_file_name(name: &str) -> Result<()> {
    validate_path(name)?;
    if name.contains('/') {
        return Err(Error::Invalid(
            "file names cannot contain directories".into(),
        ));
    }
    Ok(())
}

pub trait Downloader: Send + Sync {
    fn download(&self, url: &str, maximum: u64) -> Result<(String, Vec<u8>)>;
    fn stream(&self, url: &str, maximum: u64) -> Result<(String, Box<dyn Read + Send>)> {
        let (name, bytes) = self.download(url, maximum)?;
        Ok((name, Box::new(std::io::Cursor::new(bytes))))
    }
}

/// HTTP(S) downloads with certificate verification, a size cap and a total timeout.
/// Applications accepting untrusted URLs should inject a downloader with their SSRF policy.
pub struct HttpDownloader;
impl Downloader for HttpDownloader {
    fn download(&self, url: &str, maximum: u64) -> Result<(String, Vec<u8>)> {
        let (name, mut reader) = self.stream(url, maximum)?;
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes)?;
        if bytes.len() as u64 > maximum {
            return Err(Error::TooBig {
                actual: bytes.len() as u64,
                maximum,
            });
        }
        Ok((name, bytes))
    }
    fn stream(&self, url: &str, maximum: u64) -> Result<(String, Box<dyn Read + Send>)> {
        let url = url::Url::parse(url).map_err(|error| Error::Download(error.to_string()))?;
        if !matches!(url.scheme(), "http" | "https")
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err(Error::Download(
                "only HTTP(S) URLs without credentials are allowed".into(),
            ));
        }
        let name = url
            .path_segments()
            .and_then(Iterator::last)
            .filter(|name| !name.is_empty())
            .unwrap_or("download")
            .to_owned();
        let client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .map_err(|error| Error::Download(error.to_string()))?;
        let response = client
            .get(url)
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .map_err(|error| Error::Download(error.to_string()))?;
        Ok((name, Box::new(response.take(maximum.saturating_add(1)))))
    }
}
