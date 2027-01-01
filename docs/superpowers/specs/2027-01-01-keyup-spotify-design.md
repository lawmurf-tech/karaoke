# Karaoke, built on KeyUp: design

Date: 2027-01-01. Direction chosen by the owner: build on [KeyUp](https://github.com/owenliu0924/KeyUp) with Spotify links added, not a new app.

## Intent

A karaoke website that anyone can host for their friends. Paste a YouTube or Spotify link and sing that song with the vocals removed and the lyrics in time.

## What KeyUp already gives us

Read in its code and guides at v0.3.7, not yet run: YouTube links, vocal removal, lyrics, key change, guide vocals, scoring, phone queue, online rooms, accounts, a server-only build and a Docker image. None of this is rewritten.

## What we add

1. **Spotify track links**, pasted anywhere a YouTube link works today.
2. **Our own hosting package**, so that hosting this repo gives people the version with Spotify.

## Goals

- Pasting a Spotify track finds the matching YouTube video and names the song correctly.
- The user can see which video was matched, and change it before importing.
- Guests can use Spotify links under the same permissions as YouTube links.
- New KeyUp versions can still be merged in, so our changes stay small.

## Not in this version

- Spotify albums and playlists. YouTube playlists already work.
- Downloading audio from Spotify itself. That means getting around its copy protection.
- One central public site. Each host runs their own copy.
- KeyUp's desktop app. Its updater installs the original KeyUp, which would remove Spotify support.
- A new name, logo or look.

## How a Spotify link works

1. The server reads the track id from the link and builds the address `https://open.spotify.com/embed/track/<id>` itself. The pasted address is never fetched.
2. That public page gives the title, artists and length, with no Spotify account or key. Checked on 2027-01-01 with the client name KeyUp uses.
3. The server searches YouTube for artist and title, and ranks the results.
4. The best match is returned as an ordinary YouTube song, together with the Spotify details and the other matches.
5. Importing uses the YouTube address with Spotify's title and artist, so lyrics are searched under the right name. From here on, KeyUp works exactly as before.

**Ranking.** Closest length first. Results containing live, cover, karaoke, remix, instrumental, sped up, slowed or nightcore go last, unless the song's own title contains that word. Results over 30 seconds away from the Spotify length go below closer ones and are marked as uncertain.

**What the user sees**

```
 Yellow                                   4:27
 Coldplay · from Spotify
 Video: Coldplay - Yellow (Official Video)   [Change]
                                           [Import]
```

"Change" lists the other matches, up to four. An uncertain match says "This may not be the right version. Check the video."

**When it fails**

| Situation | Message |
|---|---|
| Album, playlist, artist or episode link | "Paste a link to a single Spotify song." |
| Song does not exist | "Spotify doesn't have this song." |
| Spotify's page changed or cannot be reached | "Couldn't read this Spotify link. Paste a YouTube link instead." |
| No YouTube match | "No matching video found on YouTube." |

The embed page is not an official Spotify service and may change without notice. That is the main upkeep risk.

## Hosting

| Way | Use |
|---|---|
| Windows server program | The owner's PC, which has an RTX 4070 |
| Docker | Anyone else, with or without an NVIDIA card |

- The image is `ghcr.io/lawmurf-tech/karaoke`. While the repo is private, nobody else can download it. Making it public is a separate decision for the owner.
- Home connections work best. YouTube often blocks rented servers as bots.
- Without a graphics card, KeyUp says separation takes about three times the song's length.
- KeyUp's default models include one that does not allow commercial use, so a business needs different models.
- Hosts are responsible for the songs they download and stream. The README says so, and says that downloading is against YouTube's terms.

## Approaches considered

| Approach | Trade-off | Outcome |
|---|---|---|
| Our own copy of KeyUp, with small additions | Nearly everything exists already; we take on a large, young codebase and its updates | **Picked** |
| A new app | Simpler and fully ours, but much slower to reach the same features | Not picked |

Within KeyUp, we turn a Spotify link into a YouTube song at lookup, instead of adding Spotify as a full download source. A full source would touch the library, queue and database for no benefit, because the audio is from YouTube anyway.

## Repository

- KeyUp's history is merged into `lawmurf-tech/karaoke`, starting from v0.3.7, with KeyUp as the `upstream` remote.
- Both KeyUp licence files stay, and the README credits KeyUp.
- KeyUp's release workflows are changed before the first push, so that our repo neither tries to publish under the author's name nor spends Actions minutes on macOS builds.

## Risks

- KeyUp is about a week old and describes itself as early stage. Task 1 of the plan tests it on this PC before we change anything.
- KeyUp has not tested Docker with a graphics card, and this PC has no Docker. We can have GitHub build and test the image without one, but not with one.
