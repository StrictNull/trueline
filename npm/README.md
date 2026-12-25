# The npm packages

People install one package, `@strictnull/trueline`. The command it gives them is `trueline`. It holds a small launcher and the rendered checks. The program itself comes in one package per system, such as `@strictnull/trueline-darwin-arm64`. They are listed as optional dependencies, so npm and Bun install the one that fits. Nothing runs during the install.

| File | What it is |
|---|---|
| `build.mjs` | Puts the packages together in `npm/dist` and packs them. The list of systems is at the top |
| `notices.mjs` | Collects the licence texts of the code from others in the program. The package of each system gets them as `THIRD-PARTY-NOTICES.txt` |
| `notices/` | Texts that Cargo cannot give: Rust itself, Tailwind, musl, MinGW-w64 and Oxc |
| `trueline/` | The main package as it is in the repository. `build.mjs` adds the version, the licence and the dependencies |
| `trueline/README.md` | The page people see on npmjs.com |

The version and the licence come from `Cargo.toml` in the root. Change them there and nowhere else.

## Build for this computer

You need Node 22 or later, npm, and rustup with Rust 1.100.0. The commands in this file start from the root of the repository.

```sh
rustup toolchain install 1.100.0 --profile minimal
node npm/build.mjs
```

It ends with the size of each package and of its parts.

## Build for every system from a Mac

This needs Xcode's command line tools, and Zig as the compiler and linker for the other systems.

```sh
brew install zig cargo-zigbuild
rustup target add --toolchain 1.100.0 aarch64-apple-darwin x86_64-apple-darwin \
  aarch64-unknown-linux-musl x86_64-unknown-linux-musl x86_64-pc-windows-gnu

# Homebrew's Rust only knows this Mac, so name the one from rustup.
export RUSTC=$(rustup which --toolchain 1.100.0 rustc)
# Keeps the path of your home folder out of the programs.
export RUSTFLAGS="--remap-path-prefix=$HOME/.cargo=/cargo --remap-path-prefix=$PWD=/trueline"
for t in aarch64-apple-darwin x86_64-apple-darwin; do
  rustup run 1.100.0 cargo build --release -p trueline --target $t
done
for t in aarch64-unknown-linux-musl x86_64-unknown-linux-musl x86_64-pc-windows-gnu; do
  rustup run 1.100.0 cargo zigbuild --release -p trueline --target $t
done
unset RUSTFLAGS

node npm/build.mjs --all
```

`--all` builds no programs. It takes them from `target/<system>/release` and says which are missing. It cannot see how old they are, so build all five again for each version. It stops when a program has the path of your home folder in it.

The Linux programs are static. The same file runs with glibc (Debian, Ubuntu) and with musl (Alpine). That is why those packages have no `libc` field: with one, npm would refuse a system that works.

## Build in CI

This is for GitHub Actions. It has not been run yet.

```yaml
name: Release
on:
  push:
    tags: ["v*"]
permissions:
  contents: read
jobs:
  build:
    strategy:
      matrix:
        include:
          - { triple: aarch64-apple-darwin, os: macos-latest, build: build }
          - { triple: x86_64-apple-darwin, os: macos-latest, build: build }
          - { triple: aarch64-unknown-linux-musl, os: ubuntu-latest, build: zigbuild }
          - { triple: x86_64-unknown-linux-musl, os: ubuntu-latest, build: zigbuild }
          - { triple: x86_64-pc-windows-gnu, os: ubuntu-latest, build: zigbuild }
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v6
      - run: rustup toolchain install 1.100.0 --profile minimal --target ${{ matrix.triple }}
      - if: matrix.build == 'zigbuild'
        run: pip3 install --user --break-system-packages ziglang cargo-zigbuild
      - run: RUSTFLAGS="--remap-path-prefix=$HOME/.cargo=/cargo --remap-path-prefix=$PWD=/trueline" cargo +1.100.0 ${{ matrix.build }} --release --locked -p trueline --target ${{ matrix.triple }}
      - uses: actions/upload-artifact@v4
        with:
          name: ${{ matrix.triple }}
          path: target/${{ matrix.triple }}/release/trueline*
  publish:
    needs: build
    runs-on: ubuntu-latest
    permissions:
      contents: read
      id-token: write
    steps:
      - uses: actions/checkout@v6
      - uses: actions/setup-node@v6
        with: { node-version: 24, registry-url: "https://registry.npmjs.org" }
      - uses: actions/download-artifact@v4
        with: { path: artifacts }
      - run: for t in artifacts/*; do mkdir -p "target/$(basename "$t")/release" && cp "$t"/trueline* "target/$(basename "$t")/release/"; done
      - run: rustup toolchain install 1.100.0 --profile minimal
      - run: npm install --global npm@^11.15.0
      - run: node npm/build.mjs --all
      - run: for f in ./npm/dist/strictnull-trueline-[a-z]*.tgz; do npm publish "$f" --access public; done
      - run: npm publish ./npm/dist/strictnull-trueline-[0-9]*.tgz --access public
```

