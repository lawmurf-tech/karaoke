"""Builds the plugin for each Jellyfin generation and writes the repository that Jellyfin reads.

python pack.py OUT --url https://where/OUT/will/be [--notes TEXT]
Versions already in OUT/manifest.json are kept and never built again.
"""

import argparse
import hashlib
import json
import subprocess
import tempfile
import xml.etree.ElementTree as ET
import zipfile
from datetime import UTC, datetime
from pathlib import Path

HERE = Path(__file__).parent
PROJECT = HERE / "src" / "Jellyfin.Plugin.KaraokeAnything.csproj"
DLL = "Jellyfin.Plugin.KaraokeAnything.dll"
# Last number of the version: the oldest server it runs on.
TARGETS = {"12": "12.0.0.0", "10": "10.11.0.0"}
ABOUT = {
    "guid": "8b0f4c5e-3a0d-4d1b-9b60-5f2f6f4b7a31",
    "name": "Karaoke Anything",
    "overview": "Karaoke lyrics in the player, and a page to sing on",
    "description": "Gives Jellyfin the timed lyrics of your Karaoke Anything server and adds a "
    "karaoke page with the vocals removed and words that light up as you sing.",
    "owner": "lawmurf-tech",
    "category": "Music",
}


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("out", type=Path)
    p.add_argument("--url", required=True)
    p.add_argument("--notes", default="")
    a = p.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    manifest = a.out / "manifest.json"
    versions = json.loads(manifest.read_text("utf-8"))[0]["versions"] if manifest.exists() else []
    base = ET.parse(PROJECT).getroot().findtext(".//PluginVersion")
    new = []
    for target, abi in TARGETS.items():
        version = f"{base}.{target}"
        if any(v["version"] == version for v in versions):
            print(f"{version} is already published")
            continue
        name = f"karaoke-anything_{version}.zip"
        with tempfile.TemporaryDirectory() as tmp:
            subprocess.run(
                ["dotnet", "publish", PROJECT, "-c", "Release", f"-p:Jellyfin={target}", "-o", tmp],
                check=True,
            )
            extra = [f.name for f in Path(tmp).glob("*.dll") if f.name != DLL]
            if extra:
                raise SystemExit(f"The server already has these files: {extra}")
            with zipfile.ZipFile(a.out / name, "w", zipfile.ZIP_DEFLATED) as z:
                z.write(Path(tmp) / DLL, DLL)
                z.write(HERE / "LICENSE", "LICENSE")
        new.append(
            {
                "version": version,
                "changelog": a.notes,
                "targetAbi": abi,
                "sourceUrl": f"{a.url.rstrip('/')}/{name}",
                # Jellyfin checks downloads with MD5 and accepts nothing else.
                "checksum": hashlib.md5((a.out / name).read_bytes()).hexdigest(),
                "timestamp": datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ"),
            }
        )
    manifest.write_text(
        json.dumps([{**ABOUT, "versions": new + versions}], indent=2) + "\n", encoding="utf-8"
    )


if __name__ == "__main__":
    main()
