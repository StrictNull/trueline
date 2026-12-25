# Trueline

Trueline makes AI agents follow your design. It puts a design system in your app that agents build with and people adjust. That is four things in an app with React and Tailwind, as files the app owns:

- **Tokens:** the named colours, sizes and fonts of the design.
- **Contracts:** a short file for each component that says what it must do.
- **Components:** 40 of them, ready to copy and change. They need Tailwind 4.
- **Instructions:** what an agent needs to know, in `AGENTS.md` and `DESIGN.md`.

`trueline check` then finds code that does not follow the design, and part of what makes an app hard to use for people. Other platforms, such as SwiftUI, Compose and Flutter, get the same tokens as code.

[Why these design rules](website/src/content/docs/design-rules.mdx) explains the design advice, with its sources.

## Use it in an app

You need Node 20 or later, or Bun, and an app with React and Tailwind.

```bash
npm install --save-dev @strictnull/trueline
npx trueline init
npx trueline add button field input
npx trueline check
```

`init` starts from the colours and sizes that the app has. See what it would do first with `npx @strictnull/trueline init --dry-run`.

This is version 0.1, so the files and commands can still change.

## Try it from this repository

You need [Rust](https://rustup.rs). Run this in the root of the repository:

```bash
cargo build -p trueline
```

Then use it in an app. This one is a copy of an empty test app, next to the repository:

```bash
cp -R fixtures/empty ../my-app
cd ../my-app
../trueline/target/debug/trueline init
../trueline/target/debug/trueline add button field input
../trueline/target/debug/trueline check
```

`fixtures/shop` is a small app with colours and a few problems of its own, and `fixtures/tailwind3` is one on Tailwind 3. `trueline --help` lists every command.

`trueline check --render` opens the components in a real browser. It needs Node 22 or newer, the packages of the app, and this once in the repository:

```bash
cd render
bun install
npx playwright install chromium
```

## Run the website

The website has the docs, a page for each component and the editor. It needs [Bun](https://bun.sh). The editor also needs Rust 1.100.0 with WebAssembly, which you get from rustup:

```bash
rustup toolchain install 1.100.0 --profile minimal --target wasm32-unknown-unknown
cd website
bun install
bun run engine
bun run dev
```

Open http://localhost:5200.

`bun run build` builds the engine first when it is missing. Cloudflare serves the result, as `website/wrangler.jsonc` says: the root directory is `website`, the build command is `bun run build` and the deploy command is `npx wrangler deploy`.

## Run the tests

Start each of these in the root of the repository:

```bash
cargo test                    # the program and its rules
(cd render && npm test)       # everything that needs a browser, about two minutes
(cd website && bun run check) # the website follows its own design
```

## What is where

| Folder | Contents |
|---|---|
| `crates/` | The program in Rust: tokens, contracts, the check, recipes, exporters and commands |
| `contracts/` | One YAML file for each component |
| `adapters/react-tailwind/` | The components, an example of each, and whole pages made of them |
| `templates/` | The tokens and the texts for agents that `trueline init` starts from |
| `render/` | The checks that open components and pages in a real browser |
| `website/` | The docs, the component pages and the editor |
| `npm/` | How the npm packages are built and published |
| `fixtures/` | Small apps for the tests |

The commands are in `crates/cli/src`:

| Folder | Contents |
|---|---|
| `commands/` | One file or folder for each command, called after it |
| `app/` | What the app has: its stylesheets, fonts, Tailwind config and names that are in use |
| `look/` | How the app looks: what its classes paint, and what every colour and size is for |
| `adopt/` | Turns that look into tokens |
| `design/` | The token files and settings of a project, and designs that projects share |

Tests of a file are at its end, or beside it in `tests.rs` when there are many. Tests that run the whole program are in `crates/cli/tests`, sorted by command and then by subject. A file of more than 800 lines, or a function of more than 200, is usually ready to be split.

There is more to read about [the browser checks](render/README.md), [the npm packages](npm/README.md), [contracts](contracts/README.md) and [the components](adapters/react-tailwind/README.md).

## Licence

[MIT](LICENSE), by StrictNull and the people who contribute.
