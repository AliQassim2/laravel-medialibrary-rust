use super::*;
use clap::{Args, Subcommand};
use spatie_laravel_contracts::{Command, CommandOutput};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Default, Args)]
pub struct Selection {
    pub model_type: Option<String>,
    pub collection_name: Option<String>,
    #[arg(long, value_delimiter = ',')]
    pub ids: Vec<i64>,
    #[arg(long)]
    pub starting_from_id: Option<i64>,
    #[arg(short = 'X', long)]
    pub exclude_starting_id: bool,
}
impl Selection {
    fn matches(&self, media: &Media) -> bool {
        self.model_type
            .as_ref()
            .is_none_or(|kind| *kind == media.owner.kind)
            && self
                .collection_name
                .as_ref()
                .is_none_or(|collection| *collection == media.collection_name)
            && (self.ids.is_empty() || self.ids.contains(&media.id))
            && self.starting_from_id.is_none_or(|id| {
                if self.exclude_starting_id {
                    media.id > id
                } else {
                    media.id >= id
                }
            })
    }
}
#[derive(Debug, Clone, Args)]
pub struct WorkerOptions {
    #[arg(long, default_value_t = 250)]
    pub sleep_ms: u64,
    #[arg(long, default_value_t = 3600)]
    pub lease_seconds: u64,
    #[arg(long, default_value_t = 30)]
    pub retry_delay: u64,
    #[arg(long, default_value_t = 3)]
    pub tries: u32,
    #[arg(long)]
    pub once: bool,
    #[arg(long)]
    pub stop_when_empty: bool,
    #[arg(long)]
    pub max_jobs: Option<u64>,
    #[arg(long)]
    pub max_time: Option<u64>,
}
impl Default for WorkerOptions {
    fn default() -> Self {
        Self {
            sleep_ms: 250,
            lease_seconds: 3600,
            retry_delay: 30,
            tries: 3,
            once: false,
            stop_when_empty: false,
            max_jobs: None,
            max_time: None,
        }
    }
}
#[derive(Debug, Clone, Subcommand)]
pub enum Maintenance {
    #[command(name = "media-library:clear", alias = "clear")]
    Clear {
        #[command(flatten)]
        selection: Selection,
        #[arg(long)]
        force: bool,
    },
    #[command(name = "media-library:regenerate", alias = "regenerate")]
    Regenerate {
        #[command(flatten)]
        selection: Selection,
        #[arg(long, value_delimiter = ',')]
        only: Vec<String>,
        #[arg(long)]
        only_missing: bool,
        #[arg(long)]
        with_responsive_images: bool,
        #[arg(long)]
        queue_all: bool,
        #[arg(long)]
        force: bool,
    },
    #[command(name = "media-library:clean", alias = "clean")]
    Clean {
        #[command(flatten)]
        selection: Selection,
        disk: Option<String>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        delete_orphaned: bool,
        #[arg(long)]
        skip_conversions: bool,
        #[arg(long)]
        rate_limit: Option<u32>,
        #[arg(long)]
        force: bool,
        /// Sweep unreferenced files only inside an explicitly package-owned prefix.
        #[arg(long)]
        exclusive_prefix: Option<String>,
    },
    #[command(name = "media-library:work", alias = "work")]
    Work(WorkerOptions),
}
#[derive(Debug, Default, Serialize)]
pub struct MaintenanceReport {
    pub processed: u64,
    pub files: Vec<(String, String)>,
    pub errors: Vec<(i64, String)>,
}
impl MediaLibrary<'_> {
    /// The caller supplies the owner lookup, including morph aliases and soft deletes.
    pub fn maintenance(
        &mut self,
        operation: &Maintenance,
        production: bool,
        owner_exists: &mut dyn FnMut(&ModelRef) -> Result<bool>,
    ) -> Result<MaintenanceReport> {
        let (selection, force) = match operation {
            Maintenance::Clear { selection, force }
            | Maintenance::Clean {
                selection, force, ..
            }
            | Maintenance::Regenerate {
                selection, force, ..
            } => (selection, *force),
            Maintenance::Work(_) => {
                return Err(Error::Invalid(
                    "use run_worker for long-running commands".into(),
                ));
            }
        };
        if production && !force {
            return Err(Error::Invalid(
                "production maintenance requires --force".into(),
            ));
        }
        if matches!(
            operation,
            Maintenance::Clean {
                rate_limit: Some(0),
                ..
            }
        ) {
            return Err(Error::Invalid("rate limit must be positive".into()));
        }
        let mut report = MaintenanceReport::default();
        let mut after_id = None;
        loop {
            let rows = self.database.query(
                "media",
                &Query {
                    limit: Some(128),
                    after_id,
                    ..Query::default()
                },
            )?;
            if rows.is_empty() {
                break;
            }
            after_id = rows.last().unwrap()["id"].as_i64();
            for row in rows {
                let mut media: Media = serde_json::from_value(row["data"].clone())?;
                if !selection.matches(&media) {
                    continue;
                }
                match operation {
                    Maintenance::Clear { .. } => {
                        self.delete_media(media.id)?;
                    }
                    Maintenance::Regenerate {
                        only,
                        only_missing,
                        with_responsive_images,
                        queue_all,
                        ..
                    } => {
                        let result = (|| {
                            for mut conversion in self.conversions_for(&media) {
                                if !only.is_empty() && !only.contains(&conversion.name) {
                                    continue;
                                }
                                if *only_missing && media.has_generated_conversion(&conversion.name)
                                {
                                    continue;
                                }
                                conversion.responsive |= *with_responsive_images;
                                if *queue_all {
                                    let queue =
                                        outbox_name(Scheduling::Queued, &self.config.queue_name);
                                    DatabaseQueue::new(self.database).push(&queue,Job{name:"media.convert".into(),payload:json!({"media_id":media.id,"conversion":conversion})})?;
                                } else {
                                    self.perform_conversion(media.id, &conversion)?;
                                }
                            }
                            if *with_responsive_images {
                                self.generate_responsive_images(media.id, "")?;
                            }
                            Ok::<_, Error>(())
                        })();
                        if let Err(error) = result {
                            report.errors.push((media.id, error.to_string()));
                        }
                    }
                    Maintenance::Clean {
                        disk,
                        dry_run,
                        delete_orphaned,
                        skip_conversions,
                        rate_limit,
                        ..
                    } => {
                        if disk.as_ref().is_some_and(|disk| {
                            *disk != media.disk && *disk != media.conversions_disk
                        }) {
                            continue;
                        }
                        if *delete_orphaned && !owner_exists(&media.owner)? {
                            report
                                .files
                                .push((media.disk.clone(), media.original_path.clone()));
                            if !dry_run {
                                self.delete_media(media.id)?;
                            }
                        } else if !skip_conversions {
                            let definitions = self.conversions_for(&media);
                            let active: BTreeSet<_> = definitions
                                .iter()
                                .map(|conversion| conversion.name.clone())
                                .collect();
                            let responsive: BTreeSet<_> = definitions
                                .iter()
                                .filter(|conversion| conversion.responsive)
                                .map(|conversion| conversion.name.clone())
                                .chain(
                                    self.collection(&media.owner, &media.collection_name)
                                        .responsive
                                        .then_some(String::new()),
                                )
                                .collect();
                            let mut paths = Vec::new();
                            media.generated_conversions.retain(|name, path| {
                                if active.contains(name) {
                                    true
                                } else {
                                    paths.push(path.clone());
                                    false
                                }
                            });
                            media.responsive_images.retain(|name, images| {
                                if responsive.contains(name) {
                                    true
                                } else {
                                    paths.extend(images.iter().map(|image| image.path.clone()));
                                    false
                                }
                            });
                            media
                                .placeholders
                                .retain(|name, _| responsive.contains(name));
                            for path in paths {
                                report
                                    .files
                                    .push((media.conversions_disk.clone(), path.clone()));
                                if !dry_run {
                                    self.storage.delete(&media.conversions_disk, &path)?;
                                }
                            }
                            if !dry_run {
                                self.persist(&mut media)?;
                            }
                        }
                        if let Some(rate) = rate_limit {
                            std::thread::sleep(Duration::from_secs_f64(1. / f64::from(*rate)));
                        }
                    }
                    Maintenance::Work(_) => unreachable!(),
                }
                report.processed += 1;
            }
        }
        if let Maintenance::Clean {
            exclusive_prefix: Some(prefix),
            disk,
            dry_run,
            ..
        } = operation
        {
            validate_path(prefix)?;
            let disk = disk.as_ref().unwrap_or(&self.config.disk).clone();
            // Maintenance sweeps require stopped writers, like schema migrations.
            // Never infer ownership of unrelated files sharing the disk.
            let mut referenced = BTreeSet::new();
            let mut offset = 0;
            loop {
                let rows = self.database.query(
                    "media",
                    &Query {
                        limit: Some(128),
                        offset,
                        ..Query::default()
                    },
                )?;
                if rows.is_empty() {
                    break;
                }
                offset += rows.len() as u32;
                for row in rows {
                    let media: Media = serde_json::from_value(row["data"].clone())?;
                    if media.disk == disk {
                        referenced.insert(media.original_path);
                    }
                    if media.conversions_disk == disk {
                        referenced.extend(media.generated_conversions.into_values());
                        referenced.extend(
                            media
                                .responsive_images
                                .into_values()
                                .flatten()
                                .map(|image| image.path),
                        );
                    }
                }
            }
            for path in self.storage.files(&disk, prefix)? {
                if path.starts_with(&format!("{prefix}/")) && !referenced.contains(&path) {
                    report.files.push((disk.clone(), path.clone()));
                    if !dry_run {
                        self.storage.delete(&disk, &path)?;
                    }
                }
            }
        }
        Ok(report)
    }
    /// Finishes in-flight work on shutdown. Failures are persisted before continuing.
    pub fn run_worker(
        &mut self,
        options: &WorkerOptions,
        shutdown: &AtomicBool,
        report: &mut dyn FnMut(&Error),
    ) -> Result<u64> {
        if options.tries == 0 || options.lease_seconds == 0 || options.max_jobs == Some(0) {
            return Err(Error::Invalid("worker limits must be positive".into()));
        }
        let started = Instant::now();
        let mut completed = 0;
        while !shutdown.load(Ordering::Relaxed)
            && options
                .max_time
                .is_none_or(|seconds| started.elapsed().as_secs() < seconds)
        {
            let mut worked = false;
            for scheduling in [
                Scheduling::Immediate,
                Scheduling::Queued,
                Scheduling::Deferred,
            ] {
                match self.work_outbox_next(
                    scheduling,
                    options.lease_seconds,
                    options.retry_delay,
                    options.tries,
                    false,
                ) {
                    Ok(true) => {
                        worked = true;
                        completed += 1;
                    }
                    Ok(false) => (),
                    Err(error) => {
                        worked = true;
                        report(&error);
                        std::thread::sleep(Duration::from_millis(options.sleep_ms.max(1)));
                    }
                }
                if (options.once && worked)
                    || options.max_jobs.is_some_and(|maximum| completed >= maximum)
                {
                    return Ok(completed);
                }
            }
            if options.once || (options.stop_when_empty && !worked) {
                break;
            }
            if !worked {
                std::thread::sleep(Duration::from_millis(options.sleep_ms));
            }
        }
        Ok(completed)
    }
}

type Handler = dyn Fn(&dyn Runtime, &[String]) -> spatie_laravel_contracts::Result<CommandOutput>
    + Send
    + Sync;
struct MediaCommand {
    name: &'static str,
    handler: Arc<Handler>,
}
impl Command for MediaCommand {
    fn name(&self) -> &'static str {
        self.name
    }
    fn run(
        &self,
        runtime: &dyn Runtime,
        args: &[String],
    ) -> spatie_laravel_contracts::Result<CommandOutput> {
        let mut full = vec![self.name.into()];
        full.extend_from_slice(args);
        (self.handler)(runtime, &full)
    }
}
/// Bind an application-specific factory without forcing a global media singleton.
pub fn register_commands(
    runtime: &mut dyn Runtime,
    handler: Arc<Handler>,
) -> spatie_laravel_contracts::Result<()> {
    for name in [
        "media-library:clear",
        "media-library:clean",
        "media-library:regenerate",
        "media-library:work",
    ] {
        runtime.commands_mut().register(Arc::new(MediaCommand {
            name,
            handler: handler.clone(),
        }))?;
    }
    Ok(())
}
