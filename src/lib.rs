//! Associate files with Laravel models, storage disks, events and queued jobs.
#![doc = include_str!("../README.md")]

mod archive;
mod collection;
mod config;
mod conversion;
mod events;
mod generators;
mod input;
mod jobs;
mod library;
mod media;
mod native;
mod repository;
mod storage;
pub mod uploads;

pub use collection::{Collection, FileInfo};
pub use config::Config;
pub use conversion::{
    BlurredPlaceholder, Border, Conversion, FileSizeOptimizedWidthCalculator, Fit, ImageProcessor,
    Manipulation, OutputFormat, Overlay, Position, RasterProcessor, Scheduling,
    TinyPlaceholderGenerator, Unit, WidthCalculator,
};
pub use events::{CollectionCleared, ConversionCompleted, ConversionWillStart, MediaEvent};
pub use generators::{GeneratingProcessor, GeneratorKind, ImageGenerator, NativeImageGenerator};
pub use jobs::MediaJob;
pub use library::{
    FileAdder, HasMedia, MaintenanceReport, MediaLibrary, Selection, service_provider,
};
pub use media::{Download, Media, MediaRecord, ModelKey, ModelRef, ResponsiveImage};
pub use native::NativeProcessor;
pub use repository::MediaModel;
pub use storage::{
    DefaultFileNamer, DefaultPathGenerator, Downloader, ExactFileRemover, FileNamer, FileRemover,
    HttpDownloader, PathGenerator, UrlGenerator,
};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("framework: {0}")]
    Framework(Box<dyn std::error::Error + Send + Sync>),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Image(#[from] image::ImageError),
    #[error(transparent)]
    ImageProcessing(#[from] spatie_image::Error),
    #[error(transparent)]
    Base64(#[from] base64::DecodeError),
    #[error(transparent)]
    Zip(#[from] zip::result::ZipError),
    #[error(transparent)]
    Optimization(#[from] spatie_image_optimizer::Error),
    #[error("invalid media input: {0}")]
    Invalid(String),
    #[error("media {0} does not exist")]
    NotFound(i64),
    #[error("media {0} changed concurrently; reload before retrying")]
    Conflict(i64),
    #[error("file is {actual} bytes; maximum is {maximum}")]
    TooBig { actual: u64, maximum: u64 },
    #[error("collection rejected the file: {0}")]
    Rejected(String),
    #[error("conversion is not generated: {0}")]
    Conversion(String),
    #[error("download failed: {0}")]
    Download(String),
}

impl From<laravel::Error> for Error {
    fn from(error: laravel::Error) -> Self {
        if let Some(Self::Conflict(id)) = error.downcast_ref::<Self>() {
            return Self::Conflict(*id);
        }
        if let Some(Self::Rejected(message)) = error.downcast_ref::<Self>() {
            return Self::Rejected(message.clone());
        }
        Self::Framework(error.into())
    }
}
