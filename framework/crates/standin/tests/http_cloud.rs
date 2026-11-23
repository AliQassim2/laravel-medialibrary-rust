use spatie_laravel_contracts::{
    Disk, Result,
    http::{Request, Response},
};
use spatie_laravel_standin::{
    cloud::CloudDisk,
    http::{Server, upload},
};
use std::{
    io::{Cursor, Read, Write},
    net::TcpStream,
    sync::Arc,
};

#[test]
fn multipart_http_round_trip_streams_real_socket_bodies() -> Result<()> {
    let server = Server::bind("127.0.0.1:0")?;
    let address = server.address();
    let handler = std::thread::spawn(move || {
        server.serve_one(|request| {
            assert_eq!(request.method, "POST");
            assert_eq!(request.target, "/media");
            let file = upload(request, "photo", 1024 * 1024)?;
            assert_eq!(file.file_name, "example.png");
            Response::new(201, file.reader).header("content-type", "application/octet-stream")
        })
    });
    let body=b"--boundary\r\nContent-Disposition: form-data; name=\"photo\"; filename=\"example.png\"\r\nContent-Type: image/png\r\n\r\nnot a PNG\0\xff\r\n--boundary--\r\n";
    let mut client = TcpStream::connect(address).unwrap();
    write!(client,"POST /media HTTP/1.0\r\nHost: localhost\r\nContent-Type: multipart/form-data; boundary=boundary\r\nContent-Length: {}\r\n\r\n",body.len()).unwrap();
    client.write_all(body).unwrap();
    let mut response = Vec::new();
    client.read_to_end(&mut response).unwrap();
    handler.join().unwrap()?;
    assert!(response.starts_with(b"HTTP/1.0 201"));
    assert!(response.ends_with(b"not a PNG\0\xff"));
    Ok(())
}

#[test]
fn multipart_limits_duplicates_and_header_injection_fail_closed() {
    let bytes=b"--b\r\nContent-Disposition: form-data; name=\"photo\"; filename=\"one\"\r\n\r\n1234\r\n--b--\r\n";
    let mut reader = Cursor::new(bytes);
    let mut request = Request {
        method: "POST".into(),
        target: "/".into(),
        headers: [(
            "content-type".into(),
            "multipart/form-data; boundary=b".into(),
        )]
        .into(),
        body: &mut reader,
    };
    assert!(upload(&mut request, "photo", bytes.len() as u64 - 1).is_err());
    assert!(
        Response::new(200, Cursor::new(Vec::new()))
            .header("content-type", "text/plain\r\nx-secret: yes")
            .is_err()
    );
    let repeated=b"--b\r\nContent-Disposition: form-data; name=\"photo\"; filename=\"one\"\r\n\r\n1\r\n--b\r\nContent-Disposition: form-data; name=\"photo\"; filename=\"two\"\r\n\r\n2\r\n--b--\r\n";
    let mut reader = Cursor::new(repeated);
    request.body = &mut reader;
    assert!(upload(&mut request, "photo", 1024).is_err());
}

#[test]
fn cloud_disk_round_trip_listing_urls_and_failed_uploads() -> Result<()> {
    let mut disk = CloudDisk::new(
        Arc::new(object_store::memory::InMemory::new()),
        Some("https://cdn.example/media/".into()),
    )?;
    let bytes = vec![147; 17 * 1024 * 1024 + 3];
    assert_eq!(
        disk.write("photos/a #?.bin", &mut Cursor::new(&bytes))?,
        bytes.len() as u64
    );
    let mut output = Vec::new();
    disk.read("photos/a #?.bin")?
        .read_to_end(&mut output)
        .unwrap();
    assert_eq!(output, bytes);
    assert_eq!(disk.files("photos")?, vec!["photos/a #?.bin"]);
    assert_eq!(
        disk.url("photos/a #?.bin")?,
        "https://cdn.example/media/photos/a%20%23%3F.bin"
    );
    assert!(disk.url("../escape").is_err());
    assert!(disk.temporary_url("photos/a #?.bin", u64::MAX).is_err());
    struct Broken;
    impl Read for Broken {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("source failed"))
        }
    }
    assert!(disk.write("photos/broken", &mut Broken).is_err());
    assert_eq!(disk.files("photos")?.len(), 1);
    disk.delete("photos/a #?.bin")?;
    disk.delete("photos/a #?.bin")?;
    assert!(disk.files("")?.is_empty());
    Ok(())
}

#[test]
#[ignore = "requires a disposable local S3 emulator and media-tests bucket"]
fn s3_multipart_streams_and_signs_against_real_http_endpoint() -> Result<()> {
    use object_store::ObjectStoreExt;
    use spatie_laravel_standin::cloud::AmazonS3Builder;
    use std::time::{SystemTime, UNIX_EPOCH};
    let endpoint = std::env::var("MEDIA_TEST_S3_ENDPOINT").expect("set local emulator endpoint");
    assert_eq!(
        url::Url::parse(&endpoint).unwrap().host_str(),
        Some("127.0.0.1")
    );
    let store = AmazonS3Builder::new()
        .with_endpoint(endpoint)
        .with_allow_http(true)
        .with_region("us-east-1")
        .with_bucket_name("media-tests")
        .with_access_key_id("testing")
        .with_secret_access_key("testing")
        .build()
        .unwrap();
    let probe = store.clone();
    let mut disk = CloudDisk::signed(store, None)?;
    let key = "roundtrip/large file.bin";
    let headers = [
        ("content-type".into(), "application/octet-stream".into()),
        ("cache-control".into(), "max-age=3600".into()),
        ("metadata:credit".into(), "Ada".into()),
    ]
    .into();
    let bytes = vec![137; 17 * 1024 * 1024 + 7];
    assert_eq!(
        disk.write_with_headers(key, &mut Cursor::new(&bytes), &headers)?,
        bytes.len() as u64
    );
    assert_eq!(disk.get(key)?, bytes);
    assert_eq!(disk.files("roundtrip")?, vec![key]);
    let result = tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(probe.get(&key.into()))
        .unwrap();
    assert_eq!(
        result
            .attributes
            .get(&object_store::Attribute::CacheControl)
            .unwrap()
            .as_ref(),
        "max-age=3600"
    );
    let expires = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        + 120;
    let signed = url::Url::parse(&disk.temporary_url(key, expires)?).unwrap();
    assert!(
        signed
            .query_pairs()
            .any(|(key, _)| key == "X-Amz-Signature")
    );
    let mut client =
        TcpStream::connect((signed.host_str().unwrap(), signed.port().unwrap())).unwrap();
    write!(
        client,
        "GET {}?{} HTTP/1.0\r\nHost: {}:{}\r\n\r\n",
        signed.path(),
        signed.query().unwrap(),
        signed.host_str().unwrap(),
        signed.port().unwrap()
    )
    .unwrap();
    let mut response = Vec::new();
    client.read_to_end(&mut response).unwrap();
    assert!(response.starts_with(b"HTTP/1.1 200") || response.starts_with(b"HTTP/1.0 200"));
    assert!(response.ends_with(&bytes));
    disk.delete(key)?;
    assert!(disk.files("roundtrip")?.is_empty());
    Ok(())
}
