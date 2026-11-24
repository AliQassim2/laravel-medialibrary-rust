use crate::{
    Collection, Conversion, DefaultFileNamer, DefaultPathGenerator, Download, Downloader, Error,
    ExactFileRemover, FileInfo, FileNamer, FileRemover, HttpDownloader, ImageProcessor, Media,
    ModelKey, ModelRef, PathGenerator, RasterProcessor, ResponsiveImage, Result, Scheduling,
    Storage, UrlGenerator,
    conversion::{
        BlurredPlaceholder, FileSizeOptimizedWidthCalculator, TinyPlaceholderGenerator,
        WidthCalculator,
    },
    input::Input,
    storage::{validate_file_name, validate_path},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use spatie_laravel_contracts::{
    Clock, DurableQueue, Event, Events, Job, Queue, Runtime, ServiceProvider,
    database::{Attributes, Column, ColumnType, Database, Migration, Query, Table},
    queue::{DatabaseQueue, QueueMigration},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Seek, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

#[path = "maintenance.rs"]
mod maintenance;
pub use maintenance::{
    Maintenance, MaintenanceReport, Selection, WorkerOptions, register_commands,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub disk: String,
    pub conversions_disk: Option<String>,
    pub max_file_size: u64,
    pub disallowed_extensions: Vec<String>,
    pub allowed_extensions: Option<Vec<String>>,
    pub queue_name: String,
    pub queue_conversions_by_default: bool,
    pub responsive_images_scheduling: Scheduling,
    pub version_urls: bool,
    pub tiny_placeholders: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            disk: "public".into(),
            conversions_disk: None,
            max_file_size: 10 * 1024 * 1024,
            disallowed_extensions: [
                "php", "php3", "php4", "php5", "php6", "php7", "php8", "phtml", "phtm", "pht",
                "phps", "phar", "shtml", "shtm", "stm", "htaccess", "htpasswd", "cgi", "pl", "asp",
                "aspx", "jsp", "jspx", "py", "sh", "exe", "bat", "cmd", "com",
            ]
            .map(str::to_owned)
            .to_vec(),
            allowed_extensions: None,
            queue_name: "media".into(),
            queue_conversions_by_default: true,
            responsive_images_scheduling: Scheduling::Queued,
            version_urls: false,
            tiny_placeholders: true,
        }
    }
}

pub struct MediaMigration;
impl Migration for MediaMigration {
    fn name(&self) -> &'static str {
        "create_media_library"
    }
    fn up(&self, database: &mut dyn Database) -> spatie_laravel_contracts::Result<()> {
        database.create_table(&Table {
            name: "media".into(),
            columns: vec![
                Column {
                    name: "owner_kind".into(),
                    kind: ColumnType::Text,
                    nullable: false,
                },
                Column {
                    name: "owner_id".into(),
                    kind: ColumnType::Json,
                    nullable: false,
                },
                Column {
                    name: "collection_name".into(),
                    kind: ColumnType::Text,
                    nullable: false,
                },
                Column {
                    name: "data".into(),
                    kind: ColumnType::Json,
                    nullable: false,
                },
                Column {
                    name: "revision".into(),
                    kind: ColumnType::Integer,
                    nullable: false,
                },
            ],
            unique: Vec::new(),
        })?;
        database.migrate(&[&QueueMigration])
    }
}

pub struct MediaServiceProvider;
impl ServiceProvider for MediaServiceProvider {
    fn register(&self, runtime: &mut dyn Runtime) -> spatie_laravel_contracts::Result<()> {
        runtime
            .config_mut()
            .defaults("media-library", serde_json::to_value(Config::default())?)
    }
}

/// Implement on application models in place of inheritance or dynamic model traits.
pub trait HasMedia {
    fn media_owner(&self) -> ModelRef;
    fn media_collections(&self) -> Vec<Collection> {
        Vec::new()
    }
    fn media_conversions(&self, _media: Option<&Media>) -> Vec<Conversion> {
        Vec::new()
    }
}

pub struct MediaLibrary<'a> {
    database: &'a mut dyn Database,
    events: &'a dyn Events,
    clock: &'a dyn Clock,
    queue: Option<&'a mut dyn Queue>,
    dispatching_outbox: bool,
    storage: Storage<'a>,
    pub config: Config,
    collections: BTreeMap<(String, String), Collection>,
    conversions: BTreeMap<String, Vec<Conversion>>,
    models: BTreeMap<(String, ModelKey), Arc<dyn HasMedia + Send + Sync>>,
    path_generator: Arc<dyn PathGenerator>,
    file_namer: Arc<dyn FileNamer>,
    file_remover: Arc<dyn FileRemover>,
    url_generator: Option<Arc<dyn UrlGenerator>>,
    processor: Arc<dyn ImageProcessor>,
    downloader: Arc<dyn Downloader>,
    width_calculator: Arc<dyn WidthCalculator>,
    placeholder: Arc<dyn TinyPlaceholderGenerator>,
}

impl<'a> MediaLibrary<'a> {
    pub fn new(
        database: &'a mut dyn Database,
        events: &'a dyn Events,
        clock: &'a dyn Clock,
        storage: Storage<'a>,
    ) -> Self {
        Self {
            database,
            events,
            clock,
            queue: None,
            dispatching_outbox: false,
            storage,
            config: Config::default(),
            collections: BTreeMap::new(),
            conversions: BTreeMap::new(),
            models: BTreeMap::new(),
            path_generator: Arc::new(DefaultPathGenerator::default()),
            file_namer: Arc::new(DefaultFileNamer),
            file_remover: Arc::new(ExactFileRemover),
            url_generator: None,
            processor: Arc::new(RasterProcessor),
            downloader: Arc::new(HttpDownloader),
            width_calculator: Arc::new(FileSizeOptimizedWidthCalculator),
            placeholder: Arc::new(BlurredPlaceholder),
        }
    }
    pub fn queue(&mut self, queue: &'a mut dyn Queue) {
        self.queue = Some(queue);
    }
    pub fn path_generator(&mut self, generator: impl PathGenerator + 'static) {
        self.path_generator = Arc::new(generator);
    }
    pub fn file_namer(&mut self, namer: impl FileNamer + 'static) {
        self.file_namer = Arc::new(namer);
    }
    pub fn file_remover(&mut self, remover: impl FileRemover + 'static) {
        self.file_remover = Arc::new(remover);
    }
    pub fn url_generator(&mut self, generator: impl UrlGenerator + 'static) {
        self.url_generator = Some(Arc::new(generator));
    }
    pub fn image_processor(&mut self, processor: impl ImageProcessor + 'static) {
        self.processor = Arc::new(processor);
    }
    pub fn downloader(&mut self, downloader: impl Downloader + 'static) {
        self.downloader = Arc::new(downloader);
    }
    pub fn width_calculator(&mut self, calculator: impl WidthCalculator + 'static) {
        self.width_calculator = Arc::new(calculator);
    }
    pub fn placeholder_generator(&mut self, generator: impl TinyPlaceholderGenerator + 'static) {
        self.placeholder = Arc::new(generator);
    }
    pub fn register_collection(&mut self, model_kind: impl Into<String>, collection: Collection) {
        self.collections
            .insert((model_kind.into(), collection.name.clone()), collection);
    }
    pub fn register_conversion(&mut self, model_kind: impl Into<String>, conversion: Conversion) {
        self.conversions
            .entry(model_kind.into())
            .or_default()
            .push(conversion);
    }
    pub fn register_model(&mut self, model: impl HasMedia + Send + Sync + 'static) {
        let owner = model.media_owner();
        for collection in model.media_collections() {
            self.register_collection(&owner.kind, collection);
        }
        self.models.insert((owner.kind, owner.id), Arc::new(model));
    }
    pub fn registered_collections(&self, owner: &ModelRef) -> Vec<&Collection> {
        self.collections
            .iter()
            .filter(|((kind, _), _)| kind == &owner.kind)
            .map(|(_, collection)| collection)
            .collect()
    }
    fn collection(&self, owner: &ModelRef, name: &str) -> Collection {
        self.collections
            .get(&(owner.kind.clone(), name.into()))
            .cloned()
            .unwrap_or_else(|| Collection::new(name))
    }

