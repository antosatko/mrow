"""Packs the build for players into a zip: `cargo dist` on Windows, `cargo
dist-windows` elsewhere.

Run from anywhere: python tools/package.py [folder to put it in, default target]
The zip holds one folder with the executable, the assets the game loads, how
to play, and the licences of everything in it.
"""

import json
import re
import subprocess
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET = "x86_64-pc-windows-msvc"
ON_WINDOWS = sys.platform == "win32"
BUILD = "cargo dist" if ON_WINDOWS else "cargo dist-windows"
# Cross-compiled builds land in a folder named after their target.
EXECUTABLE = ROOT / "target" / ("" if ON_WINDOWS else TARGET) / "dist" / "mrow.exe"
# Assets only those who work on the game need.
LEFT_OUT = {"README.md", "strings.schema.json"}
LICENCE_FILE = re.compile(r"(licen[cs]e|copying|notice|unlicense)", re.IGNORECASE)

EZ_TREE = """\
MIT License

Copyright (c) 2024 Daniel Greenheck

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE."""


def metadata():
    command = ["cargo", "metadata", "--format-version", "1", "--locked"]
    command += ["--no-default-features", "--filter-platform", TARGET]
    return json.loads(subprocess.check_output(command, cwd=ROOT))


def linked_packages(data):
    """Crates from elsewhere that end up in the executable."""
    packages = {package["id"]: package for package in data["packages"]}
    nodes = {node["id"]: node for node in data["resolve"]["nodes"]}
    open_ids = [data["resolve"]["root"]]
    seen = set(open_ids)
    while open_ids:
        for dependency in nodes[open_ids.pop()]["deps"]:
            normal = any(kind["kind"] is None for kind in dependency["dep_kinds"])
            if normal and dependency["pkg"] not in seen:
                seen.add(dependency["pkg"])
                open_ids.append(dependency["pkg"])
    ours = set(data["workspace_members"])
    found = [packages[i] for i in seen if i not in ours]
    return sorted(found, key=lambda package: package["name"])


def licence_texts(package):
    folder = Path(package["manifest_path"]).parent
    files = [f for f in sorted(folder.iterdir()) if f.is_file() and LICENCE_FILE.search(f.name)]
    # Where the choice is ours, MIT is enough.
    mit = [f for f in files if "mit" in f.name.lower()]
    if mit and re.search(r"\bOR\b|/", package["license"] or ""):
        files = mit
    return [f.read_text(encoding="utf-8", errors="replace").strip() for f in files]


def third_party(data):
    by_text = {}
    without = []
    packages = linked_packages(data)
    for package in packages:
        name = f"{package['name']} {package['version']} ({package['license'] or 'see source'})"
        texts = licence_texts(package)
        for text in texts:
            key = " ".join(text.split())
            by_text.setdefault(key, (text, []))[1].append(name)
        if not texts:
            without.append(f"{name}\n  {package['repository'] or ''}")
    fira = (ROOT / "crates/mrow-ui/assets/fonts/FiraSans-License.txt").read_text(encoding="utf-8")
    saira = (ROOT / "assets/ui/fonts/Saira-License.txt").read_text(encoding="utf-8")
    rule = "\n\n" + "=" * 78 + "\n"
    parts = [
        "What Mrow is built from, and under which licences.\n"
        "Where the models, textures and sounds come from is in the CREDITS.md\n"
        "files under assets.",
        "EZ-Tree, which grew the trees\n\n" + EZ_TREE,
        "The Fira Sans font\n\n" + fira.strip(),
        "The Saira font\n\n" + saira.strip(),
    ]
    for text, names in sorted(by_text.values(), key=lambda entry: -len(entry[1])):
        parts.append("\n".join(names) + "\n\n" + text)
    if without:
        parts.append("Crates that ship no licence file of their own:\n\n" + "\n".join(without))
    print(f"{len(packages)} crates, {len(by_text)} licence texts, {len(without)} without a file")
    return rule.join(parts) + "\n"


def main():
    if not EXECUTABLE.exists():
        sys.exit(f"{EXECUTABLE} is missing; run `{BUILD}` first")
    data = metadata()
    version = next(p["version"] for p in data["packages"] if p["id"] == data["resolve"]["root"])
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "target"
    out.mkdir(parents=True, exist_ok=True)
    path = out / f"mrow-{version}-windows-x64.zip"
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as pack:
        pack.write(EXECUTABLE, "Mrow/Mrow.exe")
        pack.write(ROOT / "packaging" / "README.txt", "Mrow/README.txt")
        pack.write(ROOT / "LICENSE", "Mrow/LICENSE.txt")
        pack.writestr("Mrow/THIRD-PARTY.txt", third_party(data))
        for file in sorted((ROOT / "assets").rglob("*")):
            if file.is_file() and file.name not in LEFT_OUT:
                pack.write(file, "Mrow/" + file.relative_to(ROOT).as_posix())
    print(f"{path} ({path.stat().st_size / 1e6:.0f} MB)")


if __name__ == "__main__":
    main()