## Try it before you publish

Install the files in an app. Give the package for your system as well, because it is not on npm yet.

```sh
cd /path/to/an/app
npm install --save-dev /path/to/trueline/npm/dist/strictnull-trueline-0.1.1.tgz /path/to/trueline/npm/dist/strictnull-trueline-darwin-arm64-0.1.1.tgz
npx trueline --version
npx trueline init --dry-run
npx trueline check
```

With Bun, use `bun add --dev` with the same two files, and `bunx trueline`.

For every app on this computer, install the two files with `npm install --global`. Then `trueline`, `npx trueline` and `bunx trueline` work in any folder. Take it out again with `npm uninstall --global @strictnull/trueline @strictnull/trueline-darwin-arm64`.

Try the Linux programs in a container. The first line is Alpine (musl), the second Debian (glibc). Use `--platform linux/amd64` and `x86_64` for the other processor.

```sh
program=$PWD/target/aarch64-unknown-linux-musl/release/trueline
docker run --rm --platform linux/arm64 -v "$program:/trueline:ro" node:20-alpine /trueline --version
docker run --rm --platform linux/arm64 -v "$program:/trueline:ro" node:20-slim /trueline --version
```

Try the Windows program on a Windows computer.

## Publish the first version

A published version can never be changed, and trusted publishing only works for a package that exists. So the first version goes out by hand.

1. Check that `LICENSE` in the root has the right name in it. `build.mjs` copies it into every package.
2. Check that you may publish under `@strictnull`: `npm org ls strictnull` shows your name. A name without an organisation can be refused when it looks like another one, and `npm publish --dry-run` does not tell you.
3. Build for every system, run `node npm/build.mjs --all`, and try the result.
4. Check that `repository` in `npm/trueline/package.json` is the public address. npmjs.com links to it.
5. Turn on two-factor authentication on npmjs.com, and run `npm login`.
6. Publish the five programs first. Someone who installs `@strictnull/trueline` before they are there gets no program.

   ```sh
   for f in ./npm/dist/strictnull-trueline-[a-z]*.tgz; do npm publish "$f" --access public; done
   ```

7. Publish the main package: `npm publish ./npm/dist/strictnull-trueline-0.1.1.tgz --access public`
8. Run `npx @strictnull/trueline --version` and `bunx @strictnull/trueline --version` in an empty folder.

If a step fails halfway, fix it and publish only what is missing. If something that is out is wrong, raise the version and publish all six again.

## Publish the next versions

Raise `version` in `Cargo.toml`. All six packages always have the same version. Then choose one of these.

**Trusted publishing.** CI proves to npm which project it is, so there is no secret to keep. This is the better choice. It needs GitHub's own runners, npm 11.15 or later and Node 22.14 or later.

1. Add the CI file above as `.github/workflows/release.yml`.
2. Connect all six packages:

   ```sh
   for p in trueline @strictnull/trueline-{darwin-arm64,darwin-x64,linux-arm64,linux-x64,win32-x64}; do
     npm trust github $p --repo StrictNull/trueline --file release.yml --allow-publish
     sleep 2
   done
   ```

3. Push a tag within two days. A connection that is not used by then expires, and you have to make it again.

**A token.** Make a granular token on npmjs.com with "Read and write (stage only)", and give it to CI as `NODE_AUTH_TOKEN`. In the CI file, leave out `id_tokens`, add a line that writes `//registry.npmjs.org/:_authToken=${NODE_AUTH_TOKEN}` to `~/.npmrc`, and use `npm stage publish` instead of `npm publish`. The versions then wait for you. Approve them with `npm stage list` and `npm stage approve <id>`, the five programs first. Tokens that publish directly without a second factor stop working in January 2027.
