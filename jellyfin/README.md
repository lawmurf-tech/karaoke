# Karaoke Anything for Jellyfin

A plugin for Jellyfin 10.11 and 12. It reads from your own Karaoke Anything server and gives Jellyfin:

- **Timed lyrics** for songs you have prepared in Karaoke Anything. They appear in Jellyfin's own lyrics screen and in apps that show Jellyfin's lyrics. Jellyfin's web player moves line by line.
- **A karaoke page** at `http://<your Jellyfin>/Karaoke`: the vocals are removed, words light up as they are sung, and lyric style, background and the volume of the original singer can be changed. It uses the sign-in of the Jellyfin website in the same browser.

Scores, microphones, the queue and phone remotes are only in Karaoke Anything itself.

## Install

1. In Jellyfin open **Dashboard → Plugins → Repositories** (in Jellyfin 12: **Manage repositories**) and add:

   ```
   https://raw.githubusercontent.com/lawmurf-tech/karaoke-anything/plugin-repo/manifest.json
   ```

2. Install **Karaoke Anything** from the plugin catalog and restart Jellyfin.
3. In Karaoke Anything open **Settings → API**, turn on **Public API** and create a token that can only read.
4. In Jellyfin open the settings of the plugin, enter the address of Karaoke Anything and the token, then **Save and test**.
5. Press **Add lyrics to my music now**. Jellyfin also looks for missing lyrics once a day.

If the two run in Docker, use the address of the computer, such as `http://192.168.1.20:7800`, not `localhost`. To use a container name instead, start Karaoke Anything with `KARAOKE_ALLOW_HOST=<that name>`.

## Good to know

- Lyrics are matched to the file a song was imported from. Otherwise title and artist must match and the length may differ by 3 seconds at most, because another recording has other times. Searching for lyrics by hand in Jellyfin also offers other lengths.
- Songs that already have lyrics in Jellyfin keep them.
- Everyone who can sign in to Jellyfin can see and play all karaoke songs on the karaoke page.
- The token is stored in the plugin's settings file on the Jellyfin server.

## Build

`python pack.py out --url http://where-it-will-be` needs the .NET 10 SDK. To release, raise `PluginVersion` in the project file: once it is on `main` and its tests pass, it is added to the branch `plugin-repo`.

The plugin is built against Jellyfin's libraries and therefore licensed under the [GPL 3.0](LICENSE), unlike the rest of this repository.
