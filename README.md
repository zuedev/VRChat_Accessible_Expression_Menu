# Accessible Expression Menu

A desktop window that does the job of VRChat's expression menu, for people who
find the in-game radial menu hard to use. It talks to VRChat only through its
official OSC and OSCQuery support.

**Status: milestone 1.** The app finds VRChat and flips one Bool parameter. It
has not been confirmed against VRChat yet. See [the milestone 1 test](docs/milestone-1-test.md).

Not affiliated with VRChat Inc.

## Layout

| Path | Contents |
| --- | --- |
| `app/ui/` | Interface in plain HTML, CSS and JavaScript, with no build step |
| `app/src-tauri/` | Rust core: VRChat connection, state and window behaviour |
| `schema/` | Config format and shared test files, used from milestone 2 |

## Build

You need [Rust](https://rustup.rs), [Node.js](https://nodejs.org) for the Tauri
command line, and [Tauri's system requirements](https://v2.tauri.app/start/prerequisites/).

```sh
cd app
npx @tauri-apps/cli@2 build
```

The program is written to `app/src-tauri/target/release/`, and installers to
`bundle/` inside it.

## Try it without VRChat

From `app/src-tauri/`, run the stand-in, then start the app and use `TestToggle`:

```sh
cargo run --example fake_vrchat
```

## Licence

[Unlicense](LICENSE). Dependencies keep their own licences.
