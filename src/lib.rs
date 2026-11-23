//! Associate files with models using explicit repositories and replaceable adapters.
#![doc = include_str!("../README.md")]

mod archive;
mod collection;
mod conversion;
mod generators;
mod input;
mod library;
mod media;
mod native;
mod observer;
mod storage;

pub use collection::{Collection, FileInfo};
pub use conversion::{
    BlurredPlaceholder, Border, Conversion, FileSizeOptimizedWidthCalculator, Fit, ImageProcessor,
    Manipulation, OutputFormat, Overlay, Position, RasterProcessor, Scheduling,
    TinyPlaceholderGenerator, Unit, WidthCalculator,
};
pub use generators::{GeneratingProcessor, GeneratorKind, ImageGenerator, NativeImageGenerator};
pub use library::{
    Config, FileAdder, HasMedia, Maintenance, MaintenanceReport, MediaLibrary, MediaMigration,
    MediaServiceProvider, Selection, WorkerOptions, register_commands,
};
pub use media::{Download, Media, ResponsiveImage};
pub use native::NativeProcessor;
pub use observer::MediaObserver;
pub use spatie_laravel_contracts::database::{ModelKey, ModelRef};
pub use storage::{
    DefaultFileNamer, DefaultPathGenerator, Downloader, ExactFileRemover, FileNamer, FileRemover,
    HttpDownloader, PathGenerator, Storage, UrlGenerator,
};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Framework(#[from] spatie_laravel_contracts::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Image(#[from] image::ImageError),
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
    #[error("disk is not registered: {0}")]
    Disk(String),
    #[error("file is {actual} bytes; maximum is {maximum}")]
    TooBig { actual: u64, maximum: u64 },
    #[error("collection rejected the file: {0}")]
    Rejected(String),
    #[error("conversion is not generated: {0}")]
    Conversion(String),
    #[error("download failed: {0}")]
    Download(String),
}
