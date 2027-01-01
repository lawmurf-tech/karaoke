# Karaoke on KeyUp Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Our own hostable copy of KeyUp that also accepts Spotify track links.

**Architecture:** `kara-media` gains a `spotify` module that turns a track link into a ranked YouTube `SearchHit` during `Sources::resolve`. The hit carries the Spotify details in a new optional field. The web app sends those details as the import's title and artist. Import, separation, library and queue code do not change.

**Tech Stack:** Rust (KeyUp workspace), Svelte 5 and TypeScript, pnpm, Docker, GitHub Actions.

**Spec:** `docs/superpowers/specs/2027-01-01-keyup-spotify-design.md`

## Global Constraints

- Base version: KeyUp `v0.3.7`, commit `bc8d09112fbae13f395523dc03344ae95d0b1eee`.
- Never fetch a pasted Spotify address; build it from the 22-character id.
- Never download audio from Spotify.
- `known_site` also guards imports and remote computers, so do not add Spotify to it.
- Keep `LICENSE-MIT`, `LICENSE-APACHE` and the credit to KeyUp.
- Keep changes to existing KeyUp files small, so that later versions merge.
- Interface text goes in all four languages in `web/src/lib/i18n`. Say in the commit message that the non-English text was machine-written.
- Follow `CONTRIBUTING.md`: `cargo fmt`, `clippy -D warnings`, `pnpm format`, `pnpm check`.
- Tests use no real network. Commit no songs or real lyrics.
- Do not push tags, publish images or change the repo's visibility without the owner's yes.

## Review Focus

1. Several Spotify links pasted at once, or mixed with YouTube links: each gives one song, in order (Task 2).
2. A Spotify link and its YouTube match pasted together: one song, not two (Task 2).
3. Titles with non-Latin text, or HTML entities in Spotify's page: read and shown correctly (Task 2).
4. A guest sending a Spotify address straight to the import API: refused clearly, never passed to yt-dlp (Task 3).
5. Changing the video after the song was marked as already in the library: the mark follows the new video (Task 4).

---

### Task 1: Bring in KeyUp and prove it works here

Nothing else starts until this passes. If KeyUp does not work on this PC, stop and report.

**Files:** merge of KeyUp; modify `README.md`, `.github/workflows/build.yml`, `.github/workflows/docker.yml`

- [ ] **Step 1:** Ask the owner before installing Rust (`winget install Rustlang.Rustup`) and pnpm (`npm install -g pnpm@12`). Node 26 and the C++ build tools are already installed.
- [ ] **Step 2:** Add the remote and merge without rewriting our history. On the `README.md` conflict, take KeyUp's for now.

```bash
git remote add upstream https://github.com/owenliu0924/KeyUp.git
git fetch upstream --no-tags main
git merge --allow-unrelated-histories --no-commit bc8d09112fbae13f395523dc03344ae95d0b1eee
```

- [ ] **Step 3:** Before committing, edit the workflows. In `build.yml`, keep only the `test` job and remove the tag trigger. In `docker.yml`, set `IMAGE: ghcr.io/lawmurf-tech/karaoke`. Confirm that `grep -rn owenliu0924 .github` shows only the issue template link, then remove that template.
- [ ] **Step 4:** Commit the merge: `chore: start from KeyUp v0.3.7`
- [ ] **Step 5:** Get a baseline. Once Rust has compiled, run these at the same time: `cargo test --workspace --locked`, and in `web`, `pnpm install --frozen-lockfile`, `pnpm check` and `pnpm test`. Record any failures that exist before our changes.
- [ ] **Step 6:** Run `./scripts/build.ps1 -Skip desktop`, then start the server from `dist/` with `--data <a folder outside the repo>`.
- [ ] **Step 7:** Show the owner the model list and its size, 11 to 17 GB, and get a yes before downloading.
- [ ] **Step 8:** The owner imports one YouTube song and sings a little. Record the processing time and whether the graphics card was used. The owner confirms that the vocals are removed and the lyrics are in time.
- [ ] **Step 9:** Push `main`. Check that only the `test` job ran.

### Task 2: Turn a Spotify link into a YouTube song

