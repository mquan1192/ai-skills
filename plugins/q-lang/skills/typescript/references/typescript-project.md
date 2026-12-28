Checked with TypeScript 6.0.3 and Node 26.15 on Windows, 2026-12-28, with small samples. Not checked with 7.x, except the last line of section 2. A line marked (advice) was not run.

# TypeScript: changes to the whole project

Four jobs in which the check can stay green although something is wrong: turn on `strict`, go up to 6.0, split a project with references, ship the types of a package. Section 5 is for code that Node runs as `.ts`. A project rule wins over this file.

## Contents

1 Turn on `strict` · 2 Errors after going up to 6.0 · 3 Project references · 4 Types of a package · 5 Node runs `.ts` files · 6 Report · 7 Source

## 1. Turn on `strict` in an existing project

1. List every config first: the `extends` chain, `references`, each `tsconfig.*.json`, the config of the test runner. A test config with its own `"strict": false` hides its errors while the root is green.
2. Set `"strict": true` in the shared base, and remove what overrides it. A single flag wins over `strict`: with `"strictNullChecks": false` beside it, a possible `null` is not reported.
3. Prove that a config covers a folder: put `export const probe: string = 1;` into one test file and run the project's type check. No TS2322 means that nobody checks that folder. Remove the line.
4. Repair the types (advice): name the shape, narrow at the edge, give `null` a real branch. Do not get to green with a new `any`, `as`, `!`, `@ts-…` comment, lint exception, `exclude` entry or a looser second config. Where one is the only way, write the reason on the same line.
5. A type repair does not change the program. When the config can emit, build before and after into two temporary folders and compare the `.js` files: `npx --no-install tsc -p <config> --noEmit false --outDir <folder>`. A difference is a change of behaviour: make it its own step, with a test.

A large project can turn on one flag at a time, `noImplicitAny` first (advice). Say in the report that `strict` is not reached yet.

## 2. Errors after going up to 6.0

| Code | Meaning | Do |
|---|---|---|
| TS7006 and others in a project without `strict` | `strict` is now on by default | Do not mix two jobs: ask whether to write `"strict": false` for now or to do section 1 first |
| TS2591, TS2593 | `types` is empty by default: `process` or `describe` is unknown | Add `node` or the test runner to `types`; the `@types` package must be installed |
| TS5011 | `outDir` without `rootDir`; the files now land in `dist/src/` | Set `rootDir`, then look at the output folder |
| TS2882 | `import "./page.css"` is checked now | The bundler's client types, or a `.d.ts` file with `declare module "*.css";` |
| TS5101, TS5107 | An option that 7 drops: `baseUrl`, `outFile`, `downlevelIteration`, `moduleResolution: node10`, `module: amd`, `target: es5`, `esModuleInterop: false`, `alwaysStrict: false` | Replace it. `"ignoreDeprecations": "6.0"` only buys time. For `outFile` and `amd` ask: the project needs a bundler |
| TS5102, TS5108 | An option that is gone: `out`, `charset`, `keyofStringsOnly`, `importsNotUsedAsValues`, `preserveValueImports`, `target: es3` | Remove it; `verbatimModuleSyntax` replaces the two import options |
| TS5090 | `paths` without `baseUrl` | Start each target with `./`: `"@/*": ["./src/*"]` |
| TS5110 | `moduleResolution: nodenext` with another `module` | Set `"module": "nodenext"` alone |
| TS2307 on `pkg/lib/x` | The new resolution obeys `exports` of the package | Import the name from a public entry of `exports`. Do not go back to the old resolution and do not copy the type |
| TS2349 after `import * as x` | `esModuleInterop` is always on | `import x from "x"` |
| TS1543, TS2880 | JSON import under `nodenext`; `assert` is gone | `import c from "./c.json" with { type: "json" }` |

TypeScript 7 beside a tool that needs the old API, after the user agrees to install packages: in `devDependencies`, `"typescript": "npm:@typescript/typescript6@^6.0.2"` for the tools and `"@typescript/native": "npm:typescript@^7.0.2"` for the command. Run on Linux with npm 10.9 and Node 22.24: `npx --no-install tsc -v` prints 7.1.2, `tsc6 -v` prints 6.0.3, and typed lint with typescript-eslint 8.77.0 and ESLint 10.17.0 works; with TypeScript 7.1.2 alone that lint stops with an error.

## 3. Project references

- `include`, `outDir` and `rootDir` in a shared base belong to the folder of the base. With `"include": ["src"]` there, the check reads the wrong `src` and can end with 0. Use `${configDir}`:

```json
{
  "compilerOptions": {
    "composite": true,
    "rootDir": "${configDir}/src",
    "outDir": "${configDir}/dist"
  },
  "include": ["${configDir}/src"]
}
```

- Include the folder, not `src/**/*.ts`: that pattern leaves out `.tsx`, `.mts` and `.cts` files.
- See what a config really reads: `npx --no-install tsc -p <config> --listFilesOnly`.
- TS6307 and TS6059 on a file of another package: add that package to `references`. Do not raise `rootDir`, include `../` or exclude the file.
- Run `tsc -b --verbose` twice. The second run says "up to date" for each project; if not, look for an output folder or a build-info file that two projects share (advice).
- Call `tsc -b` from the script that the team and CI already use (advice). A new script that nobody calls checks nothing.

## 4. Types of a package

Only for a package that others install. Never publish it: stop after the check.

1. List every key of `exports`, not only `"."`. Each one needs a declaration file with the matching ending: `.js` with `.d.ts`, `.mjs` with `.d.mts`, `.cjs` with `.d.cts`. When `exports` exists, the top-level `types` field is not read under `nodenext`.

```json
{
  "exports": {
    ".": {
      "import": { "types": "./dist/index.d.mts", "default": "./dist/index.mjs" },
      "require": { "types": "./dist/index.d.cts", "default": "./dist/index.cjs" }
    },
    "./csv": { "types": "./dist/csv.d.mts", "default": "./dist/csv.mjs" }
  }
}
```

2. `tsc` does not copy a hand-written `.d.ts` file from `src` to `outDir`: copy it in the build, or turn it into a `.ts` file.
3. Check the packed file, not the source folder: `files` or `.npmignore` can drop a declaration. `npm pack --pack-destination <temporary folder>` works without a network, but runs the package's own `prepack` and `prepare` scripts.
4. Unpack it into `node_modules/<name>` of an empty project with `"module": "nodenext"`, `"strict": true` and `"skipLibCheck": false`, and import each entry. TS7016 names an entry or an inner file without types.

With `skipLibCheck: true` or `strict: false` the same gap gives no error: the import is silently `any`.

## 5. Node runs `.ts` files

- `"erasableSyntaxOnly": true` makes `tsc` report `enum` and parameter properties (TS1294). Without it `tsc` passes and Node stops with a syntax error.
- `"verbatimModuleSyntax": true` makes `tsc` ask for `import type` (TS1484). Without `type`, Node looks for a value that is not there.
- Imports that end in `.ts` need `allowImportingTsExtensions` with `noEmit`. When the project is also built to `.js`, use `rewriteRelativeImportExtensions` instead: `./x.ts` becomes `./x.js` in the output.

## 6. Report

Name the configs that were changed and checked, and any that were not. Give the number of `any`, `as`, `!`, `@ts-…` and `exclude` entries that the change added, with the reason for each. A check that could not run is not a pass.

## 7. Source

Ideas from [typescript-skills](https://github.com/microsoft/typescript-skills), MIT, Copyright (c) Microsoft Corporation, plugin 0.2.0, read on 2026-12-28. The sentences and samples are our own; no script of that project is included or needed.
