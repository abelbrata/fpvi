"""Packs a release from dist/mods into dist/release: the zip, its checksum, and update.txt with the two
files the in-game updater fetches.

    python tools/release.py

Then publish all of dist/release/upload-x.y.z, for example:

    gh release create vX.Y.Z dist/release/upload-X.Y.Z/* --verify-tag --latest --notes-file NOTES.md

The updater needs the tag to be vX.Y.Z and update.txt to be in the newest release.
"""
import hashlib, pathlib, re, shutil, sys, zipfile

root = pathlib.Path(__file__).resolve().parent.parent
version = re.search(r'^version = "(\d+\.\d+\.\d+)"', (root / "Cargo.toml").read_text(encoding="utf-8"), re.M)[1]
asi, lib = root / "dist/mods/FPVI.asi", root / "dist/mods/FPVI/libfpv.dll"
if asi.read_bytes() != (root / "target/release/fpvi.dll").read_bytes():
    sys.exit("dist/mods/FPVI.asi is not the last release build")
if f"FPVI {version}".encode() not in asi.read_bytes():
    sys.exit(f"dist/mods/FPVI.asi is not version {version}")
if f"## {version}" not in (root / "CHANGELOG.md").read_text(encoding="utf-8"):
    sys.exit(f"CHANGELOG.md says nothing about {version}")

out = root / "dist/release" / f"upload-{version}"
if out.exists():
    shutil.rmtree(out)
out.mkdir(parents=True)
name = f"FPVI-{version}"
files = {"mods/FPVI.asi": asi, "mods/FPVI/libfpv.dll": lib}
for f in ["README.md", "README.id.md", "LICENSE", "THIRD_PARTY.md", "CHANGELOG.md"]:
    files[f] = root / f
for f in sorted((root / "docs/media").iterdir()):
    files[f"docs/media/{f.name}"] = f
with zipfile.ZipFile(out / f"{name}.zip", "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    for inside, path in files.items():
        z.write(path, inside)

sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
(out / f"{name}.zip.sha256").write_text(f"{sha(out / f'{name}.zip')}  {name}.zip\n", newline="\n")
lines = [f"version = {version}"]
for p in (asi, lib):
    shutil.copyfile(p, out / p.name)
    lines.append(f"file = {p.name} {sha(p)} {p.stat().st_size}")
(out / "update.txt").write_text("\n".join(lines) + "\n", newline="\n")
print(*sorted(f"{p.name}  {p.stat().st_size}" for p in out.iterdir()), sep="\n")
print((out / "update.txt").read_text())