**Files:**
- Create: `crates/kara-media/src/sources/spotify.rs`
- Modify: `crates/kara-core/src/import.rs`, `crates/kara-media/src/sources/mod.rs`, `crates/kara-media/src/sources/resolve.rs`, and every place that builds a `SearchHit` (add `matched: None`)
- Regenerate: `web/src/lib/api/types`

**Produces:**

```rust
// kara-core; Option field on SearchHit, with #[serde(default)]
pub struct Matched {
    pub title: String,
    pub artist: String,
    pub duration_ms: Option<u32>,
    pub uncertain: bool,
    pub others: Vec<SearchHit>,   // at most 4, each with matched: None
}

// kara-media::sources::spotify
pub struct Track { pub title: String, pub artist: String, pub duration_ms: Option<u32> }
pub fn is_ours(url: &Url) -> bool;                       // open.spotify.com exactly
pub fn track_id(url: &Url) -> Result<String>;
pub(crate) fn parse_embed(html: &str) -> Result<Track>;
pub(crate) fn rank(track: &Track, hits: Vec<SearchHit>) -> Option<SearchHit>;
```

- [ ] **Step 1:** Write failing tests for `track_id`:

| Link | Result |
|---|---|
| `https://open.spotify.com/track/3AJwUDP919kvQ9QcozQPxg?si=x` | the id |
| `https://open.spotify.com/intl-de/track/3AJwUDP919kvQ9QcozQPxg` | the id |
| `/album/…`, `/playlist/…`, `/artist/…`, `/episode/…` | error code for unsupported |
| `/track/short`, `/track/../x` | error code for invalid |
| `https://open.spotify.com.evil.test/track/…` | `is_ours` is false |

- [ ] **Step 2:** Write failing tests for `parse_embed`, using a small handmade page. The details are JSON in `<script id="__NEXT_DATA__">`, at `props.pageProps.state.data.entity`: `name`, `artists[].name`, `duration` in milliseconds.
  - two artists join as `"A, B"`; Japanese titles and `&` survive
  - a page whose `pageProps.status` is 404 gives `NotFound`, even though its HTTP status is 200
  - no script, or other JSON, gives `SourceUnavailable`
- [ ] **Step 3:** Write failing tests for `rank`, with a 200-second track called "Song":
  - lengths 260 (plain), 202 (plain), 200 ("Song (Live)") give best 202, others 260 then live
  - a track called "Live Forever" does not push "Band - Live Forever" down
  - "Alive" does not count as "live"
  - best match 31 seconds away sets `uncertain`; 30 seconds does not
  - an empty list gives `None`; 10 results leave at most 4 in `others`
- [ ] **Step 4:** Write failing tests for `resolve`, using the fake yt-dlp and a local page server, as `tests/media.rs` already does. Give the module a base address that tests can replace, like `BilibiliSource.front`.
  - two Spotify links and one YouTube link give three hits, in order
  - a Spotify link plus its matched YouTube link give one hit
  - `find_links("Song https://open.spotify.com/track/<id>?si=x。")` drops the punctuation, and a bare `open.spotify.com/track/<id>` is found
- [ ] **Step 5:** Run `cargo test -p kara-media`; expect the new tests to fail.
- [ ] **Step 6:** Implement. Add `Target::Spotify(String)` to `resolve.rs`, and add `open.spotify.com` to the link pattern and the list of known sites there. Fetch with `get_bytes` and a 2 MB limit, paced through `HostGate`. Search with the existing `YoutubeSource::search("<artist> <title>", 10)`.
- [ ] **Step 7:** Run `cargo test -p kara-media -p kara-core`; expect PASS. Regenerate the TypeScript types the way `kara-core` documents. Commit: `feat(media): find Spotify tracks on YouTube`

### Task 3: Let the server accept them safely

**Files:** Modify `crates/kara-server/src/api/imports.rs`, `crates/kara-server/src/demo/fakes.rs`; test in the same file and `crates/kara-server/tests`

**Consumes:** `spotify::is_ours`.

- [ ] **Step 1:** Write failing tests:
  - `/import/resolve` accepts a Spotify track from a guest who may request songs, and refuses one who may not
  - `known_site` is still false for Spotify
  - `POST /imports` with a Spotify address is refused for guests and for the owner, and no job is created
  - `song_id` is filled in for the best match and for each entry of `others`
