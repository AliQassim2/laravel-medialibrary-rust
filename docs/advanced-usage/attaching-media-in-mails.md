---
title: Attaching media in mails
weight: 9
---

Use `attachment` to attach a media file to a mail:

```rust
let invoice = library.get_first_media(&your_model, "invoice")?.unwrap();
let mut attachment = library.attachment(&invoice, "")?;
attachment.write_mime(&mut message)?;
```

`write_mime` writes the attachment's headers and base64 body. Your mail library supplies the message envelope and sends the mail. Use `write_base64` when it already handles the MIME headers.

## Using conversions as attachments

You can pass the name of a conversion to `attachment` to get an attachable conversion back.

```rust
let media_item = library.get_first_media(&your_model, "images")?.unwrap();
let mut thumbnail_attachment = library.attachment(&media_item, "thumbnail")?;
thumbnail_attachment.write_mime(&mut message)?;
```

## Customizing the attachment

The attachment uses the file's name and MIME type. Change the returned attachment's `file_name` or `content_type` before passing it to your mail library.
