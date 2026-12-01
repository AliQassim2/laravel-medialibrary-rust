use crate::{
    Collection, Config, Conversion, DefaultFileNamer, DefaultPathGenerator, Download, Downloader,
    Error, ExactFileRemover, FileInfo, FileNamer, FileRemover, HttpDownloader, ImageProcessor,
    Media, MediaEvent, MediaRecord, ModelKey, ModelRef, PathGenerator, RasterProcessor,
    ResponsiveImage, Result, Scheduling, UrlGenerator,
    conversion::{
        BlurredPlaceholder, FileSizeOptimizedWidthCalculator, TinyPlaceholderGenerator,
        WidthCalculator,
    },
    input::Input,
    jobs::CleanupMedia,
    repository::{MediaModel, ModelRepository, Repository},
    storage::{validate_file_name, validate_path},
};
use laravel::container::Inject;
use laravel::foundation::ServiceProvider;
use laravel::{db, storage};
use serde::Serialize;
use serde_json::{Value, json};
use spatie_package_tools::Package;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Seek, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

mod conversions;
mod file_adder;
mod ingestion;
mod maintenance;
mod output;
mod records;
pub use maintenance::{MaintenanceReport, Selection};

/// Register media defaults, embedded migrations, maintenance commands and the library.
pub fn service_provider() -> impl ServiceProvider {
    Package::new("media-library")
        .config(|config, env| {
            config.set(Config::from_env(env));
        })
        .migrations(db::migrations!("migrations"))
        .command::<maintenance::Clear>()
        .command::<maintenance::Regenerate>()
        .command::<maintenance::Clean>()
        .register(|app| {
            app.singleton(|app| async move { Ok(MediaLibrary::from_config(app.config())) });
        })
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

type ModelConversions = Arc<dyn Fn(&Media) -> Vec<Conversion> + Send + Sync>;

#[derive(Clone)]
pub struct MediaLibrary {
    pub config: Config,
    repository: Arc<dyn Repository>,
    pub(crate) conversion_job: Option<crate::jobs::ConversionJobFactory>,
    pub(crate) responsive_job: Option<crate::jobs::ResponsiveJobFactory>,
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
            repository: Arc::new(ModelRepository::<MediaRecord>(std::marker::PhantomData)),
            conversion_job: None,
            responsive_job: None,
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
    /// Construct from the final application section, including provider environment defaults.
    pub fn from_config(config: &laravel::config::Config) -> Self {
        Self {
            config: config.section::<Config>().clone(),
            ..Self::default()
        }
    }
    /// Bind before resolving jobs; register the configured library in application services too.
    pub fn use_media_model<M: MediaModel>(&mut self) -> Result<()> {
        if M::META.connection.is_some() {
            return Err(Error::Invalid(
                "media models must use the default transaction connection".into(),
            ));
        }
        self.repository = Arc::new(ModelRepository::<M>(std::marker::PhantomData));
        Ok(())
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
    pub(crate) async fn remove_files(&self, media: &Media) -> Result<()> {
        self.file_remover.remove(media).await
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
    async fn event(&self, name: &str, media: &Media) -> Result<()> {
        MediaEvent {
            name: name.into(),
            media: media.clone(),
        }
        .dispatch()
        .await?;
        Ok(())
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
    uuid: Option<uuid::Uuid>,
}

fn now() -> u64 {
    laravel::now().timestamp().as_second().max(0) as u64
}
