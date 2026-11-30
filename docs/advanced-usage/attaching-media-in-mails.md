---
title: Attaching media in mails
weight: 9
---

`attachment` returns the real `laravel::mail::Attachment` backed by a named disk, for use in your application's native mailable:

```rust
let attachment = library.attachment(&media, "")?;
let thumbnail = library.attachment(&media, "thumb")?;
```

The framework reads storage when sending. No stand-in MIME writer remains. Framework 0.1.0 does not have SMTP delivery; choose a real supported transport in the application. This package does not implement or simulate mail delivery.
