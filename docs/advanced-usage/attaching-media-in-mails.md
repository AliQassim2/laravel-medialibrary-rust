---
title: Attaching media in mails
weight: 9
---

Use `attachment` to attach a media file to a mail:

```rust
use spatie_medialibrary::{MediaLibrary, Media, Result};

fn attach(library: &MediaLibrary<'_>, media: &Media, message: &mut dyn std::io::Write) -> Result<()> {
    let mut attachment = library.attachment(media, "")?;
    attachment.write_mime(message)?;
    Ok(())
}
```

`write_mime` writes the attachment's headers and base64 body. Your mail library supplies the message envelope and sends the mail. Use `write_base64` when it already handles the MIME headers.

## Using conversions as attachments

Pass a conversion name to attach the converted file: `library.attachment(&media, "thumbnail")?`.

## Customizing the attachment

The attachment uses the file's name and MIME type. Change the returned attachment's `file_name` or `content_type` before passing it to your mail library.
