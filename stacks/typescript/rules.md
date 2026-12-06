# TypeScript and JavaScript

Biome formats and lints. The TypeScript compiler checks types with its strictest settings. These are the choices they cannot make.

- Use pnpm and keep its lockfile in the repository. Node comes from mise at the pinned version.
- Write TypeScript, not plain JavaScript, for anything that lives longer than a day.
- Never use `any`. Parse outside data at the edge with a schema and trust the types inside.
- Prefer the platform and the standard library. Add a package only when it saves real work.
- Keep side effects at the edges and keep the rest as plain functions.
- Write the test first with Vitest, next to the code it tests.
