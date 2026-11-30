use crate::{
    Collection, Conversion, DefaultFileNamer, DefaultPathGenerator, Download, Downloader, Error,
    ExactFileRemover, FileInfo, FileNamer, FileRemover, HttpDownloader, ImageProcessor, Media,
    MediaRecord, ModelKey, ModelRef, PathGenerator, RasterProcessor, ResponsiveImage, Result,
    Scheduling, UrlGenerator,
    conversion::{
        BlurredPlaceholder, FileSizeOptimizedWidthCalculator, TinyPlaceholderGenerator,
        WidthCalculator,
    },
    input::Input,
    storage::{validate_file_name, validate_path},
};
use laravel::container::Inject;
use laravel::foundation::ServiceProvider;
use laravel::model::{create, update};
use laravel::{db, storage};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Seek, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

#[path = "maintenance.rs"]
mod maintenance;
pub use maintenance::{MaintenanceReport, Selection};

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

pub struct MediaServiceProvider;
impl ServiceProvider for MediaServiceProvider {
    fn config(&self, config: &mut laravel::config::Config, _: &laravel::config::Env) {
        config.set(Config::default());
    }
    fn register(&self, app: &mut laravel::container::Registrar) {
        app.migrations().add(db::migrations!("migrations"));
        app.commands()
            .add::<maintenance::Clear>()
            .add::<maintenance::Regenerate>()
            .add::<maintenance::Clean>();
        app.singleton(|app| async move {
            let mut library = MediaLibrary::new();
            library.config = app.config().section::<Config>().clone();
            Ok(library)
        });
    }
}

/// Register collections and conversions on a real framework model.
pub trait HasMedia: laravel::model::Model {
    fn media_owner(&self) -> Result<ModelRef> {
        ModelRef::from_model(self)
    }
    fn media_collections(&self) -> Vec<Collection> {
        Vec::new()
    }
    fn media_conversions(&self, _media: Option<&Media>) -> Vec<Conversion> {
        Vec::new()
    }
}

#[derive(Clone, laravel::event::Event)]
pub struct MediaEvent {
    pub name: String,
    pub media: Media,
}

/// Jobs use the framework's serialization, database queue, retry policy and worker.
#[derive(laravel::queue::Queueable)]
pub struct MediaJob {
    pub media_id: i64,
    pub conversion: Option<Conversion>,
    pub responsive: bool,
}
#[laravel::queue::job(name = "medialibrary.convert", tries = 3, backoff = 5.seconds())]
impl MediaJob {
    async fn handle(self, library: Inject<MediaLibrary>) -> laravel::Result<()> {
        if MediaRecord::query().find(self.media_id).await?.is_none() {
            return Ok(());
        }
        if let Some(conversion) = self.conversion {
            library
                .perform_conversion(self.media_id, &conversion)
                .await?;
        } else if self.responsive {
            library
                .generate_responsive_images(self.media_id, "")
                .await?;
        }
        Ok(())
    }
}

#[derive(laravel::queue::Queueable)]
struct CleanupMedia {
    media: Media,
}
#[laravel::queue::job(name = "medialibrary.cleanup", tries = 5, backoff = 5.seconds())]
impl CleanupMedia {
    async fn handle(self, library: Inject<MediaLibrary>) -> laravel::Result<()> {
        library.file_remover.remove(&self.media).await?;
        Ok(())
    }
}

type ModelConversions = Arc<dyn Fn(&Media) -> Vec<Conversion> + Send + Sync>;

