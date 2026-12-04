mod support;

use laravel::{db, model::create, storage};
use serde_json::json;
use spatie_medialibrary::*;
use support::Article;

#[tokio::test]
async fn real_models_migrations_storage_events_and_reopening() -> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let seen = support::Events::default();
    let app = support::application_with(root.path(), MediaLibrary::new(), seen.clone());
    support::migrate(&app).await;
    let id = app
        .scope(async || {
            let article = create!(Article {
                title: "First article"
            })
            .await?;
            let owner = article.media_owner()?;
            let mut library = MediaLibrary::new();
            library.register_model(&article)?;
            let media = library
                .add_media_from_bytes(&owner, "photo.png", support::image())
                .with_custom_properties(json!({"width": 24, "caption": "a & b"}))
                .storing_conversions_on_disk("conversions")
                .to_media_collection("photos", None)
                .await?;
            assert!(media.original_path.starts_with(&format!("{}/", media.id)));
            assert_eq!(
                MediaRecord::query().find(media.id).await?.unwrap().data,
                media
            );
            assert_eq!(library.download(&media, "").await?.bytes, support::image());
            assert_eq!(
                image::load_from_memory(&library.download(&media, "thumb").await?.bytes)?.width(),
                24
            );
            assert!(
                root.path()
                    .join("originals")
                    .join(&media.original_path)
                    .is_file()
            );
            assert!(
                root.path()
                    .join("derivatives")
                    .join(&media.generated_conversions["thumb"])
                    .is_file()
            );
            assert!(library.get_url(&media, "").await?.contains("/media/"));
            Ok::<_, laravel::Error>(media.id)
        })
        .await?;
    assert!(seen.lock().unwrap().contains(&("media.added".into(), id)));
    assert!(
        seen.lock()
            .unwrap()
            .contains(&("media.conversion_completed".into(), id))
    );
    drop(app);
    let reopened = support::application(root.path());
    support::migrate(&reopened).await;
    reopened
        .scope(async || {
            let article = Article::query().find(1).await?.unwrap();
            let library = MediaLibrary::new();
            let media = library
                .get_first_media(&article.media_owner()?, "photos")
                .await?
                .unwrap();
            assert_eq!(media.id, id);
            assert_eq!(library.download(&media, "").await?.bytes, support::image());
            assert_eq!(
                library.download(&media, "thumb").await?.content_type,
                "image/jpeg"
            );
            Ok(())
        })
        .await
}

#[tokio::test]
async fn native_worker_processes_persisted_conversions_and_cleanup_after_restart()
-> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let app = support::application(root.path());
    support::migrate(&app).await;
    let (id, path) = app
        .scope(async || {
            let article = create!(Article { title: "Queued" }).await?;
            let mut library = MediaLibrary::new();
            library.register_conversion(
                article.media_owner()?.kind,
                Conversion::new("small").width(18).non_optimized(),
            );
            let media = library
                .add_media_from_bytes(&article.media_owner()?, "queued.png", support::image())
                .to_media_collection("photos", None)
                .await?;
            assert!(!media.has_generated_conversion("small"));
            assert_eq!(db::table("jobs").count().await?, 1);
            Ok::<_, laravel::Error>((media.id, media.original_path))
        })
        .await?;
    drop(app);
    let app = support::application(root.path());
    support::work(&app).await;
    app.scope(async || {
        let library = MediaLibrary::new();
        let media = library.find(id).await?;
        assert_eq!(
            image::load_from_memory(&library.download(&media, "small").await?.bytes)?.width(),
            18
        );
        assert_eq!(db::table("jobs").count().await?, 0);
        assert_eq!(db::table("failed_jobs").count().await?, 0);
        library.delete_media(id).await?;
        assert!(matches!(library.find(id).await, Err(Error::NotFound(_))));
        assert!(storage::disk("public")?.exists(&path).await?);
        Ok::<_, laravel::Error>(())
    })
    .await?;
    support::work(&app).await;
    app.scope(async || {
        assert!(!storage::disk("public")?.exists(&path).await?);
        assert_eq!(db::table("jobs").count().await?, 0);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn rollback_discards_media_jobs_events_and_source_removal() -> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let seen = support::Events::default();
    let app = support::application_with(root.path(), MediaLibrary::new(), seen.clone());
    support::migrate(&app).await;
    app.scope(async || {
        let article = create!(Article { title: "Rollback" }).await?;
        let mut library = MediaLibrary::new();
        library.register_conversion(
            article.media_owner()?.kind,
            Conversion::new("small").width(18).non_optimized(),
        );
        let source = root.path().join("source.png");
        std::fs::write(&source, support::image())?;
        let result: laravel::Result<()> = db::transaction(async |_| {
            library
                .add_media(&article.media_owner()?, &source)?
                .to_media_collection("photos", None)
                .await?;
            assert_eq!(db::table("jobs").count().await?, 0);
            Err(Error::Invalid("cancel".into()).into())
        })
        .await;
        assert!(result.is_err());
        assert!(source.is_file());
        assert_eq!(MediaRecord::query().count().await?, 0);
        assert_eq!(db::table("jobs").count().await?, 0);
        assert!(seen.lock().unwrap().is_empty());
        Ok(())
    })
    .await
}

#[tokio::test]
async fn real_owner_delete_hook_rolls_back_and_then_queues_cleanup() -> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let app = support::application(root.path());
    support::migrate(&app).await;
    let path = app
        .scope(async || {
            let article = create!(Article { title: "Owner" }).await?;
            let library = MediaLibrary::new();
            let media = library
                .add_media_from_string(&article.media_owner()?, "keep until committed")
                .to_media_collection("docs", None)
                .await?;
            let result: laravel::Result<()> = db::transaction(async |_| {
                article.clone().delete().await?;
                Err(Error::Invalid("cancel".into()).into())
            })
            .await;
            assert!(result.is_err());
            assert!(Article::query().find(article.id).await?.is_some());
            assert!(MediaRecord::query().find(media.id).await?.is_some());
            assert_eq!(db::table("jobs").count().await?, 0);
            db::transaction(async |_| {
                article.delete().await?;
                Ok(())
            })
            .await?;
            assert_eq!(MediaRecord::query().count().await?, 0);
            assert_eq!(db::table("jobs").count().await?, 1);
            Ok::<_, laravel::Error>(media.original_path)
        })
        .await?;
    support::work(&app).await;
    assert!(!root.path().join("originals").join(path).exists());
    Ok(())
}