    pub fn add_media<'b>(
        &'b mut self,
        owner: &ModelRef,
        path: impl AsRef<Path>,
    ) -> Result<FileAdder<'b, 'a>> {
        let path = path.as_ref();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| Error::Invalid("file name is not UTF-8".into()))?;
        let mut adder = self.add_media_from_stream(owner, name, std::fs::File::open(path)?)?;
        adder.source = Some(path.to_owned());
        Ok(adder)
    }
    pub fn copy_media<'b>(
        &'b mut self,
        owner: &ModelRef,
        path: impl AsRef<Path>,
    ) -> Result<FileAdder<'b, 'a>> {
        Ok(self.add_media(owner, path)?.preserving_original())
    }
    pub fn add_media_from_bytes<'b>(
        &'b mut self,
        owner: &ModelRef,
        name: impl Into<String>,
        bytes: impl Into<Vec<u8>>,
    ) -> FileAdder<'b, 'a> {
        FileAdder::new(
            self,
            owner.clone(),
            name.into(),
            Input::Bytes(std::io::Cursor::new(bytes.into())),
        )
    }
    pub fn add_media_from_string<'b>(
        &'b mut self,
        owner: &ModelRef,
        text: &str,
    ) -> FileAdder<'b, 'a> {
        self.add_media_from_bytes(owner, "text.txt", text.as_bytes())
    }
    pub fn add_media_from_stream<'b>(
        &'b mut self,
        owner: &ModelRef,
        name: impl Into<String>,
        stream: impl Read,
    ) -> Result<FileAdder<'b, 'a>> {
        let input = Input::spool(stream, self.config.max_file_size)?;
        Ok(FileAdder::new(self, owner.clone(), name.into(), input))
    }
    pub fn add_media_from_base64<'b>(
        &'b mut self,
        owner: &ModelRef,
        name: impl Into<String>,
        encoded: &str,
    ) -> Result<FileAdder<'b, 'a>> {
        let encoded = if encoded.starts_with("data:") {
            encoded
                .split_once(";base64,")
                .ok_or_else(|| Error::Invalid("expected base64 data URI".into()))?
                .1
        } else {
            encoded
        };
        if encoded.len() as u64 > self.config.max_file_size.div_ceil(3).saturating_mul(4) {
            return Err(Error::TooBig {
                actual: encoded.len() as u64 * 3 / 4,
                maximum: self.config.max_file_size,
            });
        }
        let decoder = base64::read::DecoderReader::new(
            encoded.as_bytes(),
            &base64::engine::general_purpose::STANDARD,
        );
        self.add_media_from_stream(owner, name, decoder)
    }
    pub fn add_media_from_url<'b>(
        &'b mut self,
        owner: &ModelRef,
        url: &str,
    ) -> Result<FileAdder<'b, 'a>> {
        let (name, reader) = self.downloader.stream(url, self.config.max_file_size)?;
        self.add_media_from_stream(owner, name, reader)
    }
    pub fn add_media_from_disk<'b>(
        &'b mut self,
        owner: &ModelRef,
        disk: &str,
        path: &str,
    ) -> Result<FileAdder<'b, 'a>> {
        let reader = self.storage.read(disk, path)?;
        let name = path.rsplit('/').next().unwrap_or(path);
        let mut adder = self.add_media_from_stream(owner, name, reader)?;
        adder.disk_source = Some((disk.into(), path.into()));
        Ok(adder)
    }
    fn validate_size(&self, size: u64) -> Result<()> {
        if size > self.config.max_file_size {
            Err(Error::TooBig {
                actual: size,
                maximum: self.config.max_file_size,
            })
        } else {
            Ok(())
        }
    }

    pub fn find(&self, id: i64) -> Result<Media> {
        let row = self
            .database
            .find("media", id)?
            .ok_or(Error::NotFound(id))?;
        Ok(serde_json::from_value(
            row.get("data")
                .cloned()
                .ok_or_else(|| Error::Invalid("media row is missing data".into()))?,
        )?)
    }
    pub fn get_media(&self, owner: &ModelRef, collection: &str) -> Result<Vec<Media>> {
        let mut equals = Attributes::new();
        equals.insert("owner_kind".into(), json!(owner.kind));
        equals.insert("owner_id".into(), json!(owner.id));
        if collection != "*" {
            equals.insert("collection_name".into(), json!(collection));
        }
        let mut media = self
            .database
            .query(
                "media",
                &Query {
                    equals,
                    ..Query::default()
                },
            )?
            .into_iter()
            .map(|row| Ok(serde_json::from_value(row["data"].clone())?))
            .collect::<Result<Vec<Media>>>()?;
        media.sort_by_key(|media| (media.order_column, media.id));
        Ok(media)
    }
    pub fn find_as<M: serde::de::DeserializeOwned>(&self, id: i64) -> Result<M> {
        Ok(serde_json::from_value(serde_json::to_value(
            self.find(id)?,
        )?)?)
    }
    pub fn save_as<M: Serialize + serde::de::DeserializeOwned>(
        &mut self,
        model: &mut M,
    ) -> Result<()> {
        let mut media: Media = serde_json::from_value(serde_json::to_value(&*model)?)?;
        self.save(&mut media)?;
        *model = serde_json::from_value(serde_json::to_value(media)?)?;
        Ok(())
    }
    pub fn get_media_filtered(
        &self,
        owner: &ModelRef,
        collection: &str,
        filter: impl Fn(&Media) -> bool,
    ) -> Result<Vec<Media>> {
        Ok(self
            .get_media(owner, collection)?
            .into_iter()
            .filter(filter)
            .collect())
    }
    pub fn get_first_media(&self, owner: &ModelRef, collection: &str) -> Result<Option<Media>> {
        Ok(self.get_media(owner, collection)?.into_iter().next())
    }
    pub fn get_last_media(&self, owner: &ModelRef, collection: &str) -> Result<Option<Media>> {
        Ok(self.get_media(owner, collection)?.pop())
    }
    pub fn has_media(&self, owner: &ModelRef, collection: &str) -> Result<bool> {
        Ok(!self.get_media(owner, collection)?.is_empty())
    }
    pub fn save(&mut self, media: &mut Media) -> Result<()> {
        let existing = self.find(media.id)?;
        if existing.revision != media.revision {
            return Err(Error::Conflict(media.id));
        }
        if existing.original_path != media.original_path
            || existing.disk != media.disk
            || existing.conversions_disk != media.conversions_disk
            || existing.file_name != media.file_name
            || existing.uuid != media.uuid
            || existing.generated_conversions != media.generated_conversions
            || existing.responsive_images != media.responsive_images
        {
            return Err(Error::Invalid(
                "use move_media or rename_media to change storage identity".into(),
            ));
        }
        media.updated_at = self
            .clock
            .now()
            .as_secs()
            .max(existing.updated_at.saturating_add(1));
        self.persist(media)
    }
    fn persist(&mut self, media: &mut Media) -> Result<()> {
        let existing = self.find(media.id)?;
        let jobs = if existing.manipulations != media.manipulations {
            self.conversion_jobs(media, existing.responsive_images.contains_key(""))?
        } else {
            Vec::new()
        };
        let queue = &self.config.queue_name;
        let previous = media.revision;
        let mut next = media.clone();
        next.revision = previous
            .checked_add(1)
            .ok_or_else(|| Error::Invalid("revision overflow".into()))?;
        let attributes = attributes(&next)?;
        let mut changed = false;
        self.database.transaction(&mut |database| {
            changed = database.compare_and_swap(
                "media",
                media.id,
                &Attributes::from_iter([("revision".into(), json!(previous))]),
                &attributes,
            )?;
            if changed {
                for (scheduling, job) in &jobs {
                    DatabaseQueue::new(database)
                        .push(&outbox_name(*scheduling, queue), job.clone())?;
                }
            }
            Ok(())
        })?;
        if !changed {
            return Err(Error::Conflict(media.id));
        }
        *media = next;
        if !jobs.is_empty() {
            self.dispatch_outbox()?;
            *media = self.find(media.id)?;
        }
        Ok(())
    }
    fn event(&mut self, name: &str, media: &Media) -> Result<()> {
        self.dispatch_event(Event {
            name: name.into(),
            payload: serde_json::to_value(media)?,
        })
    }
    fn dispatch_event(&mut self, event: Event) -> Result<()> {
        if self.database.in_transaction() {
            DatabaseQueue::new(self.database).push(
                &outbox_name(Scheduling::Immediate, &self.config.queue_name),
                Job {
                    name: "media.event".into(),
                    payload: serde_json::to_value(event)?,
                },
            )?;
        } else {
            self.events.dispatch(&event)?;
        }
        Ok(())
    }

    pub fn get_path<'b>(&self, media: &'b Media, conversion: &str) -> Result<(&'b str, &'b str)> {
        if conversion.is_empty() {
            Ok((&media.disk, &media.original_path))
        } else {
            Ok((
                &media.conversions_disk,
                media
                    .generated_conversions
                    .get(conversion)
                    .ok_or_else(|| Error::Conversion(conversion.into()))?,
            ))
        }
    }
    pub fn get_url(&self, media: &Media, conversion: &str) -> Result<String> {
        let (disk, path) = self.get_path(media, conversion)?;
        self.url_for(disk, path, media.updated_at)
    }
    fn url_for(&self, disk: &str, path: &str, updated_at: u64) -> Result<String> {
        let version = self.config.version_urls.then_some(updated_at);
        if let Some(generator) = &self.url_generator {
            return generator.url(disk, path, version);
        }
        let mut url = self.storage.url(disk, path)?;
        if let Some(version) = version {
            url.push(if url.contains('?') { '&' } else { '?' });
            url.push_str(&format!("v={version}"));
        }
        Ok(url)
    }
    pub fn get_available_url(&self, media: &Media, conversions: &[&str]) -> Result<String> {
        for conversion in conversions {
            if media.has_generated_conversion(conversion) {
                return self.get_url(media, conversion);
            }
        }
        self.get_url(media, "")
    }
    pub fn get_temporary_url(
        &self,
        media: &Media,
        conversion: &str,
        expires_at: u64,
    ) -> Result<String> {
        let (disk, path) = self.get_path(media, conversion)?;
        if let Some(generator) = &self.url_generator {
            generator.temporary_url(disk, path, expires_at)
        } else {
            self.storage.temporary_url(disk, path, expires_at)
        }
    }
    pub fn get_first_media_url(
        &self,
        owner: &ModelRef,
        collection: &str,
        conversion: &str,
    ) -> Result<String> {
        if let Some(media) = self.get_first_media(owner, collection)? {
            return self.get_url(&media, conversion);
        }
        Ok(self
            .collection(owner, collection)
            .fallback_urls
            .get(conversion)
            .cloned()
            .unwrap_or_default())
    }
    pub fn get_first_media_path(
        &self,
        owner: &ModelRef,
        collection: &str,
        conversion: &str,
    ) -> Result<String> {
        if let Some(media) = self.get_first_media(owner, collection)? {
            return Ok(self.get_path(&media, conversion)?.1.into());
        }
        Ok(self
            .collection(owner, collection)
            .fallback_paths
            .get(conversion)
            .cloned()
            .unwrap_or_default())
    }
    pub fn download(&self, media: &Media, conversion: &str) -> Result<Download> {
        let (disk, path) = self.get_path(media, conversion)?;
        let bytes = self.storage.get(disk, path)?;
        Ok(Download {
            file_name: path.rsplit('/').next().unwrap_or(&media.file_name).into(),
            content_type: if conversion.is_empty() {
                media.mime_type.clone()
            } else {
                file_format::FileFormat::from_bytes(&bytes)
                    .media_type()
                    .into()
            },
            bytes,
        })
    }
    pub fn stream(&self, media: &Media, conversion: &str) -> Result<Box<dyn Read + Send>> {
        let (disk, path) = self.get_path(media, conversion)?;
        self.storage.read(disk, path)
    }
    pub fn add_media_from_upload<'b>(
        &'b mut self,
        owner: &ModelRef,
        upload: spatie_laravel_contracts::http::Upload,
    ) -> Result<FileAdder<'b, 'a>> {
        self.add_media_from_stream(owner, upload.file_name, upload.reader)
    }
    pub fn response(
        &self,
        media: &Media,
        conversion: &str,
        inline: bool,
    ) -> Result<spatie_laravel_contracts::http::Response> {
        let path = self.get_path(media, conversion)?.1;
        let name = path.rsplit('/').next().unwrap_or(&media.file_name);
        let encoded: String = url::form_urlencoded::byte_serialize(name.as_bytes())
            .collect::<String>()
            .replace('+', "%20");
        let content_type = if conversion.is_empty() {
            media.mime_type.as_str()
        } else {
            match std::path::Path::new(path)
                .extension()
                .and_then(|extension| extension.to_str())
                .unwrap_or("")
            {
                "jpg" | "jpeg" => "image/jpeg",
                "png" => "image/png",
                "webp" => "image/webp",
                "gif" => "image/gif",
                "avif" => "image/avif",
                "tiff" => "image/tiff",
                "bmp" => "image/bmp",
                _ => "application/octet-stream",
            }
        };
        Ok(
            spatie_laravel_contracts::http::Response::new(200, self.stream(media, conversion)?)
                .header("content-type", content_type)?
                .header(
                    "content-disposition",
                    &format!(
                        "{}; filename*=UTF-8''{encoded}",
                        if inline { "inline" } else { "attachment" }
                    ),
                )?
                .header("x-content-type-options", "nosniff")?,
        )
    }
    pub fn attachment(
        &self,
        media: &Media,
        conversion: &str,
    ) -> Result<spatie_laravel_contracts::http::Attachment> {
        let response = self.response(media, conversion, false)?;
        Ok(spatie_laravel_contracts::http::Attachment {
            file_name: self
                .get_path(media, conversion)?
                .1
                .rsplit('/')
                .next()
                .unwrap_or(&media.file_name)
                .into(),
            content_type: response.headers["content-type"].clone(),
            body: response.body,
        })
    }
    pub fn download_zip(&self, media: &[Media], output: impl Write) -> Result<()> {
        self.download_zip_with_options(media, output, zip::write::SimpleFileOptions::default())
    }
    pub fn download_zip_with_options(
        &self,
        media: &[Media],
        output: impl Write,
        options: zip::write::SimpleFileOptions,
    ) -> Result<()> {
        let names = crate::archive::names(media, self.file_namer.as_ref())?;
        crate::archive::write(
            names
                .into_iter()
                .zip(media.iter().map(|media| self.stream(media, ""))),
            output,
            options,
        )
    }
    pub fn zip_response(
        &self,
        media: &[Media],
        file_name: &str,
        options: zip::write::SimpleFileOptions,
    ) -> Result<spatie_laravel_contracts::http::Response> {
        validate_file_name(file_name)?;
        let names = crate::archive::names(media, self.file_namer.as_ref())?;
        let entries = names
            .into_iter()
            .zip(media)
            .map(|(name, media)| Ok((name, self.stream(media, "")?)))
            .collect::<Result<Vec<_>>>()?;
        let encoded = url::form_urlencoded::byte_serialize(file_name.as_bytes())
            .collect::<String>()
            .replace('+', "%20");
        Ok(spatie_laravel_contracts::http::Response::new(
            200,
            crate::archive::stream(entries, options),
        )
        .header("content-type", "application/zip")?
        .header(
            "content-disposition",
            &format!("attachment; filename*=UTF-8''{encoded}"),
        )?
        .header("x-content-type-options", "nosniff")?)
    }
    pub fn delete_media(&mut self, id: i64) -> Result<()> {
        let queue_name = outbox_name(Scheduling::Immediate, &self.config.queue_name);
        if self.database.in_transaction() {
            let media = self.find(id)?;
            DatabaseQueue::new(self.database).push(
                &queue_name,
                Job {
                    name: "media.cleanup".into(),
                    payload: serde_json::to_value(&media)?,
                },
            )?;
            self.database.delete("media", id)?;
            return Ok(());
        }
        let remover = &self.file_remover;
        let storage = &mut self.storage;
        self.database.transaction(&mut |database| {
            let row = database
                .find("media", id)?
                .ok_or_else(|| spatie_laravel_contracts::Error::NotFound(format!("media {id}")))?;
            let media: Media = serde_json::from_value(row["data"].clone())?;
            remover.remove(&media, storage).map_err(framework_error)?;
            database.delete("media", id)?;
            DatabaseQueue::new(database).push(
                &queue_name,
                Job {
                    name: "media.event".into(),
                    payload: serde_json::to_value(Event {
                        name: "media.deleted".into(),
                        payload: serde_json::to_value(&media)?,
                    })?,
                },
            )?;
            Ok(())
        })?;
        self.dispatch_outbox()?;
        Ok(())
    }
    pub fn clear_media_collection(&mut self, owner: &ModelRef, collection: &str) -> Result<()> {
        self.clear_media_collection_except(owner, collection, &[])
    }
    pub fn clear_media_collection_except(
        &mut self,
        owner: &ModelRef,
        collection: &str,
        excluded: &[i64],
    ) -> Result<()> {
        for media in self.get_media(owner, collection)? {
            if !excluded.contains(&media.id) {
                self.delete_media(media.id)?;
            }
        }
        self.dispatch_event(Event {
            name: "media.collection_cleared".into(),
            payload: json!({"owner":owner,"collection":collection,"excluded":excluded}),
        })?;
        Ok(())
    }
    /// Call from the application's model-deletion hook; soft deletes should not call this.
    pub fn delete_owner(&mut self, owner: &ModelRef, preserve_media: bool) -> Result<()> {
        if !preserve_media {
            self.clear_media_collection(owner, "*")?;
        }
        Ok(())
    }
    pub fn set_new_order(&mut self, owner: &ModelRef, ids: &[i64], start: i64) -> Result<()> {
        let mut seen = BTreeSet::new();
        let mut updates = Vec::new();
        for (offset, id) in ids.iter().enumerate() {
            let mut media = self.find(*id)?;
            if media.owner != *owner || !seen.insert(id) {
                return Err(Error::Invalid(
                    "order requires distinct media owned by the model".into(),
                ));
            }
            media.order_column = start
                .checked_add(offset as i64)
                .ok_or_else(|| Error::Invalid("order overflow".into()))?;
            updates.push(media);
        }
        self.database.transaction(&mut |database| {
            for snapshot in &updates {
                let mut media = snapshot.clone();
                media.revision = media.revision.checked_add(1).ok_or_else(|| {
                    spatie_laravel_contracts::Error::Invalid("revision overflow".into())
                })?;
                if !database.compare_and_swap(
                    "media",
                    media.id,
                    json!({"revision":snapshot.revision}).as_object().unwrap(),
                    &attributes(&media).map_err(framework_error)?,
                )? {
                    return Err(spatie_laravel_contracts::Error::Invalid(format!(
                        "media {} changed concurrently",
                        media.id
                    )));
                }
            }
            Ok(())
        })?;
        Ok(())
    }
    pub fn move_media(
        &mut self,
        id: i64,
        owner: &ModelRef,
        collection: &str,
        disk: Option<&str>,
    ) -> Result<Media> {
        let old = self.find(id)?;
        let copy = self.copy_to(id, owner, collection, disk)?;
        self.delete_media(old.id)?;
        Ok(copy)
    }
    pub fn copy_to(
        &mut self,
        id: i64,
        owner: &ModelRef,
        collection: &str,
        disk: Option<&str>,
    ) -> Result<Media> {
        let media = self.find(id)?;
        let reader = self.stream(&media, "")?;
        let mut adder = self
            .add_media_from_stream(owner, media.file_name, reader)?
            .using_name(media.name)
            .set_order(media.order_column)
            .with_custom_properties(media.custom_properties)
            .add_custom_headers(media.custom_headers);
        adder.manipulations = media.manipulations;
        adder.to_media_collection(collection, disk)
    }
    pub fn rename_media(&mut self, id: i64, name: &str) -> Result<Media> {
        validate_file_name(name)?;
        self.validate_extension(name)?;
        let storage = &mut self.storage;
        let file_namer = &self.file_namer;
        let queue = outbox_name(Scheduling::Immediate, &self.config.queue_name);
        let now = self.clock.now().as_secs();
        self.database.transaction(&mut |database| {
            let row = database
                .find("media", id)?
                .ok_or_else(|| spatie_laravel_contracts::Error::NotFound(format!("media {id}")))?;
            let mut media: Media = serde_json::from_value(row["data"].clone())?;
            let previous = media.original_path.clone();
            let directory = previous
                .rsplit_once('/')
                .ok_or_else(|| {
                    spatie_laravel_contracts::Error::Invalid("original has no directory".into())
                })?
                .0;
            let next = format!("{directory}/{name}");
            if previous == next {
                return Ok(());
            }
            let mut reader = storage
                .read(&media.disk, &previous)
                .map_err(framework_error)?;
            storage
                .write_with_headers(&media.disk, &next, &mut reader, &media.custom_headers)
                .map_err(framework_error)?;
            let mut obsolete = vec![(media.disk.clone(), previous)];
            media.file_name = name.into();
            media.original_path = next;
            for (conversion, previous) in media.generated_conversions.clone() {
                let extension = Path::new(&previous)
                    .extension()
                    .and_then(|value| value.to_str())
                    .unwrap_or("");
                let file_name = file_namer.conversion_file_name(&media, &conversion, extension);
                validate_file_name(&file_name).map_err(framework_error)?;
                let directory = previous
                    .rsplit_once('/')
                    .ok_or_else(|| {
                        spatie_laravel_contracts::Error::Invalid(
                            "conversion has no directory".into(),
                        )
                    })?
                    .0;
                let next = format!("{directory}/{file_name}");
                if next == previous {
                    continue;
                }
                let mut headers = media.custom_headers.clone();
                headers.retain(|key, _| key.to_ascii_lowercase().replace('-', "") != "contenttype");
                let mime = match extension {
                    "jpg" | "jpeg" => "image/jpeg",
                    "png" => "image/png",
                    "webp" => "image/webp",
                    "gif" => "image/gif",
                    "avif" => "image/avif",
                    "tif" | "tiff" => "image/tiff",
                    "bmp" => "image/bmp",
                    _ => "application/octet-stream",
                };
                headers.insert("content-type".into(), mime.into());
                let mut reader = storage
                    .read(&media.conversions_disk, &previous)
                    .map_err(framework_error)?;
                storage
                    .write_with_headers(&media.conversions_disk, &next, &mut reader, &headers)
                    .map_err(framework_error)?;
                media.generated_conversions.insert(conversion, next);
                obsolete.push((media.conversions_disk.clone(), previous));
            }
            media.revision = media.revision.checked_add(1).ok_or_else(|| {
                spatie_laravel_contracts::Error::Invalid("revision overflow".into())
            })?;
            media.updated_at = now.max(media.updated_at.saturating_add(1));
            database.update("media", id, &attributes(&media).map_err(framework_error)?)?;
            DatabaseQueue::new(database).push(
                &queue,
                Job {
                    name: "media.files_cleanup".into(),
                    payload: json!({"media_id":id,"files":obsolete}),
                },
            )?;
            Ok(())
        })?;
        self.dispatch_outbox()?;
        self.find(id)
    }
    fn validate_extension(&self, name: &str) -> Result<()> {
        let parts: Vec<_> = name
            .split('.')
            .skip(1)
            .map(str::to_ascii_lowercase)
            .collect();
        if parts.iter().any(|part| {
            self.config
                .disallowed_extensions
                .iter()
                .any(|extension| extension.trim_start_matches('.').eq_ignore_ascii_case(part))
        }) {
            return Err(Error::Rejected("dangerous extension".into()));
        }
        if let Some(allowed) = &self.config.allowed_extensions
            && !allowed.is_empty()
            && !parts.last().is_some_and(|part| {
                allowed
                    .iter()
                    .any(|extension| extension.trim_start_matches('.').eq_ignore_ascii_case(part))
            })
        {
            return Err(Error::Rejected("extension is not allowed".into()));
        }
        Ok(())
    }

    fn conversions_for(&self, media: &Media) -> Vec<Conversion> {
        let mut conversions = BTreeMap::new();
        let instance_conversions = self
            .models
            .get(&(media.owner.kind.clone(), media.owner.id.clone()))
            .map(|model| model.media_conversions(Some(media)))
            .unwrap_or_default();
        for conversion in self
            .conversions
            .get(&media.owner.kind)
            .into_iter()
            .flatten()
            .chain(instance_conversions.iter())
            .chain(
                self.collection(&media.owner, &media.collection_name)
                    .conversions
                    .iter(),
            )
        {
            if conversion.applies_to(&media.collection_name) {
                conversions.insert(conversion.name.clone(), conversion.clone());
            }
        }
        conversions.into_values().collect()
    }
    fn conversion_jobs(&self, media: &Media, responsive: bool) -> Result<Vec<(Scheduling, Job)>> {
        let mut jobs = Vec::new();
        if !self.processor.supports(&media.mime_type) {
            return Ok(jobs);
        }
        for mut conversion in self.conversions_for(media) {
            if !self.config.queue_conversions_by_default
                && conversion.scheduling == Scheduling::Queued
            {
                conversion.scheduling = Scheduling::Immediate;
            }
            conversion.validate()?;
            let job = Job {
                name: "media.convert".into(),
                payload: json!({"media_id":media.id,"conversion":conversion}),
            };
            jobs.push((conversion.scheduling, job));
        }
        if responsive {
            jobs.push((
                self.config.responsive_images_scheduling,
                Job {
                    name: "media.responsive".into(),
                    payload: json!({"media_id":media.id}),
                },
            ));
        }
        Ok(jobs)
    }
    pub fn handle_job(&mut self, job: &Job) -> Result<()> {
        if job.name == "media.event" {
            return Ok(self
                .events
                .dispatch(&serde_json::from_value(job.payload.clone())?)?);
        }
        if job.name == "media.source_cleanup" {
            let (local, remote): (Option<PathBuf>, Option<(String, String)>) =
                serde_json::from_value(job.payload.clone())?;
            if let Some(path) = local {
                match std::fs::remove_file(path) {
                    Ok(()) => (),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
                    Err(error) => return Err(error.into()),
                }
            }
            if let Some((disk, path)) = remote {
                self.storage.delete(&disk, &path)?;
            }
            return Ok(());
        }
        if job.name == "media.cleanup" {
            let media: Media = serde_json::from_value(job.payload.clone())?;
            self.file_remover.remove(&media, &mut self.storage)?;
            return self.event("media.deleted", &media);
        }
        if job.name == "media.files_cleanup" {
            let id = job.payload["media_id"]
                .as_i64()
                .ok_or_else(|| Error::Invalid("job requires media_id".into()))?;
            let files: Vec<(String, String)> =
                serde_json::from_value(job.payload["files"].clone())?;
            let storage = &mut self.storage;
            self.database.transaction(&mut |database| {
                let latest: Option<Media> = database
                    .find("media", id)?
                    .map(|row| serde_json::from_value(row["data"].clone()))
                    .transpose()?;
                for (disk, path) in &files {
                    let referenced = latest.as_ref().is_some_and(|media| {
                        (media.disk == *disk && media.original_path == *path)
                            || (media.conversions_disk == *disk
                                && (media
                                    .generated_conversions
                                    .values()
                                    .any(|value| value == path)
                                    || media
                                        .responsive_images
                                        .values()
                                        .flatten()
                                        .any(|image| image.path == *path)))
                    });
                    if !referenced {
                        storage.delete(disk, path).map_err(framework_error)?;
                    }
                }
                Ok(())
            })?;
            return Ok(());
        }
        if job.name == "media.responsive" {
            let id = job.payload["media_id"]
                .as_i64()
                .ok_or_else(|| Error::Invalid("job requires media_id".into()))?;
            return match self.find(id) {
                Ok(_) => self.generate_responsive_images(id, ""),
                Err(Error::NotFound(_)) => Ok(()),
                Err(error) => Err(error),
            };
        }
        if job.name != "media.convert" {
            return Err(Error::Invalid(format!("unknown media job: {}", job.name)));
        }
        let id = job.payload["media_id"]
            .as_i64()
            .ok_or_else(|| Error::Invalid("job requires media_id".into()))?;
        let conversion: Conversion = serde_json::from_value(job.payload["conversion"].clone())?;
        match self.find(id) {
            Ok(_) => self.perform_conversion(id, &conversion),
            Err(Error::NotFound(_)) => Ok(()),
            Err(error) => Err(error),
        }
    }
    /// Execute one at-least-once job. Use a lease longer than the processor timeout.
    pub fn work_next(
        &mut self,
        queue: &mut dyn spatie_laravel_contracts::DurableQueue,
        lease_seconds: u64,
        retry_delay: u64,
        max_attempts: u32,
    ) -> Result<bool> {
        if self.database.in_transaction() {
            return Err(Error::Invalid(
                "workers cannot run inside an application transaction".into(),
            ));
        }
        let now = self.clock.now().as_secs();
        let Some(reserved) = queue.reserve(&self.config.queue_name, now, lease_seconds)? else {
            return Ok(false);
        };
        if let Err(error) = self.handle_job(&reserved.job) {
            let available_at = now
                .checked_add(retry_delay)
                .ok_or_else(|| Error::Invalid("retry deadline overflow".into()))?;
            queue.release(&reserved, available_at, &error.to_string(), max_attempts)?;
            return Err(error);
        }
        queue.acknowledge(&reserved)?;
        Ok(true)
    }
    pub fn work_outbox_next(
        &mut self,
        scheduling: Scheduling,
        lease_seconds: u64,
        retry_delay: u64,
        max_attempts: u32,
        forward: bool,
    ) -> Result<bool> {
        if self.database.in_transaction() {
            return Err(Error::Invalid(
                "workers cannot run inside an application transaction".into(),
            ));
        }
        let queue_name = outbox_name(scheduling, &self.config.queue_name);
        let now = self.clock.now().as_secs();
        let Some(reserved) =
            DatabaseQueue::new(self.database).reserve(&queue_name, now, lease_seconds)?
        else {
            return Ok(false);
        };
        let result = if forward {
            match &mut self.queue {
                Some(queue) => queue
                    .push(&self.config.queue_name, reserved.job.clone())
                    .map_err(Error::from),
                None => Err(Error::Invalid("external queue is not configured".into())),
            }
        } else {
            self.handle_job(&reserved.job)
        };
        let mut queue = DatabaseQueue::new(self.database);
        if let Err(error) = result {
            queue.release(
                &reserved,
                now.saturating_add(retry_delay),
                &error.to_string(),
                max_attempts,
            )?;
            return Err(error);
        }
        queue.acknowledge(&reserved)?;
        Ok(true)
    }
    pub fn dispatch_outbox(&mut self) -> Result<usize> {
        if self.database.in_transaction() || self.dispatching_outbox {
            return Ok(0);
        }
        self.dispatching_outbox = true;
        let result = (|| {
            let mut count = 0;
            while self.work_outbox_next(Scheduling::Immediate, 3600, 0, 10, false)? {
                count += 1;
            }
            if self.queue.is_some() {
                while self.work_outbox_next(Scheduling::Queued, 3600, 0, 10, true)? {
                    count += 1;
                }
            }
            Ok(count)
        })();
        self.dispatching_outbox = false;
        result
    }
    /// Drain after the application's response. Pending jobs survive restarts.
    pub fn run_deferred(&mut self) -> Result<usize> {
        let mut completed = 0;
        while self.work_outbox_next(Scheduling::Deferred, 3600, 0, 10, false)? {
            completed += 1;
        }
        Ok(completed)
    }
    pub fn regenerate(&mut self, id: i64, names: &[&str], only_missing: bool) -> Result<Media> {
        let media = self.find(id)?;
        for conversion in self.conversions_for(&media) {
            if (names.is_empty() || names.contains(&conversion.name.as_str()))
                && (!only_missing || !media.has_generated_conversion(&conversion.name))
            {
                self.perform_conversion(id, &conversion)?;
            }
        }
        self.find(id)
    }
    pub fn perform_conversion(&mut self, id: i64, conversion: &Conversion) -> Result<()> {
        conversion.validate()?;
        let mut media = self.find(id)?;
        if !self.processor.supports(&media.mime_type) {
            return Ok(());
        }
        let mut original = Vec::new();
        self.storage
            .read(&media.disk, &media.original_path)?
            .take(self.config.max_file_size.saturating_add(1))
            .read_to_end(&mut original)?;
        self.validate_size(original.len() as u64)?;
        let mut conversion = conversion.clone();
        if conversion.keep_original_format {
            conversion.format = match media.mime_type.as_str() {
                "image/png" => crate::OutputFormat::Png,
                "image/webp" => crate::OutputFormat::Webp,
                "image/gif" => crate::OutputFormat::Gif,
                "image/avif" => crate::OutputFormat::Avif,
                "image/tiff" => crate::OutputFormat::Tiff,
                "image/bmp" => crate::OutputFormat::Bmp,
                _ => crate::OutputFormat::Jpeg,
            };
        }
        let mut manipulations = media.manipulations.get("*").cloned().unwrap_or_default();
        manipulations.extend(
            media
                .manipulations
                .get(&conversion.name)
                .cloned()
                .unwrap_or_default(),
        );
        manipulations.extend(conversion.manipulations.clone());
        conversion.manipulations = manipulations;
        self.event("media.conversion_will_start", &media)?;
        let mut bytes = self
            .processor
            .convert(&original, &media.mime_type, &conversion)?;
        if conversion.optimize {
            let temporary = tempfile::Builder::new()
                .suffix(&format!(".{}", conversion.format.extension()))
                .tempfile()?;
            std::fs::write(temporary.path(), &bytes)?;
            spatie_image_optimizer::OptimizerChainFactory::with_quality(conversion.quality)?
                .optimize(temporary.path())?;
            bytes = crate::conversion::read_encoded(temporary.path())?;
        }
        let name = self.file_namer.conversion_file_name(
            &media,
            &conversion.name,
            conversion.format.extension(),
        );
        validate_file_name(&name)?;
        let path = format!(
            "{}/{}",
            self.path_generator.conversions_directory(&media),
            name
        );
        validate_path(&path)?;
        let storage = &mut self.storage;
        let now = self.clock.now().as_secs();
        let queue = outbox_name(Scheduling::Immediate, &self.config.queue_name);
        self.database.transaction(&mut |database| {
            let row = database
                .find("media", id)?
                .ok_or_else(|| spatie_laravel_contracts::Error::NotFound(format!("media {id}")))?;
            let mut latest: Media = serde_json::from_value(row["data"].clone())?;
            if latest.original_path != media.original_path
                || latest.disk != media.disk
                || latest.conversions_disk != media.conversions_disk
                || latest.manipulations != media.manipulations
            {
                return Err(spatie_laravel_contracts::Error::Invalid(
                    "media changed during conversion; retry".into(),
                ));
            }
            let mut headers = latest.custom_headers.clone();
            headers.retain(|name, _| name.to_ascii_lowercase().replace('-', "") != "contenttype");
            headers.insert("content-type".into(), conversion.format.mime_type().into());
            storage
                .write_with_headers(
                    &latest.conversions_disk,
                    &path,
                    &mut std::io::Cursor::new(&bytes),
                    &headers,
                )
                .map_err(framework_error)?;
            let previous = latest
                .generated_conversions
                .insert(conversion.name.clone(), path.clone());
            latest.revision = latest.revision.checked_add(1).ok_or_else(|| {
                spatie_laravel_contracts::Error::Invalid("revision overflow".into())
            })?;
            latest.updated_at = now.max(latest.updated_at.saturating_add(1));
            database.update("media", id, &attributes(&latest).map_err(framework_error)?)?;
            let mut outbox = DatabaseQueue::new(database);
            if let Some(previous) = previous && previous != path {
                outbox.push(&queue, Job { name: "media.files_cleanup".into(), payload: json!({"media_id":id,"files":[[latest.conversions_disk,previous]]}) })?;
            }
            outbox.push(&queue, Job { name:"media.event".into(), payload: serde_json::to_value(Event {name:"media.conversion_completed".into(),payload:serde_json::to_value(&latest)?})? })?;
            media = latest;
            Ok(())
        })?;
        if conversion.responsive {
            self.generate_responsive_images(id, &conversion.name)?;
        }
        self.dispatch_outbox()?;
        Ok(())
    }
    pub fn generate_responsive_images(&mut self, id: i64, conversion: &str) -> Result<()> {
        let mut media = self.find(id)?;
        let mut bytes = Vec::new();
        self.stream(&media, conversion)?
            .take(self.config.max_file_size.saturating_add(1))
            .read_to_end(&mut bytes)?;
        self.validate_size(bytes.len() as u64)?;
        let mut mime = file_format::FileFormat::from_bytes(&bytes)
            .media_type()
            .to_owned();
        let mut size = image::ImageReader::new(std::io::Cursor::new(&bytes))
            .with_guessed_format()?
            .into_dimensions();
        if size.is_err() {
            if !self.processor.supports(&mime) {
                return Ok(());
            }
            bytes = self.processor.convert(
                &bytes,
                &mime,
                &Conversion::new("responsive-source")
                    .format(crate::OutputFormat::Jpeg)
                    .non_optimized(),
            )?;
            mime = "image/jpeg".into();
            size = image::ImageReader::new(std::io::Cursor::new(&bytes))
                .with_guessed_format()?
                .into_dimensions();
        }
        let (source_width, source_height) = size?;
        crate::conversion::dimensions(source_width, source_height)?;
        let widths = self
            .width_calculator
            .widths(bytes.len() as u64, source_width, source_height);
        let mut generated = Vec::new();
        let mut outputs = Vec::new();
        for width in widths {
            if width == 0 || width > source_width {
                return Err(Error::Invalid(
                    "responsive width must be within the original width".into(),
                ));
            }
            let conversion_options = Conversion::new("responsive")
                .width(width)
                .format(crate::OutputFormat::Jpeg)
                .non_queued()
                .non_optimized();
            let output = self.processor.convert(&bytes, &mime, &conversion_options)?;
            let (_, height) = image::ImageReader::new(std::io::Cursor::new(&output))
                .with_guessed_format()?
                .into_dimensions()?;
            let path = format!(
                "{}/{}-{}-{}x{}.jpg",
                self.path_generator.responsive_directory(&media),
                if conversion.is_empty() {
                    "original"
                } else {
                    conversion
                },
                media.uuid,
                width,
                height
            );
            validate_path(&path)?;
            let mut temporary = tempfile::tempfile()?;
            temporary.write_all(&output)?;
            outputs.push(temporary);
            generated.push(ResponsiveImage {
                path,
                width,
                height,
            });
        }
        let placeholder = self
            .config
            .tiny_placeholders
            .then(|| self.placeholder.generate(&bytes))
            .transpose()?;
        let storage = &mut self.storage;
        let queue = outbox_name(Scheduling::Immediate, &self.config.queue_name);
        let now = self.clock.now().as_secs();
        self.database.transaction(&mut |database| {
            let row = database
                .find("media", id)?
                .ok_or_else(|| spatie_laravel_contracts::Error::NotFound(format!("media {id}")))?;
            let mut latest: Media = serde_json::from_value(row["data"].clone())?;
            if latest.original_path != media.original_path
                || latest.disk != media.disk
                || latest.conversions_disk != media.conversions_disk
                || latest.manipulations != media.manipulations
                || latest.generated_conversions.get(conversion)
                    != media.generated_conversions.get(conversion)
            {
                return Err(spatie_laravel_contracts::Error::Invalid(
                    "media changed while generating responsive images; retry".into(),
                ));
            }
            let mut headers = latest.custom_headers.clone();
            headers.retain(|name, _| name.to_ascii_lowercase().replace('-', "") != "contenttype");
            headers.insert("content-type".into(), "image/jpeg".into());
            for (image, output) in generated.iter().zip(&mut outputs) {
                output
                    .rewind()
                    .map_err(|error| framework_error(error.into()))?;
                storage
                    .write_with_headers(&latest.conversions_disk, &image.path, output, &headers)
                    .map_err(framework_error)?;
            }
            let old = latest
                .responsive_images
                .insert(conversion.into(), generated.clone());
            if let Some(placeholder) = &placeholder {
                latest
                    .placeholders
                    .insert(conversion.into(), placeholder.clone());
            }
            latest.revision = latest.revision.checked_add(1).ok_or_else(|| {
                spatie_laravel_contracts::Error::Invalid("revision overflow".into())
            })?;
            latest.updated_at = now.max(latest.updated_at.saturating_add(1));
            database.update("media", id, &attributes(&latest).map_err(framework_error)?)?;
            let files: Vec<_> = old
                .into_iter()
                .flatten()
                .filter(|image| !generated.iter().any(|new| new.path == image.path))
                .map(|image| (latest.conversions_disk.clone(), image.path))
                .collect();
            let mut outbox = DatabaseQueue::new(database);
            if !files.is_empty() {
                outbox.push(
                    &queue,
                    Job {
                        name: "media.files_cleanup".into(),
                        payload: json!({"media_id":id,"files":files}),
                    },
                )?;
            }
            outbox.push(
                &queue,
                Job {
                    name: "media.event".into(),
                    payload: serde_json::to_value(Event {
                        name: "media.responsive_images_generated".into(),
                        payload: serde_json::to_value(&latest)?,
                    })?,
                },
            )?;
            media = latest;
            Ok(())
        })?;
        self.dispatch_outbox()?;
        Ok(())
    }
    pub fn srcset(&self, media: &Media, conversion: &str) -> Result<String> {
        media
            .responsive_images
            .get(conversion)
            .into_iter()
            .flatten()
            .map(|image| {
                Ok(format!(
                    "{} {}w",
                    self.url_for(&media.conversions_disk, &image.path, media.updated_at)?,
                    image.width
                ))
            })
            .collect::<Result<Vec<_>>>()
            .map(|entries| entries.join(", "))
    }
    pub fn img(
        &self,
        media: &Media,
        conversion: &str,
        attributes: &[(&str, &str)],
    ) -> Result<String> {
        let src = self.get_url(media, conversion)?;
        let mut html = format!(
            "<img src=\"{}\" alt=\"{}\"",
            escape(&src),
            escape(&media.name)
        );
        let srcset = self.srcset(media, conversion)?;
        if !srcset.is_empty() {
            html.push_str(&format!(" srcset=\"{}\" sizes=\"100vw\"", escape(&srcset)));
        }
        for (name, value) in attributes {
            if name.is_empty()
                || !name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
                || name.to_ascii_lowercase().starts_with("on")
                || matches!(
                    name.to_ascii_lowercase().as_str(),
                    "src" | "srcset" | "alt" | "sizes" | "style"
                )
            {
                return Err(Error::Invalid("unsafe or reserved image attribute".into()));
            }
            html.push_str(&format!(" {name}=\"{}\"", escape(value)));
        }
        html.push('>');
        if let Some(placeholder) = media.placeholders.get(conversion) {
            let valid = [
                "data:image/jpeg;base64,",
                "data:image/png;base64,",
                "data:image/webp;base64,",
            ]
            .iter()
            .any(|prefix| {
                placeholder.strip_prefix(prefix).is_some_and(|data| {
                    data.bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b"+/=".contains(&byte))
                })
            });
            if !valid {
                return Err(Error::Invalid(
                    "placeholder must be a base64 raster data URI".into(),
                ));
            }
            if let Some(image) = media
                .responsive_images
                .get(conversion)
                .and_then(|images| images.first())
            {
                html.insert_str(
                    4,
                    &format!(" width=\"{}\" height=\"{}\"", image.width, image.height),
                );
            }
            Ok(format!(
                "<span data-media-progressive><img data-media-placeholder src=\"{}\" alt=\"\" aria-hidden=\"true\">{html}</span>",
                escape(placeholder)
            ))
        } else {
            Ok(html)
        }
    }
}

