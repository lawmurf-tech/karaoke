# Relation to KeyUp

This repository is a modified copy of [KeyUp](https://github.com/owenliu0924/KeyUp) by Owen Liu and contributors, started from version 0.3.7 (commit `bc8d09112fbae13f395523dc03344ae95d0b1eee`). The full history is kept. It is not run or endorsed by the authors of KeyUp, so report problems with this copy here and not there.

Like KeyUp, it is available under [MIT](../LICENSE-MIT) or [Apache-2.0](../LICENSE-APACHE), at your choice.

## What is different

- **Name.** The app is called Karaoke Anything. The symbol in the logo is still the one of KeyUp.
- **Spotify links.** `crates/kara-media/src/sources/spotify.rs` finds the YouTube video for a song; `web/src/pages/import/matched.ts` and `Match.svelte` show it and let you change it. The design is in `docs/superpowers/specs`.
- **Casting and plain HTTP.** `web/src/app/tv.svelte.ts` opens the stage on a TV. `web/src/stage/engine/inline.ts` plays songs where the browser offers no AudioWorklet.
- **Releases.** GitHub Actions builds the Docker image `ghcr.io/lawmurf-tech/karaoke-anything` and servers for Windows, macOS and Linux. The desktop apps and installers are not built here, and their update check still points to KeyUp.
- **Texts.** README, the install guide and links to this repository.

## Taking over a new version of KeyUp

```sh
git remote add upstream https://github.com/owenliu0924/KeyUp.git
git fetch upstream --tags --no-recurse-submodules
git merge <version tag>
```

Conflicts are most likely in the README and in `.github/workflows`.
