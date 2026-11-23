use crate::{Error, Result};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
};

pub struct Request<'a> {
    pub method: String,
    pub target: String,
    pub headers: BTreeMap<String, String>,
    pub body: &'a mut dyn Read,
}

pub struct Upload {
    pub file_name: String,
    pub content_type: Option<String>,
    pub reader: Box<dyn Read + Send>,
}

pub struct Response {
    pub status: u16,
    pub headers: BTreeMap<String, String>,
    pub body: Box<dyn Read + Send>,
}

impl Response {
    pub fn new(status: u16, body: impl Read + Send + 'static) -> Self {
        Self {
            status,
            headers: BTreeMap::new(),
            body: Box::new(body),
        }
    }
    pub fn header(mut self, name: &str, value: &str) -> Result<Self> {
        if name.is_empty()
            || !name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            || value.contains(['\r', '\n', '\0'])
        {
            return Err(Error::Invalid("invalid HTTP header".into()));
        }
        self.headers.insert(name.to_ascii_lowercase(), value.into());
        Ok(self)
    }
    pub fn write_body(&mut self, output: &mut dyn Write) -> std::io::Result<u64> {
        std::io::copy(&mut self.body, output)
    }
}

pub struct Attachment {
    pub file_name: String,
    pub content_type: String,
    pub body: Box<dyn Read + Send>,
}

impl Attachment {
    pub fn write_mime(&mut self, output: &mut dyn Write) -> std::io::Result<u64> {
        if self.file_name.contains(['\r', '\n', '\0'])
            || !self
                .content_type
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"/-+.".contains(&byte))
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "invalid attachment headers",
            ));
        }
        let encoded: String = self
            .file_name
            .bytes()
            .map(|byte| {
                if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                    (byte as char).to_string()
                } else {
                    format!("%{byte:02X}")
                }
            })
            .collect();
        write!(
            output,
            "Content-Type: {}\r\nContent-Disposition: attachment; filename*=UTF-8''{encoded}\r\nContent-Transfer-Encoding: base64\r\n\r\n",
            self.content_type
        )?;
        let size = self.write_base64(output)?;
        output.write_all(b"\r\n")?;
        Ok(size)
    }
    pub fn write_base64(&mut self, output: &mut dyn Write) -> std::io::Result<u64> {
        const ALPHABET: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut total = 0;
        let mut column = 0;
        loop {
            let mut input = [0u8; 3];
            let mut count = 0;
            while count < input.len() {
                match self.body.read(&mut input[count..]) {
                    Ok(0) => break,
                    Ok(read) => count += read,
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(error) => return Err(error),
                }
            }
            if count == 0 {
                break;
            }
            if column == 76 {
                output.write_all(b"\r\n")?;
                column = 0;
            }
            let encoded = [
                ALPHABET[(input[0] >> 2) as usize],
                ALPHABET[(((input[0] & 3) << 4) | (input[1] >> 4)) as usize],
                if count > 1 {
                    ALPHABET[(((input[1] & 15) << 2) | (input[2] >> 6)) as usize]
                } else {
                    b'='
                },
                if count > 2 {
                    ALPHABET[(input[2] & 63) as usize]
                } else {
                    b'='
                },
            ];
            output.write_all(&encoded)?;
            total += count as u64;
            column += 4;
        }
        Ok(total)
    }
}
