mod support;

use laravel::{storage, testing::MakesConsoleRequests};
use spatie_medialibrary::*;

#[tokio::test]
async fn retention_clear_and_explicit_prefix_sweep_use_real_storage_and_commands()
-> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let mut library = MediaLibrary::new();
    library.path_generator(DefaultPathGenerator {
        prefix: "owned".into(),
    });
    library.register_collection("Article", Collection::new("avatar").single_file());
    let app = support::application_with(root.path(), library.clone(), support::Events::default());
    support::migrate(&app).await;
    let owner = ModelRef::new("Article", 1);
    let keep = app
        .scope(async || {
            let first = library
                .add_media_from_string(&owner, "first")
                .to_media_collection("avatar", None)
                .await?;
            let second = library
                .add_media_from_string(&owner, "second")
                .to_media_collection("avatar", None)
                .await?;
            assert!(matches!(
                library.find(first.id).await,
                Err(Error::NotFound(_))
            ));
            assert_eq!(library.get_media(&owner, "avatar").await?.len(), 1);
            assert_eq!(library.download(&second, "").await?.bytes, b"second");
            storage::disk("public")?
                .put("owned/abandoned.txt", "orphan")
                .await?;
            storage::disk("public")?
                .put("unrelated/file.txt", "keep")
                .await?;
            Ok::<_, laravel::Error>(second)
        })
        .await?;
    support::work(&app).await;
    app.command("media-library:clean public --exclusive-prefix=owned --dry-run")
        .await
        .assert_successful();
    app.scope(async || {
        assert!(
            storage::disk("public")?
                .exists("owned/abandoned.txt")
                .await?
        );
        let report = library.clean_unreferenced("public", "owned", false).await?;
        assert_eq!(
            report.files,
            [("public".into(), "owned/abandoned.txt".into())]
        );
        assert!(storage::disk("public")?.exists(&keep.original_path).await?);
        assert!(
            storage::disk("public")?
                .exists("unrelated/file.txt")
                .await?
        );
        for _ in 0..130 {
            library
                .add_media_from_string(&owner, "doc")
                .to_media_collection("docs", None)
                .await?;
        }
        assert_eq!(
            library
                .clear(&Selection {
                    collection_name: Some("docs".into()),
                    ..Selection::default()
                })
                .await?,
            130
        );
        assert_eq!(library.get_media(&owner, "*").await?.len(), 1);
        Ok::<_, laravel::Error>(())
    })
    .await?;
    app.command("media-library:clear Article avatar --force")
        .await
        .assert_successful();
    support::work(&app).await;
    app.scope(async || {
        assert!(!library.has_media(&owner, "*").await?);
        assert!(!storage::disk("public")?.exists(&keep.original_path).await?);
        Ok(())
    })
    .await
}
