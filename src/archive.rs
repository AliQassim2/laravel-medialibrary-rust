use crate::{
    Error, Media, Result,
    storage::{FileNamer, validate_file_name, validate_path},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Cursor, Read, Write},
    sync::mpsc::{Receiver, SyncSender, sync_channel},
};

pub(crate) fn names(media: &[Media], namer: &dyn FileNamer) -> Result<Vec<String>> {
    let mut counters = BTreeMap::new();
    let mut used = BTreeSet::new();
    let mut names = Vec::new();
    for media in media {
        let file = namer.download_file_name(media);
        validate_file_name(&file)?;
        let prefix = media
            .get_custom_property("zip_filename_prefix")
            .map(|value| {
                value
                    .as_str()
                    .ok_or_else(|| Error::Invalid("ZIP prefix must be a string".into()))
            })
            .transpose()?
            .unwrap_or("");
        if !prefix.is_empty() {
            validate_path(prefix.trim_end_matches('/'))?;
        }
        let prefix = prefix.trim_end_matches('/');
        let original = if prefix.is_empty() {
            file.clone()
        } else {
            format!("{prefix}/{file}")
        };
        let count = counters.entry(original.clone()).or_insert(0usize);
        let mut name = original.clone();
        while !used.insert(name.clone()) {
            *count += 1;
            let (stem, extension) = file
                .rsplit_once('.')
                .map(|(stem, extension)| (stem, format!(".{extension}")))
                .unwrap_or((&file, String::new()));
            name = format!("{stem} ({count}){extension}");
            if !prefix.is_empty() {
                name = format!("{prefix}/{name}");
            }
        }
        names.push(name);
    }
    Ok(names)
}

pub(crate) fn write(
    entries: impl IntoIterator<Item = (String, Result<Box<dyn Read + Send>>)>,
    output: impl Write,
    options: zip::write::SimpleFileOptions,
) -> Result<()> {
    let mut archive = zip::ZipWriter::new_stream(output);
    for (name, reader) in entries {
        archive.start_file(name, options.large_file(true))?;
        std::io::copy(&mut reader?, &mut archive)?;
    }
    archive.finish()?;
    Ok(())
}

pub(crate) fn stream(
    entries: Vec<(String, Box<dyn Read + Send>)>,
    options: zip::write::SimpleFileOptions,
) -> Box<dyn Read + Send> {
    let (sender, receiver) = sync_channel(8);
    std::thread::spawn(move || {
        let result = write(
            entries.into_iter().map(|(name, reader)| (name, Ok(reader))),
            PipeWriter(sender.clone()),
            options,
        );
        let _ = sender.send(
            result
                .map(|()| Vec::new())
                .map_err(|error| std::io::Error::other(error.to_string())),
        );
    });
    Box::new(PipeReader {
        receiver,
        chunk: Cursor::new(Vec::new()),
        complete: false,
    })
}
struct PipeWriter(SyncSender<std::io::Result<Vec<u8>>>);
impl Write for PipeWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        for chunk in bytes.chunks(65536) {
            self.0.send(Ok(chunk.to_vec())).map_err(|_| {
                std::io::Error::new(std::io::ErrorKind::BrokenPipe, "ZIP response was closed")
            })?;
        }
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
struct PipeReader {
    receiver: Receiver<std::io::Result<Vec<u8>>>,
    chunk: Cursor<Vec<u8>>,
    complete: bool,
}
impl Read for PipeReader {
    fn read(&mut self, output: &mut [u8]) -> std::io::Result<usize> {
        if output.is_empty() || self.complete {
            return Ok(0);
        }
        loop {
            let size = self.chunk.read(output)?;
            if size > 0 {
                return Ok(size);
            }
            match self.receiver.recv() {
                Ok(chunk) => {
                    let chunk = chunk?;
                    if chunk.is_empty() {
                        self.complete = true;
                        return Ok(0);
                    }
                    self.chunk = Cursor::new(chunk);
                }
                Err(_) => {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::UnexpectedEof,
                        "ZIP worker stopped before finishing",
                    ));
                }
            }
        }
    }
}
