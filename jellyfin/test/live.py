"""Installs the plugin in a real Jellyfin server, as a person would, and sings a demo song.

Needs Docker, ffmpeg, Playwright and a repository made by pack.py that is served at REPO.
python live.py JELLYFIN_IMAGE KARAOKE_IMAGE REPO
"""

import json
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path
from urllib.parse import quote

from playwright.sync_api import sync_playwright

JELLYFIN, KARAOKE = "http://127.0.0.1:8096", "http://127.0.0.1:7800"
# The computer as containers see it, so that the karaoke server asks for the token.
HOST = "172.17.0.1"
PLUGIN = "8b0f4c5e-3a0d-4d1b-9b60-5f2f6f4b7a31"
SONG = "Paper Lanterns"


def call(url, body=None, token="", method=None, headers=None, raw=False):
    h = {"Content-Type": "application/json", **(headers or {})}
    if url.startswith(KARAOKE) and token:
        h["Authorization"] = f"Bearer {token}"
    elif url.startswith(JELLYFIN):
        h["Authorization"] = (
            'MediaBrowser Client="test", Device="test", DeviceId="test", Version="1"'
            + (f', Token="{token}"' if token else "")
        )
    data = None if body is None else json.dumps(body).encode()
    r = urllib.request.Request(url, data, h, method=method)
    with urllib.request.urlopen(r, timeout=60) as a:
        content = a.read()
        return a if raw else json.loads(content) if content else None


def status(url, **kw):
    try:
        return call(url, raw=True, **kw).status
    except urllib.error.HTTPError as e:
        return e.code


def until(what, test, seconds=180):
    end = time.time() + seconds
    while True:
        try:
            if r := test():
                print("ok:", what, flush=True)
                return r
        except (OSError, ValueError, KeyError, IndexError):
            pass
        if time.time() > end:
            raise SystemExit(f"Gave up waiting: {what}")
        time.sleep(1)


def check(what, ok):
    print("ok:" if ok else "FAILED:", what, flush=True)
    if not ok:
        raise SystemExit(1)


def docker(*a):
    subprocess.run(["docker", *a], check=True)


