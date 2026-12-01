mod support;

use base64::Engine;
use futures_util::TryStreamExt;
use laravel::{db, model::create, storage};
use serde_json::json;
use spatie_medialibrary::*;
use std::io::{Cursor, Read};
use support::Article;

#[tokio::test]
async fn native_http_download_archive_and_storage_mail_attachment() -> laravel::Result<()> {
    use laravel::testing::MakesHttpRequests;
    let root = tempfile::tempdir()?;
    let app = support::application(root.path());
    support::migrate(&app).await;
    app.scope(async || {
        let library = laravel::resolve::<MediaLibrary>().await?;
        let media = library
            .add_media_from_string(&ModelRef::new("Article", 1), "actual disk bytes")
            .using_file_name("download.bin")
            .to_media_collection("docs", None)
            .await?;
        let attachment = library.attachment(&media, "")?;
        assert_eq!(attachment.bytes().await?.as_ref(), b"actual disk bytes");
        assert_eq!(attachment.file_name(), "download.bin");
        assert_eq!(attachment.mime_type(), "text/plain");
        Ok::<_, laravel::Error>(())
    })
    .await?;
    let download = app.get("/download").await;
    download
        .assert_ok()
        .assert_download("download.bin")
        .assert_header("content-type", "text/plain");
    assert_eq!(download.text(), "actual disk bytes");
    let archive = app.get("/archive").await;
    archive
        .assert_ok()
        .assert_download("files.zip")
        .assert_header("content-type", "application/zip");
    assert!(archive.text().starts_with("PK"));
    Ok(())
}

#[tokio::test]
async fn http_redirects_and_chunked_limits_use_the_native_downloader() -> laravel::Result<()> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let server = tokio::spawn(async move {
        for _ in 0..3 {
            let (mut socket, _) = listener.accept().await?;
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                request.push(socket.read_u8().await?);
            }
            let response: &[u8] = if request.starts_with(b"GET /redirect.txt ") {
                b"HTTP/1.1 302 Found\r\nLocation: /actual.txt\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            } else if request.starts_with(b"GET /actual.txt ") {
                b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n4\r\nabc\n\r\n3\r\ndef\r\n0\r\n\r\n"
            } else {
                // No terminator: the byte limit must fail before buffering the complete body.
                b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n4\r\nabc\n\r\n4\r\ndefg\r\n"
            };
            socket.write_all(response).await?;
        }
        Ok::<_, std::io::Error>(())
    });
    let root = tempfile::tempdir()?;
    let app = support::application(root.path());
    support::migrate(&app).await;
    app.scope(async || {
        let mut library = MediaLibrary::new();
        library.config.max_file_size = 7;
        let owner = ModelRef::new("Article", 71);
        let media = library
            .add_media_from_url(&owner, &format!("http://{address}/redirect.txt"))
            .await?
            .to_media_collection("docs", None)
            .await?;
        assert_eq!(media.file_name, "redirect.txt");
        assert_eq!(library.download(&media, "").await?.bytes, b"abc\ndef");
        let error = library
            .add_media_from_url(&owner, &format!("http://{address}/oversize.txt"))
            .await
            .err()
            .expect("oversize chunked download must fail");
        assert!(
            matches!(
                error,
                Error::TooBig {
                    actual: 8,
                    maximum: 7
                }
            ),
            "{error:?}"
        );
        Ok::<_, laravel::Error>(())
    })
    .await?;
    server.await??;
    Ok(())
}

