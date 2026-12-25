# Trueline

A design system that AI agents build with and people adjust.

Trueline installs into your project as files you own: design tokens, contracts that say how each component must work, the components themselves, and instructions for agents. A checker then compares your code with them. It finds colours and sizes that bypass the design, text that is hard to read and controls without a name.

The components and the checks are for React and Tailwind 4. An app on Tailwind 3 gets the same, except for the components.

The colours, sizes and fonts also become code for other platforms, such as SwiftUI, Compose, Flutter and React Native. `npx trueline export --list` shows them all.

[Documentation](https://trueline.strictnull.dev/docs)

## Start

Run these in the folder of your app.

```sh
npx trueline init
npx trueline add button field input
npx trueline check
```

With Bun, use `bunx trueline`. Node is not needed.

1. `init` keeps the look the app has. It puts your colours in `design/tokens`, and records the problems that are already there so that only new ones count.
2. `add` copies components into your project, each with its contract and an example.
3. `check` reads your code and changes nothing. It exits with 1 when something new is wrong, so it can run in CI.

To keep the same version for everyone, install it: `npm install --save-dev trueline`.

## What a finding looks like

```tsx
export const App = () => <p className="p-[13px] text-[#999999] bg-[#ffffff]">Hello</p>;
```

```text
src/App.tsx:1:40  raw-size  p-[13px]
      `13px` is not on the scale. Use a size token.
src/App.tsx:1:49  contrast-text  text-[#999999] on bg-[#ffffff]
      Text contrast is 2.84:1 in light mode and needs 4.5:1. (WCAG 1.4.3 AA)
      option: Darken the background, #323232 oklch(0.317 0.000 88.3) gives 4.50:1
      option: Darken the foreground, #767676 oklch(0.567 0.000 88.3) gives 4.54:1
```

`npx trueline check --json` gives the same to an agent or a script.

A clean check does not mean that the app is accessible. Each accessibility finding names the WCAG criterion it is about. Every run also lists what only a person can judge, such as focus order and clear labels.

## Check in a real browser

`--render` opens your components in a browser. It measures contrast as it is drawn, keyboard focus, sizes, and what happens on a small screen. It needs Node 22 or later, or Bun, and two packages that `trueline` does not install for you.

```sh
npm install --save-dev playwright axe-core
npx playwright install chromium
npx trueline check --render
```

An app without Vite also needs `vite` and `@tailwindcss/vite`.

## The engine in JavaScript

`trueline/engine` is the same engine as WebAssembly, for browsers and Node.

```js
import { loadEngine } from "trueline/engine";

const engine = await loadEngine();
const { css, notes } = engine.build({ brand: "#ffd400", radius: 24 });
```

## Where it runs

macOS on arm64 and x64, Linux on arm64 and x64 (glibc and musl), and Windows on x64. It needs Node 20 or later, or Bun.

The program comes in a small package for each system, such as `@strictnull/trueline-linux-x64`. npm and Bun install the right one. No script runs when you install. If you see that a package is missing, install again without `--omit=optional`.

## Licence

{{license}}, copyright StrictNull and Trueline contributors. The program has code from other projects in it. Their licences are in `THIRD-PARTY-NOTICES.txt`.
