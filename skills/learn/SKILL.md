---
name: learn
description: Turn a PDF or text source into a source note with page markers, key claims and a bibliography entry. Use when the owner shares a reading, a paper or course notes to learn from.
---

# Learn

Follow the learning pack rules in `rules/packs/learning.md`.

1. Extract the text with page markers.
   - For a PDF run `uv run --no-project --with pypdf==7.0.1 python ~/.claude/skills/learn/extract_pdf.py FILE`.
   - The output has one `## Page N` heading per page. Keep those headings.
2. Save the note in the vault as `Sources/<short-name>.md`. Put the extracted text under a final heading named Text.
3. Above the text, list the key claims. Give each one its page.
4. Check every quote you list before you show it.
   - Run `python3 ~/.cervello/releases/current/src/cervello/sources.py check NOTE PAGE "QUOTE"`.
   - No output means the quote is on that page. Any output means fix the citation or drop the quote.
5. Add one entry to `Sources/refs.bib`.
6. Never invent a claim, a page or a quote.