#[derive(Clone)]
pub struct MediaLibrary {
    pub config: Config,
    collections: BTreeMap<(String, String), Collection>,
    conversions: BTreeMap<String, Vec<Conversion>>,
    model_conversions: BTreeMap<(String, ModelKey), ModelConversions>,
    path_generator: Arc<dyn PathGenerator>,
    file_namer: Arc<dyn FileNamer>,
    file_remover: Arc<dyn FileRemover>,
    url_generator: Option<Arc<dyn UrlGenerator>>,
    processor: Arc<dyn ImageProcessor>,
    downloader: Arc<dyn Downloader>,
    width_calculator: Arc<dyn WidthCalculator>,
    placeholder: Arc<dyn TinyPlaceholderGenerator>,
}
impl Default for MediaLibrary {
    fn default() -> Self {
        Self {
            config: Config::default(),
            collections: BTreeMap::new(),
            conversions: BTreeMap::new(),
            model_conversions: BTreeMap::new(),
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
}
impl MediaLibrary {
    pub fn new() -> Self {
        Self::default()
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
    pub fn register_collection(&mut self, kind: impl Into<String>, collection: Collection) {
        self.collections
            .insert((kind.into(), collection.name.clone()), collection);
    }
    pub fn register_conversion(&mut self, kind: impl Into<String>, conversion: Conversion) {
        self.conversions
            .entry(kind.into())
            .or_default()
            .push(conversion);
    }
    pub fn register_model<M: HasMedia>(&mut self, model: &M) -> Result<()> {
        let owner = model.media_owner()?;
        for collection in model.media_collections() {
            self.register_collection(&owner.kind, collection);
        }
        let model = model.clone();
        self.model_conversions.insert(
            (owner.kind, owner.id),
            Arc::new(move |media| model.media_conversions(Some(media))),
        );
        Ok(())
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
    pub fn add_media<'a>(
        &'a self,
        owner: &ModelRef,
        path: impl AsRef<Path>,
    ) -> Result<FileAdder<'a>> {
        let path = path.as_ref();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| Error::Invalid("file name is not UTF-8".into()))?;
        let mut adder = self.add_media_from_stream(owner, name, std::fs::File::open(path)?)?;
        adder.source = Some(path.to_owned());
        Ok(adder)
    }
    pub fn copy_media<'a>(
        &'a self,
        owner: &ModelRef,
        path: impl AsRef<Path>,
    ) -> Result<FileAdder<'a>> {
        Ok(self.add_media(owner, path)?.preserving_original())
    }
    pub fn add_media_from_bytes<'a>(
        &'a self,
        owner: &ModelRef,
        name: impl Into<String>,
        bytes: impl Into<Vec<u8>>,
    ) -> FileAdder<'a> {
        FileAdder::new(
            self,
            owner.clone(),
            name.into(),
            Input::Bytes(std::io::Cursor::new(bytes.into())),
        )
    }
    pub fn add_media_from_string<'a>(&'a self, owner: &ModelRef, text: &str) -> FileAdder<'a> {
        self.add_media_from_bytes(owner, "text.txt", text.as_bytes())
    }
    pub fn add_media_from_stream<'a>(
        &'a self,
        owner: &ModelRef,
        name: impl Into<String>,
        stream: impl Read,
    ) -> Result<FileAdder<'a>> {
        Ok(FileAdder::new(
            self,
            owner.clone(),
            name.into(),
            Input::spool(stream, self.config.max_file_size)?,
        ))
    }
    pub fn add_media_from_base64<'a>(
        &'a self,
        owner: &ModelRef,
        name: impl Into<String>,
        encoded: &str,
    ) -> Result<FileAdder<'a>> {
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
        self.add_media_from_stream(
            owner,
            name,
            base64::read::DecoderReader::new(
                encoded.as_bytes(),
                &base64::engine::general_purpose::STANDARD,
            ),
        )
    }
    pub async fn add_media_from_url<'a>(
        &'a self,
        owner: &ModelRef,
        url: &str,
    ) -> Result<FileAdder<'a>> {
        let downloader = self.downloader.clone();
        let url = url.to_owned();
        let maximum = self.config.max_file_size;
        let (name, input) = tokio::task::spawn_blocking(move || {
            let (name, reader) = downloader.stream(&url, maximum)?;
            Ok::<_, Error>((name, Input::spool(reader, maximum)?))
        })
        .await
        .map_err(|error| Error::Download(error.to_string()))??;
        Ok(FileAdder::new(self, owner.clone(), name, input))
    }
    pub async fn add_media_from_disk<'a>(
        &'a self,
        owner: &ModelRef,
        disk: &str,
        path: &str,
    ) -> Result<FileAdder<'a>> {
        let bytes = storage::disk(disk)?
            .get_with_limit(path, self.config.max_file_size)
            .await?;
        let mut adder = self.add_media_from_bytes(
            owner,
            path.rsplit('/').next().unwrap_or(path),
            bytes.to_vec(),
        );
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
    pub async fn find(&self, id: i64) -> Result<Media> {
        Ok(MediaRecord::query()
            .find(id)
            .await?
            .ok_or(Error::NotFound(id))?
            .data)
    }
    pub async fn get_media(&self, owner: &ModelRef, collection: &str) -> Result<Vec<Media>> {
        let mut query = MediaRecord::query()
            .filter(MediaRecord::owner_kind.eq(&owner.kind))
            .filter(MediaRecord::owner_id.eq(owner.stored_key()?));
        if collection != "*" {
            query = query.filter(MediaRecord::collection_name.eq(collection));
        }
        let mut media: Vec<_> = query.get().await?.into_iter().map(|row| row.data).collect();
        media.sort_by_key(|media| (media.order_column, media.id));
        Ok(media)
    }
    pub async fn find_as<M: serde::de::DeserializeOwned>(&self, id: i64) -> Result<M> {
        Ok(serde_json::from_value(serde_json::to_value(
            self.find(id).await?,
        )?)?)
    }
    pub async fn save_as<M: Serialize + serde::de::DeserializeOwned>(
        &self,
        model: &mut M,
    ) -> Result<()> {
        let mut media: Media = serde_json::from_value(serde_json::to_value(&*model)?)?;
        self.save(&mut media).await?;
        *model = serde_json::from_value(serde_json::to_value(media)?)?;
        Ok(())
    }
    pub async fn get_media_filtered(
        &self,
        owner: &ModelRef,
        collection: &str,
        filter: impl Fn(&Media) -> bool,
    ) -> Result<Vec<Media>> {
        Ok(self
            .get_media(owner, collection)
            .await?
            .into_iter()
            .filter(filter)
            .collect())
    }
    pub async fn get_first_media(
        &self,
        owner: &ModelRef,
        collection: &str,
    ) -> Result<Option<Media>> {
        Ok(self.get_media(owner, collection).await?.into_iter().next())
    }
    pub async fn get_last_media(
        &self,
        owner: &ModelRef,
        collection: &str,
    ) -> Result<Option<Media>> {
        Ok(self.get_media(owner, collection).await?.pop())
    }
    pub async fn has_media(&self, owner: &ModelRef, collection: &str) -> Result<bool> {
        Ok(!self.get_media(owner, collection).await?.is_empty())
    }
    pub async fn save(&self, media: &mut Media) -> Result<()> {
        db::transaction(async |_| {
            let existing = self.find(media.id).await?;
            if existing.owner != media.owner || existing.collection_name != media.collection_name {
                return Err(Error::Invalid(
                    "use move_media to change the owner or collection".into(),
                )
                .into());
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
                )
                .into());
            }
            let mut next = media.clone();
            next.revision = next
                .revision
                .checked_add(1)
                .ok_or_else(|| Error::Invalid("revision overflow".into()))?;
            next.updated_at = now().max(existing.updated_at.saturating_add(1));
            let changed = MediaRecord::query()
                .filter(MediaRecord::id.eq(media.id))
                .filter(MediaRecord::revision.eq(media.revision))
                .update()
                .revision(next.revision)
                .data(next.clone())
                .await?;
            if changed != 1 {
                return Err(Error::Conflict(media.id).into());
            }
            if existing.manipulations != next.manipulations {
                self.schedule(&next, false).await?;
            }
            Ok(())
        })
        .await?;
        *media = self.find(media.id).await?;
        Ok(())
    }
    async fn event(&self, name: &str, media: &Media) -> Result<()> {
        MediaEvent {
            name: name.into(),
            media: media.clone(),
        }
        .dispatch()
        .await?;
        Ok(())
    }
    pub fn get_path<'a>(&self, media: &'a Media, conversion: &str) -> Result<(&'a str, &'a str)> {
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
    async fn url_for(&self, disk: &str, path: &str, updated_at: u64) -> Result<String> {
        let version = self.config.version_urls.then_some(updated_at);
        if let Some(generator) = &self.url_generator {
            return generator.url(disk, path, version);
        }
        let mut url = storage::disk(disk)?.url(path).await?;
        if let Some(version) = version {
            url.push(if url.contains('?') { '&' } else { '?' });
            url.push_str(&format!("v={version}"));
        }
        Ok(url)
    }
    pub async fn get_url(&self, media: &Media, conversion: &str) -> Result<String> {
        let (disk, path) = self.get_path(media, conversion)?;
        self.url_for(disk, path, media.updated_at).await
    }
    pub async fn get_available_url(&self, media: &Media, conversions: &[&str]) -> Result<String> {
        for conversion in conversions {
            if media.has_generated_conversion(conversion) {
                return self.get_url(media, conversion).await;
            }
        }
        self.get_url(media, "").await
    }
    pub async fn get_temporary_url(
        &self,
        media: &Media,
        conversion: &str,
        expires_at: u64,
    ) -> Result<String> {
        let (disk, path) = self.get_path(media, conversion)?;
        if let Some(generator) = &self.url_generator {
            return generator.temporary_url(disk, path, expires_at);
        }
        let seconds =
            i64::try_from(expires_at).map_err(|_| Error::Invalid("expiry overflow".into()))?;
        let expires = laravel::time::Timestamp::from_second(seconds)
            .map_err(|_| Error::Invalid("expiry overflow".into()))?;
        Ok(storage::disk(disk)?.temporary_url(path, expires).await?)
    }
    pub async fn get_first_media_url(
        &self,
        owner: &ModelRef,
        collection: &str,
        conversion: &str,
    ) -> Result<String> {
        if let Some(media) = self.get_first_media(owner, collection).await? {
            return self.get_url(&media, conversion).await;
        }
        Ok(self
            .collection(owner, collection)
            .fallback_urls
            .get(conversion)
            .cloned()
            .unwrap_or_default())
    }
    pub async fn get_first_media_path(
        &self,
        owner: &ModelRef,
        collection: &str,
        conversion: &str,
    ) -> Result<String> {
        if let Some(media) = self.get_first_media(owner, collection).await? {
            return Ok(self.get_path(&media, conversion)?.1.into());
        }
        Ok(self
            .collection(owner, collection)
            .fallback_paths
            .get(conversion)
            .cloned()
            .unwrap_or_default())
    }
    pub async fn download(&self, media: &Media, conversion: &str) -> Result<Download> {
        let (disk, path) = self.get_path(media, conversion)?;
        let bytes = storage::disk(disk)?
            .get_with_limit(path, self.config.max_file_size)
            .await?
            .to_vec();
        Ok(Download {
            file_name: path.rsplit('/').next().unwrap_or(&media.file_name).into(),
            content_type: file_format::FileFormat::from_bytes(&bytes)
                .media_type()
                .into(),
            bytes,
        })
    }
    pub async fn stream(
        &self,
        media: &Media,
        conversion: &str,
    ) -> Result<laravel::storage::ReadFile> {
        let (disk, path) = self.get_path(media, conversion)?;
        Ok(storage::disk(disk)?.read_stream(path).await?)
    }
    pub fn response(
        &self,
        media: &Media,
        conversion: &str,
        inline: bool,
    ) -> Result<laravel::storage::FileResponse> {
        let (disk, path) = self.get_path(media, conversion)?;
        let disk = storage::disk(disk)?;
        let response = if inline {
            disk.response(path)?
        } else {
            disk.download(path)?
        };
        Ok(if conversion.is_empty() {
            response.content_type(&media.mime_type)
        } else {
            response
        })
    }
    pub fn attachment(&self, media: &Media, conversion: &str) -> Result<laravel::mail::Attachment> {
        let (disk, path) = self.get_path(media, conversion)?;
        let attachment = laravel::mail::Attachment::from_storage_disk(disk, path);
        Ok(if conversion.is_empty() {
            attachment.content_type(&media.mime_type)
        } else {
            attachment
        })
    }
    pub fn add_media_from_upload<'a>(
        &'a self,
        owner: &ModelRef,
        upload: &laravel::http::UploadedFile,
    ) -> Result<FileAdder<'a>> {
        self.add_media_from_stream(
            owner,
            upload.client_name(),
            std::fs::File::open(upload.path())?,
        )
    }
    async fn zip_entries(&self, media: &[Media]) -> Result<Vec<(String, Box<dyn Read + Send>)>> {
        use futures_util::TryStreamExt;
        use tokio::io::AsyncWriteExt;
        let names = crate::archive::names(media, self.file_namer.as_ref())?;
        let mut entries = Vec::new();
        for (name, media) in names.into_iter().zip(media) {
            let mut file = self.stream(media, "").await?;
            let temporary = tempfile::NamedTempFile::new()?;
            let mut writer = tokio::fs::File::from_std(temporary.reopen()?);
            while let Some(chunk) = file.stream.try_next().await? {
                writer.write_all(&chunk).await?;
            }
            writer.flush().await?;
            entries.push((name, Box::new(temporary) as Box<dyn Read + Send>));
        }
        Ok(entries)
    }
    pub async fn download_zip(&self, media: &[Media], output: impl Write) -> Result<()> {
        self.download_zip_with_options(media, output, zip::write::SimpleFileOptions::default())
            .await
    }
    pub async fn download_zip_with_options(
        &self,
        media: &[Media],
        output: impl Write,
        options: zip::write::SimpleFileOptions,
    ) -> Result<()> {
        crate::archive::write(
            self.zip_entries(media)
                .await?
                .into_iter()
                .map(|(name, reader)| (name, Ok(reader))),
            output,
            options,
        )
    }
    pub async fn zip_response(
        &self,
        media: &[Media],
        file_name: &str,
        options: zip::write::SimpleFileOptions,
    ) -> Result<laravel::http::Streamed> {
        validate_file_name(file_name)?;
        let mut reader = crate::archive::stream(self.zip_entries(media).await?, options);
        let encoded = url::form_urlencoded::byte_serialize(file_name.as_bytes())
            .collect::<String>()
            .replace('+', "%20");
        Ok(laravel::http::Streamed::channel(move |sender| async move {
            loop {
                let (returned, bytes) = tokio::task::spawn_blocking(move || {
                    let mut bytes = vec![0; 65536];
                    let size = reader.read(&mut bytes)?;
                    bytes.truncate(size);
                    Ok::<_, std::io::Error>((reader, bytes))
                })
                .await
                .map_err(std::io::Error::other)??;
                reader = returned;
                if bytes.is_empty() {
                    break;
                }
                sender.send(bytes).await?;
            }
            Ok(())
        })
        .content_type("application/zip")
        .with_header(
            "content-disposition",
            format!("attachment; filename*=UTF-8''{encoded}"),
        ))
    }
    pub async fn delete_media(&self, id: i64) -> Result<()> {
        db::transaction(async |_| {
            let media = self.find(id).await?;
            CleanupMedia {
                media: media.clone(),
            }
            .dispatch()
            .on_queue(&self.config.queue_name)
            .await?;
            MediaRecord::query()
                .filter(MediaRecord::id.eq(id))
                .delete()
                .await?;
            self.event("media.deleted", &media).await?;
            Ok(())
        })
        .await?;
        Ok(())
    }
    pub async fn clear_media_collection(&self, owner: &ModelRef, collection: &str) -> Result<()> {
        self.clear_media_collection_except(owner, collection, &[])
            .await
    }
    pub async fn clear_media_collection_except(
        &self,
        owner: &ModelRef,
        collection: &str,
        excluded: &[i64],
    ) -> Result<()> {
        for media in self.get_media(owner, collection).await? {
            if !excluded.contains(&media.id) {
                self.delete_media(media.id).await?;
            }
        }
        Ok(())
    }
    /// Call from the owner's real `Hooks::deleting`, inside the owner's transaction.
    pub async fn delete_owner(&self, owner: &ModelRef, preserve_media: bool) -> Result<()> {
        if !preserve_media {
            self.clear_media_collection(owner, "*").await?;
        }
        Ok(())
    }
    pub async fn set_new_order(&self, owner: &ModelRef, ids: &[i64], start: i64) -> Result<()> {
        let mut seen = BTreeSet::new();
        let mut updates = Vec::new();
        for (offset, id) in ids.iter().enumerate() {
            let mut media = self.find(*id).await?;
            if media.owner != *owner || !seen.insert(*id) {
                return Err(Error::Invalid(
                    "order requires distinct media owned by the model".into(),
                ));
            }
            media.order_column = start
                .checked_add(offset as i64)
                .ok_or_else(|| Error::Invalid("order overflow".into()))?;
            updates.push(media);
        }
        db::transaction(async |_| {
            for media in &mut updates {
                self.save(media).await?;
            }
            Ok(())
        })
        .await?;
        Ok(())
    }
    pub async fn copy_to(
        &self,
        id: i64,
        owner: &ModelRef,
        collection: &str,
        disk: Option<&str>,
    ) -> Result<Media> {
        let media = self.find(id).await?;
        let download = self.download(&media, "").await?;
        let mut adder = self
            .add_media_from_bytes(owner, &media.file_name, download.bytes)
            .using_name(media.name)
            .set_order(media.order_column)
            .with_custom_properties(media.custom_properties);
        adder.manipulations = media.manipulations;
        adder.to_media_collection(collection, disk).await
    }
    pub async fn move_media(
        &self,
        id: i64,
        owner: &ModelRef,
        collection: &str,
        disk: Option<&str>,
    ) -> Result<Media> {
        db::transaction(async |_| {
            let copy = self.copy_to(id, owner, collection, disk).await?;
            self.delete_media(id).await?;
            Ok(copy)
        })
        .await
        .map_err(Into::into)
    }
    pub async fn rename_media(&self, id: i64, name: &str) -> Result<Media> {
        validate_file_name(name)?;
        self.validate_extension(name)?;
        let mut media = self.find(id).await?;
        let previous = media.original_path.clone();
        let directory = previous
            .rsplit_once('/')
            .ok_or_else(|| Error::Invalid("original has no directory".into()))?
            .0;
        let next = format!("{directory}/{}/{name}", uuid::Uuid::new_v4());
        storage::disk(&media.disk)?.copy(&previous, &next).await?;
        media.file_name = name.into();
        media.original_path = next;
        media.revision += 1;
        media.updated_at = now().max(media.updated_at.saturating_add(1));
        let changed = MediaRecord::query()
            .filter(MediaRecord::id.eq(id))
            .filter(MediaRecord::revision.eq(media.revision - 1))
            .update()
            .revision(media.revision)
            .data(media.clone())
            .await?;
        if changed != 1 {
            return Err(Error::Conflict(id));
        }
        let disk = media.disk.clone();
        db::after_commit(move || async move { storage::disk(&disk)?.delete(&previous).await })
            .await?;
        Ok(media)
    }
    fn conversions_for(&self, media: &Media) -> Vec<Conversion> {
        let mut conversions = BTreeMap::new();
        let model_conversions = self
            .model_conversions
            .get(&(media.owner.kind.clone(), media.owner.id.clone()))
            .map(|generate| generate(media))
            .unwrap_or_default();
        for conversion in self
            .conversions
            .get(&media.owner.kind)
            .into_iter()
            .flatten()
            .chain(model_conversions.iter())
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
    async fn schedule(&self, media: &Media, responsive: bool) -> Result<()> {
        for conversion in self.conversions_for(media) {
            conversion.validate()?;
            let scheduling = if !self.config.queue_conversions_by_default
                && conversion.scheduling == Scheduling::Queued
            {
                Scheduling::Immediate
            } else {
                conversion.scheduling
            };
            let job = MediaJob {
                media_id: media.id,
                conversion: Some(conversion),
                responsive: false,
            };
            match scheduling {
                Scheduling::Queued => {
                    job.dispatch().on_queue(&self.config.queue_name).await?;
                }
                Scheduling::Deferred => {
                    return Err(Error::Invalid(
                        "deferred conversions are unsupported; use queued or immediate scheduling"
                            .into(),
                    ));
                }
                Scheduling::Immediate => {
                    let library = self.clone();
                    db::after_commit(move || async move {
                        library
                            .perform_conversion(job.media_id, job.conversion.as_ref().unwrap())
                            .await?;
                        Ok(())
                    })
                    .await?;
                }
            }
        }
        if responsive {
            if self.config.responsive_images_scheduling == Scheduling::Deferred {
                return Err(Error::Invalid("deferred responsive images are unsupported; use queued or immediate scheduling".into()));
            }
            if self.config.responsive_images_scheduling == Scheduling::Queued {
                MediaJob {
                    media_id: media.id,
                    conversion: None,
                    responsive: true,
                }
                .dispatch()
                .on_queue(&self.config.queue_name)
                .await?;
            } else {
                let library = self.clone();
                let id = media.id;
                db::after_commit(move || async move {
                    library.generate_responsive_images(id, "").await?;
                    Ok(())
                })
                .await?;
            }
        }
        Ok(())
    }
    pub async fn regenerate(&self, id: i64, names: &[&str], only_missing: bool) -> Result<Media> {
        let media = self.find(id).await?;
        for conversion in self.conversions_for(&media) {
            if (names.is_empty() || names.contains(&conversion.name.as_str()))
                && (!only_missing || !media.has_generated_conversion(&conversion.name))
            {
                self.perform_conversion(id, &conversion).await?;
            }
        }
        self.find(id).await
    }
    pub async fn perform_conversion(&self, id: i64, conversion: &Conversion) -> Result<()> {
        conversion.validate()?;
        let mut media = self.find(id).await?;
        if !self.processor.supports(&media.mime_type) {
            return Ok(());
        }
        let original = self.download(&media, "").await?.bytes;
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
        self.event("media.conversion_will_start", &media).await?;
        let processor = self.processor.clone();
        let mime = media.mime_type.clone();
        let options = conversion.clone();
        let bytes = tokio::task::spawn_blocking(move || {
            let mut bytes = processor.convert(&original, &mime, &options)?;
            if options.optimize {
                let temporary = tempfile::Builder::new()
                    .suffix(&format!(".{}", options.format.extension()))
                    .tempfile()?;
                std::fs::write(temporary.path(), &bytes)?;
                spatie_image_optimizer::OptimizerChainFactory::with_quality(options.quality)?
                    .optimize(temporary.path())?;
                bytes = crate::conversion::read_encoded(temporary.path())?;
            }
            Ok::<_, Error>(bytes)
        })
        .await
        .map_err(|error| Error::Conversion(error.to_string()))??;
        let name = self.file_namer.conversion_file_name(
            &media,
            &conversion.name,
            conversion.format.extension(),
        );
        validate_file_name(&name)?;
        // Each attempt writes a new key, so a stale worker cannot overwrite a newer conversion.
        let path = format!(
            "{}/{}/{}",
            self.path_generator.conversions_directory(&media),
            uuid::Uuid::new_v4(),
            name
        );
        validate_path(&path)?;
        storage::disk(&media.conversions_disk)?
            .put(&path, bytes)
            .await?;
        media
            .generated_conversions
            .insert(conversion.name.clone(), path);
        let mut next = media.clone();
        next.revision += 1;
        next.updated_at = now().max(media.updated_at.saturating_add(1));
        let changed = MediaRecord::query()
            .filter(MediaRecord::id.eq(id))
            .filter(MediaRecord::revision.eq(media.revision))
            .update()
            .revision(next.revision)
            .data(next.clone())
            .await?;
        if changed != 1 {
            return Err(Error::Conflict(id));
        }
        self.event("media.conversion_completed", &next).await?;
        if conversion.responsive {
            self.generate_responsive_images(id, &conversion.name)
                .await?;
        }
        Ok(())
    }
    pub async fn generate_responsive_images(&self, id: i64, conversion: &str) -> Result<()> {
        let mut media = self.find(id).await?;
        let download = self.download(&media, conversion).await?;
        let bytes = download.bytes;
        let (width, height) = image::ImageReader::new(std::io::Cursor::new(&bytes))
            .with_guessed_format()?
            .into_dimensions()?;
        crate::conversion::dimensions(width, height)?;
        let mut generated = Vec::new();
        for target in self
            .width_calculator
            .widths(bytes.len() as u64, width, height)
        {
            if target == 0 || target > width {
                return Err(Error::Invalid(
                    "responsive width must be within the original width".into(),
                ));
            }
            let options = Conversion::new("responsive")
                .width(target)
                .format(crate::OutputFormat::Jpeg)
                .non_queued()
                .non_optimized();
            let output = self
                .processor
                .convert(&bytes, &download.content_type, &options)?;
            let (_, height) = image::ImageReader::new(std::io::Cursor::new(&output))
                .with_guessed_format()?
                .into_dimensions()?;
            let path = format!(
                "{}/{}-{target}x{height}.jpg",
                self.path_generator.responsive_directory(&media),
                uuid::Uuid::new_v4()
            );
            validate_path(&path)?;
            storage::disk(&media.conversions_disk)?
                .put(&path, output)
                .await?;
            generated.push(ResponsiveImage {
                path,
                width: target,
                height,
            });
        }
        media.responsive_images.insert(conversion.into(), generated);
        if self.config.tiny_placeholders {
            media
                .placeholders
                .insert(conversion.into(), self.placeholder.generate(&bytes)?);
        }
        let revision = media.revision;
        media.revision += 1;
        media.updated_at = now().max(media.updated_at.saturating_add(1));
        let changed = MediaRecord::query()
            .filter(MediaRecord::id.eq(id))
            .filter(MediaRecord::revision.eq(revision))
            .update()
            .revision(media.revision)
            .data(media.clone())
            .await?;
        if changed != 1 {
            return Err(Error::Conflict(id));
        }
        self.event("media.responsive_images_generated", &media)
            .await
    }
    pub async fn srcset(&self, media: &Media, conversion: &str) -> Result<String> {
        let mut entries = Vec::new();
        for image in media
            .responsive_images
            .get(conversion)
            .into_iter()
            .flatten()
        {
            entries.push(format!(
                "{} {}w",
                self.url_for(&media.conversions_disk, &image.path, media.updated_at)
                    .await?,
                image.width
            ));
        }
        Ok(entries.join(", "))
    }
    pub async fn img(
        &self,
        media: &Media,
        conversion: &str,
        attributes: &[(&str, &str)],
    ) -> Result<String> {
        let mut html = format!(
            "<img src=\"{}\" alt=\"{}\"",
            escape(&self.get_url(media, conversion).await?),
            escape(&media.name)
        );
        let srcset = self.srcset(media, conversion).await?;
        if !srcset.is_empty() {
            html.push_str(&format!(" srcset=\"{}\" sizes=\"100vw\"", escape(&srcset)));
        }
        for (name, value) in attributes {
            if name.is_empty()
                || !name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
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

pub struct FileAdder<'a> {
    library: &'a MediaLibrary,
    owner: ModelRef,
    file_name: String,
    input: Input,
    name: Option<String>,
    custom_properties: Value,
    manipulations: BTreeMap<String, Vec<crate::Manipulation>>,
    source: Option<PathBuf>,
    disk_source: Option<(String, String)>,
    preserve: bool,
    conversions_disk: Option<String>,
    responsive: bool,
    order: Option<i64>,
}
impl<'a> FileAdder<'a> {
    fn new(library: &'a MediaLibrary, owner: ModelRef, file_name: String, input: Input) -> Self {
        Self {
            library,
            owner,
            file_name,
            input,
            name: None,
            custom_properties: json!({}),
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
    pub async fn to_media_collection(
        mut self,
        collection: &str,
        disk: Option<&str>,
    ) -> Result<Media> {
        let library = self.library;
        validate_file_name(&self.file_name)?;
        library.validate_extension(&self.file_name)?;
        let size = self.input.len()?;
        library.validate_size(size)?;
        if !self.custom_properties.is_object() {
            return Err(Error::Invalid("custom properties must be an object".into()));
        }
        let options = library.collection(&self.owner, collection);
        let mime = self.input.mime()?;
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
        storage::disk(&disk)?;
        storage::disk(&conversions_disk)?;
        self.input.rewind()?;
        let timestamp = now();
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
            attributes: Default::default(),
            uuid: uuid::Uuid::new_v4(),
            owner: self.owner,
            collection_name: collection.into(),
            name,
            file_name: self.file_name,
            mime_type: mime,
            disk,
            conversions_disk,
            size,
            order_column: self.order.unwrap_or(0),
            custom_properties: self.custom_properties,
            manipulations: self.manipulations,
            original_path: String::new(),
            generated_conversions: BTreeMap::new(),
            responsive_images: BTreeMap::new(),
            placeholders: BTreeMap::new(),
            created_at: timestamp,
            updated_at: timestamp,
        };
        let result = db::transaction(async |_| {
            let existing = library.get_media(&media.owner, collection).await?;
            if self.order.is_none() {
                media.order_column = existing
                    .iter()
                    .map(|media| media.order_column)
                    .max()
                    .unwrap_or(0)
                    .checked_add(1)
                    .ok_or_else(|| Error::Invalid("order overflow".into()))?;
            }
            let mut row = create!(MediaRecord {
                owner_kind: media.owner.kind.clone(),
                owner_id: media.owner.stored_key()?,
                collection_name: collection,
                revision: 0,
                data: media.clone()
            })
            .await?;
            media.id = row.id;
            // UUID keys don't depend on a rolled-back sequence value being reused.
            media.original_path = format!(
                "{}/{}/{}",
                library.path_generator.directory(&media),
                media.uuid,
                media.file_name
            );
            validate_path(&media.original_path)?;
            let disk = storage::disk(&media.disk)?;
            match &mut self.input {
                Input::Bytes(bytes) => {
                    disk.put(&media.original_path, bytes.get_ref().clone())
                        .await?
                }
                Input::Spool(file) => {
                    disk.write_stream(
                        &media.original_path,
                        tokio_util::io::ReaderStream::new(tokio::fs::File::from_std(
                            file.reopen()?,
                        )),
                    )
                    .await?
                }
            }
            update!(row {
                data: media.clone()
            })
            .await?;
            library
                .schedule(&media, self.responsive || options.responsive)
                .await?;
            if let Some(maximum) = options.keep_latest {
                let remove = existing
                    .len()
                    .saturating_add(1)
                    .saturating_sub(maximum.get());
                for old in existing.iter().take(remove) {
                    library.delete_media(old.id).await?;
                }
            }
            library.event("media.added", &media).await?;
            if !self.preserve {
                let source = self.source.clone();
                let remote = self.disk_source.clone();
                db::after_commit(move || async move {
                    if let Some(path) = source {
                        tokio::fs::remove_file(path).await?;
                    }
                    if let Some((disk, path)) = remote {
                        storage::disk(&disk)?.delete(&path).await?;
                    }
                    Ok(())
                })
                .await?;
            }
            Ok(())
        })
        .await;
        if let Err(error) = result {
            // AfterCommitError means the row is durable; never delete its original.
            if !media.original_path.is_empty()
                && MediaRecord::query().find(media.id).await?.is_none()
            {
                storage::disk(&media.disk)?
                    .delete(&media.original_path)
                    .await?;
            }
            return Err(error.into());
        }
        library.find(media.id).await
    }
}

fn now() -> u64 {
    laravel::now().timestamp().as_second().max(0) as u64
}
fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\'', "&#39;")
}