#[tokio::test]
async fn media_for_many_owners_loads_in_one_query_in_owner_order() -> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let app = support::application(root.path());
    support::migrate(&app).await;
    app.scope(async || {
        let library = MediaLibrary::new();
        let first = ModelRef::new("article", 1);
        let second = ModelRef::new("article", 2);
        let empty = ModelRef::new("article", 3);
        let other_kind = ModelRef::new("page", 1);
        let string_key = ModelRef::new("article", "1");
        let mut added = Vec::new();
        for (owner, collection) in [
            (&first, "photos"),
            (&second, "photos"),
            (&first, "photos"),
            (&first, "documents"),
            (&other_kind, "photos"),
            (&string_key, "photos"),
        ] {
            added.push(
                library
                    .add_media_from_bytes(owner, "photo.png", support::image())
                    .to_media_collection(collection, None)
                    .await?
                    .id,
            );
        }
        library
            .set_new_order(&first, &[added[2], added[0]], -2)
            .await?;
        let queries = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = queries.clone();
        db::listen(move |query| {
            if query.sql.contains("media") {
                counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }
        });
        let ids = |media: &Vec<Media>| media.iter().map(|media| media.id).collect::<Vec<_>>();
        let photos = library
            .get_media_for_owners(&[second.clone(), empty.clone(), first.clone()], "photos")
            .await?;
        assert_eq!(queries.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(
            photos.iter().map(ids).collect::<Vec<_>>(),
            [vec![added[1]], vec![], vec![added[2], added[0]]]
        );
        let all = library
            .get_media_for_owners(&[first.clone(), other_kind.clone()], "*")
            .await?;
        assert_eq!(queries.load(std::sync::atomic::Ordering::SeqCst), 3);
        assert_eq!(all[0], library.get_media(&first, "*").await?);
        assert_eq!(all[1], library.get_media(&other_kind, "*").await?);
        let owners = [first.clone(), other_kind.clone(), string_key, first.clone()];
        let expected = library.get_media_for_owners(&owners, "*").await?;
        assert_eq!(ids(&expected[2]), [added[5]]);
        assert_eq!(expected[0], expected[3]);
        let mut fallback = MediaLibrary::new();
        fallback.repository(SingleOwnerRepository(library));
        assert_eq!(fallback.get_media_for_owners(&owners, "*").await?, expected);
        assert!(
            fallback
                .get_media_for_owners(&[], "photos")
                .await?
                .is_empty()
        );
        Ok::<_, laravel::Error>(())
    })
    .await?;
    Ok(())
}

struct SingleOwnerRepository(MediaLibrary);

impl Repository for SingleOwnerRepository {
    fn get<'a>(
        &'a self,
        owner: &'a ModelRef,
        collection: &'a str,
    ) -> futures_util::future::BoxFuture<'a, Result<Vec<Media>>> {
        Box::pin(self.0.get_media(owner, collection))
    }

    fn find(&self, id: i64) -> futures_util::future::BoxFuture<'_, Result<Option<Media>>> {
        Box::pin(async move { Ok(Some(self.0.find(id).await?)) })
    }

    fn page(&self, _: i64) -> futures_util::future::BoxFuture<'_, Result<Vec<Media>>> {
        unimplemented!("read-only single-owner test repository")
    }

    fn insert<'a>(&'a self, _: &'a Media) -> futures_util::future::BoxFuture<'a, Result<i64>> {
        unimplemented!("read-only single-owner test repository")
    }

    fn update<'a>(
        &'a self,
        _: &'a Media,
        _: i64,
    ) -> futures_util::future::BoxFuture<'a, Result<u64>> {
        unimplemented!("read-only single-owner test repository")
    }

    fn delete(&self, _: i64) -> futures_util::future::BoxFuture<'_, Result<()>> {
        unimplemented!("read-only single-owner test repository")
    }
}
