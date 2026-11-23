//! Blocking HTTP adapter; route matching and authorization stay with the application.
use spatie_laravel_contracts::{
    Error, Result,
    http::{Request, Response, Upload},
};
use std::{
    io::{Read, Seek, Write},
    net::{SocketAddr, ToSocketAddrs},
};

pub struct Server(tiny_http::Server);
impl Server {
    pub fn bind(address: impl ToSocketAddrs) -> Result<Self> {
        Ok(Self(tiny_http::Server::http(address).map_err(backend)?))
    }
    pub fn address(&self) -> SocketAddr {
        self.0.server_addr().to_ip().expect("TCP server")
    }
    pub fn serve_one(
        &self,
        handler: impl FnOnce(&mut Request<'_>) -> Result<Response>,
    ) -> Result<()> {
        let mut incoming = self.0.recv().map_err(backend)?;
        let mut request = Request {
            method: incoming.method().to_string(),
            target: incoming.url().into(),
            headers: incoming
                .headers()
                .iter()
                .map(|header| {
                    (
                        header.field.to_string().to_ascii_lowercase(),
                        header.value.to_string(),
                    )
                })
                .collect(),
            body: incoming.as_reader(),
        };
        let response = handler(&mut request)?;
        let headers = response
            .headers
            .into_iter()
            .map(|(name, value)| {
                tiny_http::Header::from_bytes(name, value)
                    .map_err(|_| Error::Invalid("invalid response header".into()))
            })
            .collect::<Result<Vec<_>>>()?;
        let response = tiny_http::Response::new(
            tiny_http::StatusCode(response.status),
            headers,
            response.body,
            None,
            None,
        );
        incoming.respond(response).map_err(backend)
    }
}

/// Bounded-memory multipart extraction. The request and selected field are spooled
/// to private temporary files; all body bytes count toward `maximum`.
pub fn upload(request: &mut Request<'_>, name: &str, maximum: u64) -> Result<Upload> {
    let content_type = request
        .headers
        .get("content-type")
        .ok_or_else(|| Error::Invalid("missing multipart content type".into()))?;
    let boundary = multer::parse_boundary(content_type).map_err(backend)?;
    let mut spool = tempfile::tempfile().map_err(backend)?;
    let size = std::io::copy(
        &mut request.body.take(maximum.saturating_add(1)),
        &mut spool,
    )
    .map_err(backend)?;
    if size > maximum {
        return Err(Error::Invalid("HTTP upload exceeds body limit".into()));
    }
    spool.rewind().map_err(backend)?;
    let stream = futures::stream::try_unfold(spool, |mut file| async {
        let mut chunk = vec![0u8; 65536];
        let size = file.read(&mut chunk)?;
        if size == 0 {
            Ok::<_, std::io::Error>(None)
        } else {
            chunk.truncate(size);
            Ok(Some((bytes::Bytes::from(chunk), file)))
        }
    });
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(backend)?;
    runtime.block_on(async {
        let mut multipart = multer::Multipart::new(stream, boundary);
        let mut selected = None;
        while let Some(mut field) = multipart.next_field().await.map_err(backend)? {
            let wanted = field.name() == Some(name);
            if wanted && selected.is_some() {
                return Err(Error::Invalid("duplicate upload field".into()));
            }
            let file_name = field.file_name().map(str::to_owned);
            let content_type = field.content_type().map(ToString::to_string);
            let mut file = if wanted {
                Some(tempfile::tempfile().map_err(backend)?)
            } else {
                None
            };
            while let Some(chunk) = field.chunk().await.map_err(backend)? {
                if let Some(file) = &mut file {
                    file.write_all(&chunk).map_err(backend)?;
                }
            }
            if let Some(mut file) = file {
                file.rewind().map_err(backend)?;
                selected = Some(Upload {
                    file_name: file_name
                        .ok_or_else(|| Error::Invalid("upload field has no filename".into()))?,
                    content_type,
                    reader: Box::new(file),
                });
            }
        }
        selected.ok_or_else(|| Error::NotFound(format!("upload field {name}")))
    })
}
fn backend(error: impl std::fmt::Display) -> Error {
    Error::Backend(error.to_string())
}
