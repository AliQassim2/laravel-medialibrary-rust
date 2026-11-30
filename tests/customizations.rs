mod support;

use laravel::{
    container::Inject,
    db,
    model::{Column, Draft, Hooks, model},
    queue,
    testing::{InteractsWithDatabase, MakesConsoleRequests},
};
use serde_json::json;
use spatie_medialibrary::*;

#[model(table = "custom_media", hooks)]
pub struct CustomMedia {
    pub id: i64,
    pub owner_type: String,
    pub owner_key: String,
    pub collection: String,
    pub version: i64,
    pub snapshot: Media,
    pub credit: String,
}

impl Hooks for CustomMedia {
    async fn creating(draft: &mut Draft<Self>) -> laravel::Result<()> {
        draft.set(Self::credit, "Custom model hook".to_owned());
        Ok(())
    }
}

impl MediaModel for CustomMedia {
    const OWNER_KIND: Column<Self, String> = Self::owner_type;
    const OWNER_ID: Column<Self, String> = Self::owner_key;
    const COLLECTION: Column<Self, String> = Self::collection;
    const REVISION: Column<Self, i64> = Self::version;
    const DATA: Column<Self, Media> = Self::snapshot;
    fn media_query() -> db::Builder<Self> {
        Self::query()
    }
}

async fn custom_table() -> laravel::Result<()> {
    db::transaction(async |tx| {
        tx.schema()
            .create("custom_media", |table| {
                table.id();
                table.string("owner_type");
                table.string("owner_key");
                table.string("collection");
                table.big_integer("version");
                table.json("snapshot");
                table.string("credit");
            })
            .await
    })
    .await
}

#[derive(laravel::queue::Queueable)]
pub struct CustomConversion {
    pub id: i64,
    pub conversion: Conversion,
}
#[laravel::queue::job(
    name = "test.custom-conversion",
    queue = "custom-conversions",
    tries = 7
)]
impl CustomConversion {
    async fn handle(self, library: Inject<MediaLibrary>) -> laravel::Result<()> {
        let mut media = library.find(self.id).await?;
        media.set_custom_property("custom_conversion", json!(true))?;
        library.save(&mut media).await?;
        library
            .perform_conversion(self.id, &self.conversion)
            .await?;
        Ok(())
    }
}

#[derive(laravel::queue::Queueable)]
pub struct CustomResponsive {
    pub id: i64,
}
#[laravel::queue::job(
    name = "test.custom-responsive",
    queue = "custom-responsive",
    tries = 9
)]
impl CustomResponsive {
    async fn handle(self, library: Inject<MediaLibrary>) -> laravel::Result<()> {
        let mut media = library.find(self.id).await?;
        media.set_custom_property("custom_responsive", json!(true))?;
        library.save(&mut media).await?;
        library.generate_responsive_images(self.id, "").await?;
        Ok(())
    }
}

fn library() -> MediaLibrary {
    let mut library = MediaLibrary::new();
    library.use_media_model::<CustomMedia>().unwrap();
    library.config.conversions_disk = Some("conversions".into());
    library.config.queue_connection = Some("database".into());
    library.conversion_job(|id, conversion| CustomConversion { id, conversion });
    library.responsive_job(|id| CustomResponsive { id });
    library.register_conversion(
        "article",
        Conversion::new("thumb").width(21).non_optimized(),
    );
    library
}

