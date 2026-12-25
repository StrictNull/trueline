# Ways to write a theme

Every folder is a very small app that writes its theme in another way. `render/test/adopt.test.mjs` runs `trueline init` on a copy of each, builds the copy and the original with the real Tailwind, and compares every element in a browser. Nothing may look different.

To add one, make a folder with `src/index.css` and `src/App.tsx`. The test gives it a `package.json`, React and Tailwind. It is shown as it is and with the class `dark` on `<html>`. For anything else, add a `states.json`:

```json
[
  { "name": "light" },
  { "name": "dark on a phone", "html": "data-theme=\"dark\"", "width": 390, "media": { "prefers-color-scheme": "dark" } }
]
```

| Field | Contents |
|---|---|
| `name` | What to call it when something is wrong |
| `html`, `body` | Attributes for these two elements |
| `media` | What the browser says about the settings of the visitor |
| `width` | Of the window, 1280 when it is left out |
| `script` | Runs in the page before it is looked at |

Run it with `cd render && node --test test/adopt.test.mjs`. `TRUELINE_PROGRAM=<path>` tests another build of the program.
