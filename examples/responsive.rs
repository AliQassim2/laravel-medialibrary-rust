use image::{ImageFormat, Rgb, RgbImage};
use laravel::{
    Application,
    config::{database::ConnectionConfig, filesystems::LocalDisk},
    testing::MakesConsoleRequests,
};
use spatie_medialibrary::*;
use std::{io::Cursor, path::PathBuf};

struct RelativeUrls;
impl UrlGenerator for RelativeUrls {
    fn url(&self, _: &str, path: &str, _: Option<u64>) -> Result<String> {
        Ok(format!("/files/{path}"))
    }
}

#[tokio::main]
async fn main() -> laravel::Result<()> {
    let root = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .expect("pass a preview output directory"),
    );
    std::fs::create_dir_all(&root)?;
    let files = root.join("files");
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(MediaServiceProvider);
        })
        .with_config(move |config, _| {
            let mut connection = ConnectionConfig::new("sqlite::memory:");
            connection.max_connections = 1;
            config.database.default = "preview".into();
            config.database.add_connection("preview", connection);
            config.filesystems.add_disk("public", LocalDisk::new(files));
        })
        .create();
    app.command("migrate --force").await.assert_successful();
    app.scope(async || {
    let mut library = MediaLibrary::new();
    library.config.responsive_images_scheduling = spatie_medialibrary::Scheduling::Immediate;
    library.url_generator(RelativeUrls);
    let image = RgbImage::from_fn(800, 480, |x, y| {
        let mountain = 220. + (x as f32 / 80.).sin() * 50.;
        if y as f32 > mountain {
            if x % 60 < 3 || y % 60 < 3 {
                Rgb([38, 81, 63])
            } else {
                Rgb([55, 109, 83])
            }
        } else {
            Rgb([140 + (y / 8) as u8, 184 + (y / 16) as u8, 205])
        }
    });
    let mut source = Cursor::new(Vec::new());
    image.write_to(&mut source, ImageFormat::Png)?;
    let media = library
        .add_media_from_bytes(
            &ModelRef {
                kind: "Preview".into(),
                id: 1.into(),
            },
            "landscape.png",
            source.into_inner(),
        )
        .using_name("Green hills under a blue sky")
        .with_responsive_images()
        .to_media_collection("photos", None).await?;
    let html = library.img(&media, "", &[]).await?;
    let page = format!(
        r#"<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Responsive image preview</title>
<style>body{{font:16px/1.5 system-ui,sans-serif;max-width:800px;margin:48px auto;padding:0 24px;color:#24352e;background:#f7faf8}}h1{{font-size:28px;margin:0 0 12px}}p{{max-width:65ch}}figure{{margin:24px 0}}button{{font:inherit;min-height:44px;padding:8px 16px;background:#fff;border:1px solid #899c91;border-radius:4px;cursor:pointer}}button:active{{background:#dce9e0}}button:focus-visible{{outline:2px solid #175537;outline-offset:3px}}{css}</style>
<main><h1>Responsive image preview</h1><p>The image helper renders a blurred placeholder, then hides it when the full image loads. The image also loads with JavaScript disabled.</p><figure>{html}</figure><button type="button" id="reload">Reload image</button></main>
<script type="module">{js}</script><script>document.querySelector('#reload').addEventListener('click',()=>{{const wrapper=document.querySelector('[data-media-progressive]');const image=wrapper.querySelector('img:not([data-media-placeholder])');wrapper.querySelector('[data-media-placeholder]').hidden=false;wrapper.dataset.mediaState='loading';image.srcset='';image.src=image.src.split('?')[0]+'?slow='+Date.now();}});</script></html>"#,
        css = include_str!("../resources/responsive.css"),
        js = include_str!("../resources/responsive.js")
    );
    std::fs::write(root.join("index.html"), &page)?;
    std::fs::write(
        root.join("no-js.html"),
        page.split("<script").next().unwrap().replace(
            "<button type=\"button\" id=\"reload\">Reload image</button>",
            "",
        ) + "</html>",
    )?;
    println!("Generated {}", root.display());
    Ok(())
    }).await
}