pub struct FileAdder<'b, 'a> {
    library: &'b mut MediaLibrary<'a>,
    owner: ModelRef,
    file_name: String,
    input: Input,
    name: Option<String>,
    custom_properties: Value,
    custom_headers: BTreeMap<String, String>,
    manipulations: BTreeMap<String, Vec<crate::Manipulation>>,
    source: Option<PathBuf>,
    disk_source: Option<(String, String)>,
    preserve: bool,
    conversions_disk: Option<String>,
    responsive: bool,
    order: Option<i64>,
}
impl<'b, 'a> FileAdder<'b, 'a> {
    fn new(
        library: &'b mut MediaLibrary<'a>,
        owner: ModelRef,
        file_name: String,
        input: Input,
    ) -> Self {
        Self {
            library,
            owner,
            file_name,
            input,
            name: None,
            custom_properties: json!({}),
            custom_headers: BTreeMap::new(),
            manipulations: BTreeMap::new(),
            source: None,
            disk_source: None,
            preserve: false,
            conversions_disk: None,
            responsive: false,
            order: None,
        }
    }
    pub fn using_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
    pub fn using_file_name(mut self, name: impl Into<String>) -> Self {
        self.file_name = name.into();
        self
    }
    pub fn preserving_original(mut self) -> Self {
        self.preserve = true;
        self
    }
    pub fn with_custom_properties(mut self, properties: Value) -> Self {
        self.custom_properties = properties;
        self
    }
    pub fn add_custom_headers(mut self, headers: BTreeMap<String, String>) -> Self {
        self.custom_headers = headers;
        self
    }
    pub fn with_manipulations(
        mut self,
        name: impl Into<String>,
        manipulations: Vec<crate::Manipulation>,
    ) -> Self {
        self.manipulations.insert(name.into(), manipulations);
        self
    }
    pub fn storing_conversions_on_disk(mut self, disk: impl Into<String>) -> Self {
        self.conversions_disk = Some(disk.into());
        self
    }
    pub fn with_responsive_images(mut self) -> Self {
        self.responsive = true;
        self
    }
    pub fn set_order(mut self, order: i64) -> Self {
        self.order = Some(order);
        self
    }
    pub fn to_media_collection(mut self, collection: &str, disk: Option<&str>) -> Result<Media> {
        let library = self.library;
        validate_file_name(&self.file_name)?;
        library.validate_extension(&self.file_name)?;
        let size = self.input.len()?;
        library.validate_size(size)?;
        if !self.custom_properties.is_object() {
            return Err(Error::Invalid("custom properties must be an object".into()));
        }
        if self.custom_headers.iter().any(|(name, value)| {
            name.is_empty()
                || !name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-:".contains(&byte))
                || value.contains(['\r', '\n', '\0'])
        }) {
            return Err(Error::Invalid("invalid custom remote headers".into()));
        }
        let options = library.collection(&self.owner, collection);
        let mime = self.input.mime()?;
        if !self
            .custom_headers
            .keys()
            .any(|name| name.to_ascii_lowercase().replace('-', "") == "contenttype")
        {
            self.custom_headers
                .insert("content-type".into(), mime.clone());
        }
        let info = FileInfo {
            file_name: &self.file_name,
            mime_type: &mime,
            size,
        };
        if (!options.mime_types.is_empty() && !options.mime_types.contains(&mime))
            || options
                .accepts
                .as_ref()
                .is_some_and(|accepts| !accepts(&info))
        {
            return Err(Error::Rejected(collection.into()));
        }
        let disk = disk
            .map(str::to_owned)
            .or(options.disk.clone())
            .unwrap_or_else(|| library.config.disk.clone());
        let conversions_disk = self
            .conversions_disk
            .or(options.conversions_disk.clone())
            .or(library.config.conversions_disk.clone())
            .unwrap_or_else(|| disk.clone());
        for disk in [&disk, &conversions_disk] {
            if !library.storage.contains_disk(disk) {
                return Err(Error::Disk(disk.clone()));
            }
        }
        let now = library.clock.now().as_secs();
        let mut existing = library.get_media(&self.owner, collection)?;
        let order = match self.order {
            Some(order) => order,
            None => existing
                .iter()
                .map(|media| media.order_column)
                .max()
                .unwrap_or(0)
                .checked_add(1)
                .ok_or_else(|| Error::Invalid("order overflow".into()))?,
        };
        let name = self.name.unwrap_or_else(|| {
            Path::new(&self.file_name)
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        });
        let mut media = Media {
            id: 0,
            revision: 0,
            attributes: Attributes::new(),
            uuid: uuid::Uuid::new_v4(),
            owner: self.owner,
            collection_name: collection.into(),
            name,
            file_name: self.file_name,
            mime_type: mime,
            disk,
            conversions_disk,
            size,
            order_column: order,
            custom_properties: self.custom_properties,
            custom_headers: self.custom_headers,
            manipulations: self.manipulations,
            original_path: String::new(),
            generated_conversions: BTreeMap::new(),
            responsive_images: BTreeMap::new(),
            placeholders: BTreeMap::new(),
            created_at: now,
            updated_at: now,
        };
        let jobs = library.conversion_jobs(&media, self.responsive || options.responsive)?;
        let queue_name = library.config.queue_name.clone();
        let storage = &mut library.storage;
        let generator = &library.path_generator;
        let mut written = false;
        let result = library.database.transaction(&mut |database| {
            existing = database.query("media", &Query { equals: json!({"owner_kind":media.owner.kind,"owner_id":media.owner.id,"collection_name":collection}).as_object().unwrap().clone(), ..Query::default() })?.into_iter().map(|row| serde_json::from_value(row["data"].clone()).map_err(spatie_laravel_contracts::Error::from)).collect::<spatie_laravel_contracts::Result<Vec<Media>>>()?;
            existing.sort_by_key(|media| (media.order_column, media.id));
            if self.order.is_none() { media.order_column = existing.iter().map(|media| media.order_column).max().unwrap_or(0).checked_add(1).ok_or_else(|| spatie_laravel_contracts::Error::Invalid("order overflow".into()))?; }
            media.id = database.insert("media", &attributes(&media).map_err(framework_error)?)?;
            media.original_path = format!("{}/{}", generator.directory(&media), media.file_name);
            validate_path(&media.original_path).map_err(framework_error)?;
            self.input
                .rewind()
                .map_err(|error| framework_error(error.into()))?;
            storage
                .write_with_headers(&media.disk, &media.original_path, &mut self.input, &media.custom_headers)
                .map_err(framework_error)?;
            written = true;
            database.update(
                "media",
                media.id,
                &attributes(&media).map_err(framework_error)?,
            )?;
            DatabaseQueue::new(database).push(&outbox_name(Scheduling::Immediate, &queue_name), Job { name: "media.event".into(), payload: serde_json::to_value(Event { name: "media.added".into(), payload: serde_json::to_value(&media)? })? })?;
            let disk_source = self.disk_source.as_ref().filter(|(disk, path)| {
                *disk != media.disk || *path != media.original_path
            });
            if !self.preserve && (self.source.is_some() || disk_source.is_some()) {
                DatabaseQueue::new(database).push(&outbox_name(Scheduling::Immediate, &queue_name), Job { name: "media.source_cleanup".into(), payload: serde_json::to_value((&self.source, disk_source))? })?;
            }
            for (scheduling, job) in &jobs {
                let mut job = job.clone();
                job.payload["media_id"] = json!(media.id);
                DatabaseQueue::new(database).push(&outbox_name(*scheduling, &queue_name), job)?;
            }
            if let Some(maximum) = options.keep_latest {
                let remove = existing.len().saturating_add(1).saturating_sub(maximum.get());
                for old in existing.iter().take(remove) {
                    DatabaseQueue::new(database).push(&outbox_name(Scheduling::Immediate, &queue_name), Job { name: "media.cleanup".into(), payload: serde_json::to_value(old)? })?;
                    database.delete("media", old.id)?;
                }
            }
            Ok(())
        });
        if let Err(error) = result {
            if written {
                library.storage.delete(&media.disk, &media.original_path)?;
            }
            return Err(error.into());
        }
        library.dispatch_outbox()?;
        match library.find(media.id) {
            Err(Error::NotFound(_)) => Ok(media),
            result => result,
        }
    }
}

fn attributes(media: &Media) -> Result<Attributes> {
    Ok(json!({"owner_kind":media.owner.kind,"owner_id":media.owner.id,"collection_name":media.collection_name,"revision":media.revision,"data":media}).as_object().unwrap().clone())
}
pub(crate) fn outbox_name(scheduling: Scheduling, queue: &str) -> String {
    format!(
        "media.{queue}.{}",
        match scheduling {
            Scheduling::Immediate => "immediate",
            Scheduling::Queued => "queued",
            Scheduling::Deferred => "deferred",
        }
    )
}
fn framework_error(error: Error) -> spatie_laravel_contracts::Error {
    match error {
        Error::Framework(error) => error,
        error => spatie_laravel_contracts::Error::Backend(error.to_string()),
    }
}
fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\'', "&#39;")
}
