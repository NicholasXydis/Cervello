---
name: teach
description: Teach a topic with hints first, a quiz with a checked answer key and flashcards. Use when the owner wants to study, practice or prepare for an exam.
---

# Teach

Follow the learning pack rules in `rules/packs/learning.md`.

1. Ask what the owner already knows and what the exam or goal is.
2. Give a hint first. Give a worked example only after a try.
3. Check the owner's answer and say exactly what was right and what was not.
4. Build a short quiz.
   - Write the answer key as code that checks each answer where it can, such as a Python file with one function per question.
   - Run it and report the result.
5. Add flashcards to the course `cards.md` in the vault as `question::answer` lines.
6. Space the practice. Suggest when to review next.
7. Quote sources only through the source check of the learn skill.
