use clap::Parser;
use serde::Deserialize;
use spatie_laravel_contracts::{Disk, database::Database};
use spatie_laravel_standin::{
    adapters::LocalEvents,
    cloud::{AmazonS3Builder, CloudDisk, GoogleCloudStorageBuilder, MicrosoftAzureBuilder},
    database::SqliteDatabase,
    filesystem::{LocalDisk, SystemClock},
};
use spatie_medialibrary::*;
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Parser)]
#[command(about = "Media maintenance and durable conversion worker")]
struct Cli {
    #[arg(long)]
    config: PathBuf,
    #[command(subcommand)]
    command: Maintenance,
}
#[derive(Deserialize)]
struct Application {
    database: PathBuf,
    disks: BTreeMap<String, DiskConfig>,
    #[serde(default)]
    media: Config,
    #[serde(default)]
    conversions: BTreeMap<String, Vec<Conversion>>,
    #[serde(default)]
    collections: BTreeMap<String, Vec<Collection>>,
    #[serde(default)]
    owner_tables: BTreeMap<String, String>,
    #[serde(default)]
    owner_key_columns: BTreeMap<String, String>,
    #[serde(default)]
    production: bool,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum DiskConfig {
    Local {
        root: PathBuf,
        public_url: Option<String>,
    },
    S3 {
        s3_bucket: String,
        public_url: Option<String>,
    },
    Azure {
        azure_container: String,
        public_url: Option<String>,
    },
    Google {
        gcp_bucket: String,
        public_url: Option<String>,
    },
}
fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    let application: Application = serde_json::from_reader(std::fs::File::open(cli.config)?)?;
    let mut database = SqliteDatabase::open(&application.database)?;
    database.migrate(&[&MediaMigration])?;
    let owners = SqliteDatabase::open(&application.database)?;
    let mut disks = application
        .disks
        .into_iter()
        .map(|(name, config)| {
            let disk: Box<dyn Disk> = match config {
                DiskConfig::Local { root, public_url } => {
                    Box::new(LocalDisk::new(root, public_url)?)
                }
                DiskConfig::S3 {
                    s3_bucket,
                    public_url,
                } => Box::new(CloudDisk::signed(
                    AmazonS3Builder::from_env()
                        .with_bucket_name(s3_bucket)
                        .build()
                        .map_err(|error| Error::Invalid(error.to_string()))?,
                    public_url,
                )?),
                DiskConfig::Azure {
                    azure_container,
                    public_url,
                } => Box::new(CloudDisk::signed(
                    MicrosoftAzureBuilder::from_env()
                        .with_container_name(azure_container)
                        .build()
                        .map_err(|error| Error::Invalid(error.to_string()))?,
                    public_url,
                )?),
                DiskConfig::Google {
                    gcp_bucket,
                    public_url,
                } => Box::new(CloudDisk::signed(
                    GoogleCloudStorageBuilder::from_env()
                        .with_bucket_name(gcp_bucket)
                        .build()
                        .map_err(|error| Error::Invalid(error.to_string()))?,
                    public_url,
                )?),
            };
            Ok((name, disk))
        })
        .collect::<Result<BTreeMap<_, _>>>()?;
    let mut storage = Storage::new();
    for (name, disk) in &mut disks {
        storage.add(name, disk.as_mut());
    }
    let events = LocalEvents::default();
    let mut library = MediaLibrary::new(&mut database, &events, &SystemClock, storage);
    library.config = application.media;
    library.image_processor(
        GeneratingProcessor::new()
            .with_generator(NativeImageGenerator::new(GeneratorKind::Pdf))
            .with_generator(NativeImageGenerator::new(GeneratorKind::Svg))
            .with_generator(NativeImageGenerator::new(GeneratorKind::Video))
            .with_generator(NativeImageGenerator::new(GeneratorKind::Avif)),
    );
    for (kind, conversions) in application.conversions {
        for conversion in conversions {
            library.register_conversion(&kind, conversion);
        }
    }
    for (kind, collections) in application.collections {
        for collection in collections {
            library.register_collection(&kind, collection);
        }
    }
    if let Maintenance::Work(options) = cli.command {
        let shutdown = Arc::new(AtomicBool::new(false));
        let signal = shutdown.clone();
        ctrlc::set_handler(move || signal.store(true, Ordering::Relaxed))?;
        let completed =
            library.run_worker(&options, &shutdown, &mut |error| eprintln!("{error}"))?;
        println!("{completed} jobs completed");
    } else {
        let report = library.maintenance(&cli.command, application.production, &mut |owner| {
            let table = application.owner_tables.get(&owner.kind).ok_or_else(|| {
                Error::Invalid(format!(
                    "configure owner_tables for {} before orphan removal",
                    owner.kind
                ))
            })?;
            match &owner.id {
                ModelKey::Integer(id) => Ok(owners.find(table, *id)?.is_some()),
                ModelKey::String(id) => {
                    let column =
                        application
                            .owner_key_columns
                            .get(&owner.kind)
                            .ok_or_else(|| {
                                Error::Invalid(format!(
                                    "configure owner_key_columns for {}",
                                    owner.kind
                                ))
                            })?;
                    Ok(!owners
                        .query(
                            table,
                            &spatie_laravel_contracts::database::Query {
                                equals: [(column.clone(), serde_json::json!(id))]
                                    .into_iter()
                                    .collect(),
                                limit: Some(1),
                                ..Default::default()
                            },
                        )?
                        .is_empty())
                }
            }
        })?;
        println!("{}", serde_json::to_string_pretty(&report)?);
        if !report.errors.is_empty() {
            std::process::exit(1);
        }
    }
    Ok(())
}
