# Media Library v1 parity

The [compatibility inventory](COMPATIBILITY.md) records the PHP reference revision,
implemented behavior, safety differences and verification limits. It remains the
detailed comparison for this package.

Rust uses explicit repositories, typed model references and fallible strategy
traits instead of PHP inheritance, facades and dynamic dispatch. The guides keep
the PHP documentation's structure and examples; test fixtures stay outside the
published examples. The `main` branch is documented as v1.

Additional lifecycle guarantees covered by regression tests:

- Disk ingestion skips source deletion when the source disk and key are already
  the new original's destination. Other disk moves still delete their source.
- Responsive-image generation advances `updated_at`, including repeated work
  within one clock tick, so versioned URLs change after regeneration.
- Both database-outbox and external-queue workers reject execution inside an
  application transaction before reserving a job. External acknowledgement cannot
  be rolled back with application data.

These guarantees do not make SQL and disk operations atomic. Applications still
need the reconciliation and retry policies described in the compatibility inventory.
