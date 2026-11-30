---
title: Ordering media
weight: 6
---

This package has a built-in feature to help you order the media in your project. By default, all inserted media items are arranged in order by their time of creation (from the oldest to the newest) using the `order_column` column of the `media` table.

You can easily reorder a list of media by calling `set_new_order`:

```rust
library.set_new_order(&your_model, &[id], 10).await?;
```

The first ID gets the starting order, the next gets that order plus one, and so on. Media not listed keep their current order.

Of course, you can also manually change the value of the `order_column`.

```rust
media.order_column = 10;
library.save(&mut media).await?;
```
