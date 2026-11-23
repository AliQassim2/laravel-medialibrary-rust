#!/usr/bin/env python3
"""Check local documentation links, frontmatter and executable-guide coverage."""
from pathlib import Path
import re

root = Path(__file__).resolve().parents[1]
library = (root / "src/lib.rs").read_text()
pages = list((root / "docs").rglob("*.md"))
for page in [root / "README.md", root / "COMPATIBILITY.md", *pages]:
    text = page.read_text()
    assert text.count("```") % 2 == 0, f"unbalanced fences: {page}"
    if page in pages:
        assert text.startswith("---\n") and "\ntitle:" in text.split("---")[1], page
        if "```rust" in text:
            assert page.relative_to(root).as_posix() in library, f"missing doctest: {page}"
    for target in re.findall(r"\]\(([^)]+)\)", text):
        if ":" in target or target.startswith("#"):
            continue
        assert (page.parent / target.split("#")[0]).exists(), f"broken link: {page}: {target}"
print(f"Checked {len(pages)} guide pages, local links and executable Markdown coverage")