def main(jellyfin, karaoke, repo):
    docker("run", "-d", "--name", "karaoke", "--network", "host", karaoke, "--demo")
    api = f"{KARAOKE}/api/v1"

    def ready():
        page = call(f"{api}/songs?limit=200")
        return [s for s in page["items"] if s["title"] == SONG and s["readiness"]["playable"]]

    song = until("karaoke demo songs", ready, 400)[0]
    owner = next(p for p in call(f"{api}/profiles") if p["role"] == "owner")
    login = call(f"{api}/auth/login", {"profile_id": owner["id"]})["token"]
    call(f"{api}/settings", {"features": {"public_api": True}}, login, "PATCH")
    token = call(f"{api}/tokens", {"name": "Jellyfin", "scope": "read"}, login)["token"]

    media = Path(tempfile.mkdtemp())
    media.chmod(0o755)
    for name, seconds in ((SONG, song["duration_ms"] / 1000), (f"{SONG} (Live)", 20)):
        subprocess.run(
            ["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "anullsrc=r=44100:cl=mono"]
            + ["-t", str(seconds), "-metadata", f"title={name}"]
            + ["-metadata", f"artist={song['artist']}", str(media / f"{name}.flac")],
            check=True,
        )
    docker("run", "-d", "--name", "jellyfin", "-p", "8096:8096", "-v", f"{media}:/media", jellyfin)
    until("Jellyfin starts", lambda: call(f"{JELLYFIN}/Startup/User"))
    call(
        f"{JELLYFIN}/Startup/Configuration",
        {"UICulture": "en-US", "MetadataCountryCode": "US", "PreferredMetadataLanguage": "en"},
    )
    call(f"{JELLYFIN}/Startup/User", {"Name": "test", "Password": "test"})
    call(f"{JELLYFIN}/Startup/Complete", {})

    def sign_in():
        return call(
            f"{JELLYFIN}/Users/AuthenticateByName", {"Username": "test", "Pw": "test"}
        )["AccessToken"]

    me = until("sign in", sign_in)
    call(f"{JELLYFIN}/Repositories", [{"Name": "Karaoke", "Url": repo, "Enabled": True}], me)
    call(f"{JELLYFIN}/Packages/Installed/Karaoke%20Anything?assemblyGuid={PLUGIN}", {}, me)

    def plugin():
        return [p for p in call(f"{JELLYFIN}/Plugins", token=me) if p["Name"] == "Karaoke Anything"]

    until("the plugin is installed", plugin)
    docker("restart", "jellyfin")
    until("the plugin runs", lambda: plugin()[0]["Status"] == "Active")
    print("version", plugin()[0]["Version"])

    check("not connected yet", status(f"{JELLYFIN}/Karaoke/Songs", token=me) == 503)
    page = f"{JELLYFIN}/Plugins/{PLUGIN}/Configuration"
    call(page, {"ServerUrl": f"http://{HOST}:7800", "Token": "kara_wrong"}, me)
    check("a wrong token is reported", status(f"{JELLYFIN}/Karaoke/Songs", token=me) == 502)
    call(page, {"ServerUrl": "", "Token": ""}, me)

    with sync_playwright() as p:
        browser = p.chromium.launch(args=["--autoplay-policy=no-user-gesture-required"])
        tab = browser.new_page(viewport={"width": 1280, "height": 720})
        try:
            tab.goto(f"{JELLYFIN}/web/")
            tab.locator("#txtManualName, input[name=username]").first.fill("test", timeout=60000)
            tab.locator("#txtManualPassword, input[name=password]").first.fill("test")
            tab.keyboard.press("Enter")
            tab.wait_for_function(
                "(localStorage.getItem('jellyfin_credentials')||'').includes('AccessToken')"
            )
            tab.wait_for_timeout(3000)
            tab.goto(f"{JELLYFIN}/web/#/configurationpage?name={quote('Karaoke Anything')}")
            tab.locator("#karaokeUrl").fill(f"http://{HOST}:7800", timeout=60000)
            tab.locator("#karaokeToken").fill(token)
            tab.get_by_text("Save and test").click()
            tab.locator("#karaokeResult", has_text="ready to sing").wait_for()
            print("ok: settings page:", tab.locator("#karaokeResult").inner_text())
            tab.screenshot(path="settings.png")

            tab.goto(f"{JELLYFIN}/Karaoke")
            tab.locator("#songs button", has_text=SONG).click(timeout=60000)
            tab.wait_for_function("document.getElementById('music').currentTime > 1")
            first = call(f"{JELLYFIN}/Karaoke/Songs/{song['id']}/Lyrics", token=me)[0]
            at = (first["words"][2]["start"] + 50) / 1000
            tab.evaluate(f"document.getElementById('music').currentTime = {at}")
            tab.wait_for_function("document.querySelectorAll('.lit').length >= 3")
            tab.locator("#vocals").fill("0.5")
            tab.wait_for_function("document.getElementById('voice').currentTime > 0")
            tab.screenshot(path="karaoke.png")
            print("ok: the song plays and its words light up")
        except Exception:
            tab.screenshot(path="failed.png")
            print(tab.url, tab.inner_text("body")[:2000])
            raise
        browser.close()

    audio = f"{JELLYFIN}/Karaoke/Songs/{song['id']}/File/instrumental"
    check("part of a file", status(audio, token=me, headers={"Range": "bytes=10-19"}) == 206)
    check("other files stay hidden", status(audio[:-12] + "original", token=me) == 404)
    for path in ("Songs", f"Songs/{song['id']}/Lyrics", f"Songs/{song['id']}/File/instrumental"):
        check(f"{path} needs a sign-in", status(f"{JELLYFIN}/Karaoke/{path}") == 401)

    call(
        f"{JELLYFIN}/Library/VirtualFolders?name=Music&collectionType=music"
        "&paths=/media&refreshLibrary=true",
        {"LibraryOptions": {}},
        me,
    )

    def items():
        r = call(f"{JELLYFIN}/Items?recursive=true&includeItemTypes=Audio", token=me)["Items"]
        # The length is read last. Without it, Jellyfin gets no lyrics by itself.
        ready = len(r) == 2 and all(i.get("RunTimeTicks") for i in r)
        return {i["Name"]: i["Id"] for i in r} if ready else None

    def scanned():
        tasks = call(f"{JELLYFIN}/ScheduledTasks", token=me)
        return all(t["State"] == "Idle" for t in tasks if t["Key"] == "RefreshLibrary")

    ids = until("the music library", items)
    until("the library scan ends", scanned)
    offers = call(f"{JELLYFIN}/Audio/{ids[SONG]}/RemoteSearch/Lyrics", token=me)
    print("searching by hand finds", [(o["Id"], len(o["Lyrics"]["Lyrics"])) for o in offers])
    check("searching by hand works", len(offers) == 1)
    task = next(
        t for t in call(f"{JELLYFIN}/ScheduledTasks", token=me) if t["Key"] == "DownloadLyrics"
    )
    call(f"{JELLYFIN}/ScheduledTasks/Running/{task['Id']}", {}, me)
    found = until(
        "lyrics in Jellyfin", lambda: call(f"{JELLYFIN}/Audio/{ids[SONG]}/Lyrics", token=me)
    )["Lyrics"]
    want = call(f"{JELLYFIN}/Karaoke/Songs/{song['id']}/Lyrics", token=me)
    text = [("".join(w["text"] for w in x["words"])).strip() for x in want]
    print(found[0])
    check("every line is there", [x["Text"].strip() for x in found] == text)
    check(
        "the lines have the right times",
        all(abs(a["Start"] / 10000 - b["start"]) <= 10 for a, b in zip(found, want, strict=True)),
    )
    check("words have times", len(found[0]["Cues"]) == len(want[0]["words"]))
    live = status(f"{JELLYFIN}/Audio/{ids[SONG + ' (Live)']}/Lyrics", token=me)
    check("another recording gets no lyrics", live == 404)


if __name__ == "__main__":
    main(*sys.argv[1:])
