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

#[cfg(doctest)]
mod guide {
    #[doc = include_str!("../docs/introduction.md")]
    mod introduction {}
    #[doc = include_str!("../docs/installation-setup.md")]
    mod installation {}
    #[doc = include_str!("../docs/basic-usage/preparing-your-model.md")]
    mod models {}
    #[doc = include_str!("../docs/basic-usage/associating-files.md")]
    mod adding {}
    #[doc = include_str!("../docs/basic-usage/retrieving-media.md")]
    mod retrieving {}
    #[doc = include_str!("../docs/working-with-media-collections/defining-media-collections.md")]
    mod collections {}
    #[doc = include_str!("../docs/converting-images/defining-conversions.md")]
    mod conversions {}
    #[doc = include_str!("../docs/converting-images/optimizing-converted-images.md")]
    mod optimizing {}
    #[doc = include_str!("../docs/converting-other-file-types/using-image-generators.md")]
    mod generators {}
    #[doc = include_str!("../docs/downloading-media/downloading-multiple-files.md")]
    mod downloads {}
    #[doc = include_str!("../docs/responsive-images/getting-started-with-responsive-images.md")]
    mod responsive {}
    #[doc = include_str!("../docs/responsive-images/using-your-own-width-calculator.md")]
    mod widths {}
    #[doc = include_str!("../docs/advanced-usage/using-custom-properties.md")]
    mod properties {}
    #[doc = include_str!("../docs/advanced-usage/using-a-custom-directory-structure.md")]
    mod paths {}
    #[doc = include_str!("../docs/advanced-usage/generating-custom-urls.md")]
    mod urls {}
    #[doc = include_str!("../docs/advanced-usage/using-a-custom-file-removal-strategy.md")]
    mod removal {}
    #[doc = include_str!("../docs/advanced-usage/attaching-media-in-mails.md")]
    mod mail {}
    #[doc = include_str!("../docs/advanced-usage/consuming-events.md")]
    mod events {}
    #[doc = include_str!("../docs/advanced-usage/moving-media.md")]
    mod moving {}
    #[doc = include_str!("../docs/advanced-usage/naming-files.md")]
    mod names {}
    #[doc = include_str!("../docs/advanced-usage/ordering-media.md")]
    mod ordering {}
    #[doc = include_str!("../docs/advanced-usage/outputting-media.md")]
    mod output {}
    #[doc = include_str!("../docs/advanced-usage/rendering-media.md")]
    mod rendering {}
    #[doc = include_str!("../docs/advanced-usage/storing-media-specific-manipulations.md")]
    mod manipulations {}
    #[doc = include_str!("../docs/advanced-usage/using-a-custom-media-downloader.md")]
    mod downloader {}
    #[doc = include_str!("../docs/advanced-usage/using-your-own-model.md")]
    mod custom_model {}
    #[doc = include_str!("../docs/advanced-usage/working-with-multiple-filesystems.md")]
    mod filesystems {}
    #[doc = include_str!("../docs/api/adding-files.md")]
    mod adding_api {}
    #[doc = include_str!("../docs/api/defining-conversions.md")]
    mod conversions_api {}
    #[doc = include_str!("../docs/converting-images/retrieving-converted-images.md")]
    mod converted_images {}
    #[doc = include_str!("../docs/converting-other-file-types/creating-a-custom-image-generator.md")]
    mod custom_generator {}
    #[doc = include_str!("../docs/downloading-media/downloading-a-single-file.md")]
    mod single_download {}
    #[doc = include_str!("../docs/responsive-images/customizing-the-rendered-html.md")]
    mod custom_html {}
    #[doc = include_str!("../docs/working-with-media-collections/simple-media-collections.md")]
    mod simple_collections {}
}