#[tokio::test]
async fn ingestion_validation_streaming_copy_move_order_and_zip_use_real_disks()
-> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let app = support::application(root.path());
    support::migrate(&app).await;
    app.scope(async || {
        let article = create!(Article { title: "Files" }).await?;
        let owner = article.media_owner()?;
        let library = MediaLibrary::new();
        let source = root.path().join("source.txt");
        std::fs::write(&source, "moving source")?;
        let first = library
            .add_media(&owner, &source)?
            .to_media_collection("docs", None)
            .await?;
        assert!(!source.exists());
        let second = library
            .add_media_from_stream(&owner, "stream.txt", Cursor::new("stream bytes"))?
            .to_media_collection("docs", None)
            .await?;
        let encoded = base64::engine::general_purpose::STANDARD.encode("encoded bytes");
        let third = library
            .add_media_from_base64(&owner, "base64.txt", &encoded)?
            .to_media_collection("docs", None)
            .await?;
        assert_eq!(library.download(&third, "").await?.bytes, b"encoded bytes");
        let mut stream = library.stream(&second, "").await?.stream;
        let mut contents = Vec::new();
        while let Some(chunk) = stream.try_next().await? {
            contents.extend_from_slice(&chunk);
        }
        assert_eq!(contents, b"stream bytes");
        library
            .set_new_order(&owner, &[third.id, first.id, second.id], 5)
            .await?;
        assert_eq!(
            library
                .get_media(&owner, "docs")
                .await?
                .iter()
                .map(|m| m.id)
                .collect::<Vec<_>>(),
            [third.id, first.id, second.id]
        );
        let other = ModelRef::new("articles", "uuid-owner");
        let copy = library
            .copy_to(first.id, &other, "copies", Some("conversions"))
            .await?;
        assert_ne!(copy.uuid, first.uuid);
        assert_ne!(copy.original_path, first.original_path);
        assert_eq!(library.download(&copy, "").await?.bytes, b"moving source");
        let moved = library
            .move_media(second.id, &other, "copies", None)
            .await?;
        assert_eq!(moved.uuid, second.uuid);
        assert!(matches!(
            library.find(second.id).await,
            Err(Error::NotFound(_))
        ));
        assert_eq!(library.download(&moved, "").await?.bytes, b"stream bytes");
        let mut output = Vec::new();
        library
            .download_zip(&[first.clone(), first.clone(), copy], &mut output)
            .await?;
        let mut zip = zip::ZipArchive::new(Cursor::new(output))?;
        assert_eq!(zip.len(), 3);
        for index in 0..3 {
            let mut bytes = Vec::new();
            zip.by_index(index)?.read_to_end(&mut bytes)?;
            assert_eq!(bytes, b"moving source");
        }
        let first_name = zip.by_index(0)?.name()?.into_owned();
        assert_ne!(first_name, zip.by_index(1)?.name()?);
        assert!(
            library
                .add_media_from_bytes(&owner, "../bad.txt", b"x".to_vec())
                .to_media_collection("docs", None)
                .await
                .is_err()
        );
        assert!(
            library
                .add_media_from_bytes(&owner, "file.PHP.jpg", b"x".to_vec())
                .to_media_collection("docs", None)
                .await
                .is_err()
        );
        assert!(
            library
                .add_media_from_base64(&owner, "bad.txt", "####")
                .is_err()
        );
        let mut limited = library.clone();
        limited.config.max_file_size = 3;
        assert!(
            limited
                .add_media_from_stream(&owner, "over.txt", Cursor::new("four"))
                .is_err()
        );
        let boundary = limited
            .add_media_from_stream(&owner, "ok.txt", Cursor::new("yes"))?
            .to_media_collection("docs", None)
            .await?;
        assert_eq!(boundary.size, 3);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn stale_metadata_and_rename_rollback_preserve_the_current_original() -> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let app = support::application(root.path());
    support::migrate(&app).await;
    app.scope(async || {
        let library = MediaLibrary::new();
        let owner = ModelRef::new("Article", 42);
        let mut media = library
            .add_media_from_string(&owner, "original")
            .to_media_collection("docs", None)
            .await?;
        let mut stale = media.clone();
        media.set_custom_property("author.name", json!("Ada"))?;
        library.save(&mut media).await?;
        stale.name = "stale".into();
        assert!(matches!(
            library.save(&mut stale).await,
            Err(Error::Conflict(_))
        ));
        assert_eq!(
            library
                .find(media.id)
                .await?
                .get_custom_property("author.name"),
            Some(&json!("Ada"))
        );
        let result: laravel::Result<()> = db::transaction(async |_| {
            let renamed = library.rename_media(media.id, "renamed.txt").await?;
            assert_eq!(library.download(&renamed, "").await?.bytes, b"original");
            Err(Error::Invalid("cancel".into()).into())
        })
        .await;
        assert!(result.is_err());
        assert_eq!(
            library.find(media.id).await?.original_path,
            media.original_path
        );
        assert_eq!(library.download(&media, "").await?.bytes, b"original");
        let renamed = library.rename_media(media.id, "renamed.txt").await?;
        assert!(
            !storage::disk("public")?
                .exists(&media.original_path)
                .await?
        );
        assert_eq!(library.download(&renamed, "").await?.bytes, b"original");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn responsive_images_and_metadata_manipulation_updates_are_persisted() -> laravel::Result<()>
{
    let root = tempfile::tempdir()?;
    let app = support::application(root.path());
    support::migrate(&app).await;
    app.scope(async || {
        let mut library = MediaLibrary::new();
        library.config.responsive_images_scheduling = Scheduling::Immediate;
        library.config.version_urls = true;
        let owner = ModelRef::new("Article", 42);
        library.register_conversion(
            "Article",
            Conversion::new("thumb")
                .width(30)
                .non_queued()
                .non_optimized(),
        );
        let mut media = library
            .add_media_from_bytes(&owner, "photo.png", support::image())
            .with_responsive_images()
            .to_media_collection("photos", None)
            .await?;
        assert!(!media.responsive_images[""].is_empty());
        for variant in &media.responsive_images[""] {
            let bytes = storage::disk(&media.conversions_disk)?
                .get(&variant.path)
                .await?;
            assert_eq!(image::load_from_memory(&bytes)?.width(), variant.width);
        }
        assert!(library.srcset(&media, "").await?.contains("96w"));
        let html = library.img(&media, "", &[("loading", "lazy")]).await?;
        assert!(html.contains("data-media-progressive"));
        assert!(html.contains("aria-hidden=\"true\""));
        assert!(
            library
                .img(&media, "", &[("onload", "alert(1)")])
                .await
                .is_err()
        );
        let old_url = library.get_url(&media, "").await?;
        library.generate_responsive_images(media.id, "").await?;
        media = library.find(media.id).await?;
        assert_ne!(old_url, library.get_url(&media, "").await?);
        media
            .manipulations
            .insert("thumb".into(), vec![Manipulation::Rotate90]);
        library.save(&mut media).await?;
        let changed = library.find(media.id).await?;
        assert_eq!(media.revision, changed.revision);
        assert_eq!(
            image::load_from_memory(&library.download(&changed, "thumb").await?.bytes)?.height(),
            90
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn unsupported_deferred_scheduling_rolls_back_ingestion_and_metadata_save()
-> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let app = support::application(root.path());
    support::migrate(&app).await;
    app.scope(async || {
        let owner = ModelRef::new("Article", 1);
        let mut library = MediaLibrary::new();
        let mut media = library
            .add_media_from_bytes(&owner, "image.png", support::image())
            .to_media_collection("photos", None)
            .await?;
        let before = media.clone();
        library.register_conversion("Article", Conversion::new("later").deferred());
        media
            .manipulations
            .insert("later".into(), vec![Manipulation::Rotate90]);
        assert!(
            library
                .save(&mut media)
                .await
                .unwrap_err()
                .to_string()
                .contains("deferred")
        );
        assert_eq!(library.find(media.id).await?, before);
        assert!(
            library
                .add_media_from_bytes(&owner, "another.png", support::image())
                .to_media_collection("photos", None)
                .await
                .unwrap_err()
                .to_string()
                .contains("deferred")
        );
        assert_eq!(MediaRecord::query().count().await?, 1);
        assert_eq!(db::table("jobs").count().await?, 0);
        Ok(())
    })
    .await
}