// PHP: custom media model and jobs config; exercise the selected native types, not JSON aliases.
#[laravel::test]
async fn native_model_and_custom_jobs_survive_database_queue_and_maintenance() -> laravel::Result<()>
{
    let root = tempfile::tempdir()?;
    let library = library();
    let app = support::application_with(root.path(), library.clone(), support::Events::default());
    support::migrate(&app).await;
    let id = app
        .scope(async || {
            custom_table().await?;
            let media = library
                .add_media_from_bytes(
                    &ModelRef::new("article", "uuid-owner"),
                    "custom.png",
                    support::image(),
                )
                .with_responsive_images()
                .to_media_collection("photos", None)
                .await?;
            assert_eq!(MediaRecord::query().count().await?, 0);
            assert_eq!(
                CustomMedia::query().find(media.id).await?.unwrap().credit,
                "Custom model hook"
            );
            Ok::<_, laravel::Error>(media.id)
        })
        .await?;
    app.assert_database_has("jobs", json!({"queue": "custom-conversions"}))
        .await;
    app.assert_database_has("jobs", json!({"queue": "custom-responsive"}))
        .await;
    app.command("queue:work database --stop-when-empty --queue=custom-conversions,custom-responsive --sleep=0").await.assert_successful();
    app.scope(async || {
        let media = library.find(id).await?;
        assert_eq!(
            media.get_custom_property("custom_conversion"),
            Some(&json!(true))
        );
        assert_eq!(
            media.get_custom_property("custom_responsive"),
            Some(&json!(true))
        );
        assert_eq!(
            image::load_from_memory(&library.download(&media, "thumb").await?.bytes)?.width(),
            21
        );
        assert!(library.responsive_images_exist(&media, "").await?);
        assert_eq!(db::table("failed_jobs").count().await?, 0);
        assert_eq!(db::table("jobs").count().await?, 0);
        let mut stale = media.clone();
        let mut changed = media;
        changed.name = "Changed".into();
        library.save(&mut changed).await?;
        stale.name = "Stale".into();
        assert!(matches!(
            library.save(&mut stale).await,
            Err(Error::Conflict(_))
        ));
        Ok::<_, laravel::Error>(())
    })
    .await?;
    app.command("media-library:regenerate --only=thumb")
        .await
        .assert_successful();
    app.command("media-library:clear article photos")
        .await
        .assert_successful();
    support::work(&app).await;
    app.assert_database_count("custom_media", 0).await;
    Ok(())
}

#[laravel::test]
async fn custom_jobs_keep_native_options_and_run_inline_when_requested() -> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let mut library = library();
    library.config.queue_conversions_by_default = false;
    library.config.responsive_images_scheduling = Scheduling::Immediate;
    library.register_conversion(
        "article",
        Conversion::new("explicit")
            .width(13)
            .queued()
            .non_optimized(),
    );
    let app = support::application_with(root.path(), library.clone(), support::Events::default());
    support::migrate(&app).await;
    app.scope(async || {
        let originals = laravel::storage::fake("public")?;
        let derivatives = laravel::storage::fake("conversions")?;
        custom_table().await?;
        let media = library
            .add_media_from_bytes(&ModelRef::new("article", 1), "custom.png", support::image())
            .with_responsive_images()
            .to_media_collection("photos", None)
            .await?;
        assert_eq!(
            media.get_custom_property("custom_conversion"),
            Some(&json!(true))
        );
        assert_eq!(
            media.get_custom_property("custom_responsive"),
            Some(&json!(true))
        );
        originals
            .assert_contents(&media.original_path, support::image())
            .await;
        derivatives
            .assert_exists(&media.generated_conversions["thumb"])
            .await;
        assert!(!media.has_generated_conversion("explicit"));
        let queued = queue::fake();
        let recorded = library
            .add_media_from_bytes(
                &ModelRef::new("article", 2),
                "recorded.png",
                support::image(),
            )
            .with_responsive_images()
            .to_media_collection("photos", None)
            .await?;
        queued
            .assert_not_pushed::<MediaJob>()
            .assert_pushed_times::<CustomConversion>(2)
            .assert_pushed_where::<CustomConversion>(|job| {
                job.id == recorded.id
                    && job.conversion.name == "explicit"
                    && job.queue() == "custom-conversions"
                    && job.connection() == "database"
            })
            .assert_pushed_where::<CustomConversion>(|job| {
                job.conversion.name == "thumb" && job.connection() == "sync"
            })
            .assert_pushed_times::<CustomResponsive>(1)
            .assert_pushed_where::<CustomResponsive>(|job| job.connection() == "sync");
        app.command(&format!(
            "media-library:regenerate --ids={} --only=thumb --with-responsive-images --queue-all",
            recorded.id
        ))
        .await
        .assert_successful();
        queued
            .assert_not_pushed::<MediaJob>()
            .assert_pushed_times::<CustomConversion>(3)
            .assert_pushed_times::<CustomResponsive>(2)
            .assert_pushed_where::<CustomResponsive>(|job| {
                job.id == recorded.id && job.connection() == "database"
            });
        app.command(&format!(
            "media-library:regenerate --ids={} --only=thumb --with-responsive-images",
            recorded.id
        ))
        .await
        .assert_successful();
        queued
            .assert_not_pushed::<MediaJob>()
            .assert_pushed_times::<CustomConversion>(4)
            .assert_pushed_times::<CustomResponsive>(3);
        Ok(())
    })
    .await
}
