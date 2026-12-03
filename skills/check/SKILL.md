---
name: check
description: Run just check, show only the failures, record the result and state the label. Use when the owner types /check or asks whether the work passes.
---

# Check

1. Run `just check` as the whole command and nothing else, so the result is recorded.
2. Show only the failing lines, each as `path:line message` with what to do next.
3. When it passes, say the current files are Verified.
4. When it fails, say they are Unverified and name the failing checks.
5. Fix nothing unless the owner asked for a fix.