- [ ] **Step 2:** Run `cargo test -p kara-server imports`; expect FAIL.
- [ ] **Step 3:** Implement. Allow `spotify::is_ours` in the filter in `resolve` only. Refuse it in `submit` with "Look the Spotify link up first". Extend `have` to cover `others`.
- [ ] **Step 4:** Run the server tests and `cargo clippy --workspace --all-targets --locked -- -D warnings`; expect PASS. Commit: `feat(server): look up Spotify links`

### Task 4: Show the match and let people change it

**Files:**
- Create: `web/src/pages/import/matched.ts`, `web/src/pages/import/matched.test.ts`, `web/src/pages/import/Match.svelte`
- Modify: `web/src/pages/import/parse.ts`, `web/src/pages/import/store.svelte.ts`, `web/src/pages/import/Page.svelte`, `web/src/pages/import/Batch.svelte`, `web/src/pages/songs/pick.svelte.ts`, `web/src/pages/songs/PickSheet.svelte`, `web/src/pages/songs/WebInfo.svelte`, the i18n files, `web/src/dev/mock.ts`

**Produces:** in `matched.ts`
- `named(h: SearchHit): { title: string | null; artist: string | null }` from `h.matched`
- `swap(h: SearchHit, url: string): SearchHit`: makes that entry the main one, keeps the Spotify title and artist, puts the old one in `others`, clears `uncertain`

- [ ] **Step 1:** Write failing tests:
  - `platformOf` gives `'spotify'` for `open.spotify.com` and `'other'` for `open.spotify.com.evil.test`
  - `urls` finds a bare `open.spotify.com/track/<id>`
  - `swap` takes `song_id`, `url` and `duration_ms` from the new video, and keeps the same number of choices
  - `named` is empty without `matched`
  - each of the four ways to import (`start`, `playOnce`, `startBatch` and `Pick.send`) sends the YouTube address with the Spotify title and artist
  - a title the user typed wins over Spotify's
- [ ] **Step 2:** Run `pnpm test`; expect FAIL.
- [ ] **Step 3:** Implement. Spotify links must not hit the "only the owner" message in `addUrls` and `link`. `peek` must replace the draft's `url` with the matched YouTube address, and importing must wait until it has.
- [ ] **Step 4:** Add the match line, "Change" and the uncertain notice from the spec, following `DESIGN.md`. Use the spec's four failure messages, and mention Spotify where the page now says "YouTube or Bilibili link". Add one certain and one uncertain match to the mock data.
- [ ] **Step 5:** Run `pnpm format`, `pnpm check` and `pnpm test`; expect PASS. Run `pnpm mock` and check both matches, and "Change" by mouse and keyboard, at 1920x1080 and 375 px wide.
- [ ] **Step 6:** Commit: `feat(web): paste Spotify links and choose the video`

### Task 5: Package it for anyone to host

**Files:** Modify `README.md`, `packaging/docker/docker-compose.yml`, `docs/INSTALL.md`, `CHANGELOG.md`; create `docs/UPSTREAM.md`

- [ ] **Step 1:** Point the image name and download addresses at `ghcr.io/lawmurf-tech/karaoke` and our repo.
- [ ] **Step 2:** Replace the README: what it is, credit to KeyUp, hosting on Windows and with Docker, the home-connection advice, the model licence note, and the note on copyright and YouTube's terms.
- [ ] **Step 3:** Write `docs/UPSTREAM.md`: how to merge a new KeyUp version, and which files we changed.
- [ ] **Step 4:** Run the full Rust and web checks at the same time. Build the server and replace the one from Task 1, keeping its data folder.
- [ ] **Step 5:** With the owner, on the real server: import one Spotify song, change the video on another, paste an album link, and request a Spotify song from a phone. The owner confirms the audio and lyrics.
- [ ] **Step 6:** Commit and push. Start `docker.yml` by hand, which builds and tests the image without publishing it. Expect both builds to pass.
- [ ] **Step 7:** Ask the owner whether to make the repo public and publish the image. Until then, hosting is limited to people with access to the repo.
