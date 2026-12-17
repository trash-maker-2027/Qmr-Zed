#!/usr/bin/env python3

import argparse
from datetime import date
import gzip
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tomllib
from typing import NamedTuple
import zipfile


REPOSITORY = "trash-maker-2027/Qmr-Zed"
RELEASE_VERSION_PATTERN = re.compile(
    r"([1-9][0-9]{3})\.([1-9][0-9]?)\.([1-9][0-9]?)(?:-pre\.([1-9][0-9]{0,4}))?"
)
CLIENT_ASSETS = (
    "QMRZed-x86_64.exe",
    "zed-linux-x86_64.tar.gz",
    "bwrap-linux-x86_64.gz",
)
TARGETS = {
    "x86_64-unknown-linux-musl": ("linux", "x86_64", "gz"),
    "x86_64-pc-windows-msvc": ("windows", "x86_64", "zip"),
}


class ReleaseTrack(NamedTuple):
    channel: str
    branch: str
    alias: str


STABLE = ReleaseTrack("stable", "main", "stable")
PREVIEW = ReleaseTrack("preview", "dev", "test")


def run(*arguments):
    return subprocess.check_output(arguments, text=True).strip()


def require(condition, message):
    if not condition:
        raise ValueError(message)


def sha256(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def release_track(version):
    match = RELEASE_VERSION_PATTERN.fullmatch(version)
    require(match is not None,
            f"Invalid QMR release version {version!r}; expected YYYY.M.D or YYYY.M.D-pre.N")
    try:
        date(*map(int, match.groups()[:3]))
    except ValueError as error:
        raise ValueError(f"Invalid QMR release date in {version!r}: {error}") from error
    serial = match[4]
    if serial is None:
        return STABLE
    # The final Windows file version component is an unsigned 16-bit integer.
    require(int(serial) <= 65535, f"Invalid QMR release number in {version!r}; expected 1..65535")
    return PREVIEW


def release_version(root=Path(".")):
    with (root / "crates/zed/Cargo.toml").open("rb") as source:
        version = tomllib.load(source)["package"]["version"]
    release_track(version)
    with (root / "Cargo.lock").open("rb") as source:
        packages = tomllib.load(source).get("package", [])
    locked_versions = [
        package["version"] for package in packages
        if package["name"] == "zed" and "source" not in package
    ]
    require(locked_versions == [version],
            f"Cargo.lock must contain the workspace zed version {version}; found {locked_versions}")
    return version


def release_tag(version):
    # The first three preview tags and their announcements are immutable.
    if version in ("2026.12.13-pre.1", "2026.12.13-pre.2", "2026.12.13-pre.3"):
        return f"v{version}"
    return "v" + version.replace("-pre.", "pre")


def release_identity(tag, commit=None):
    version = release_version()
    expected = release_tag(version)
    require(tag == expected, f"Tag {tag!r} must equal {expected}")
    source_commit = run("git", "rev-parse", "HEAD")
    tag_commit = run("git", "rev-parse", f"refs/tags/{tag}^{{commit}}")
    require(source_commit == tag_commit, "Checkout must point to the release tag")
    if commit is not None:
        require(source_commit == commit, "Checkout does not match the release source commit")
    branch = release_track(version).branch
    require(source_commit in run("git", "rev-list", "--first-parent", f"origin/{branch}").splitlines(),
            f"Tag the release commit on the first-parent history of {branch}")
    require(not run("git", "status", "--porcelain", "--untracked-files=no"),
            "Release builds require a clean tracked source tree")
    return version, source_commit


def release_notes(version, root=Path(".")):
    path = root / "release-notes" / f"{release_tag(version)}.md"
    sections = {}
    heading = None
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.startswith("## "):
            heading = line[3:].strip()
            require(heading in ("New Feats", "Bug Fix") and heading not in sections,
                    f"{path}: unexpected or duplicate heading {heading!r}")
            sections[heading] = False
        elif heading and line.startswith("- ") and line[2:].strip():
            sections[heading] = True
    require(sections and all(sections.values()),
            f"{path}: write a change under each New Feats or Bug Fix heading and omit empty sections")
    return path


def asset_name(target):
    system, architecture, extension = TARGETS[target]
    return f"zed-remote-server-{system}-{architecture}.{extension}"


def package_server(arguments):
    version, commit = release_identity(arguments.tag, arguments.commit)
    system, _, extension = TARGETS[arguments.target]
    binary_name = "remote_server.exe" if system == "windows" else "remote_server.stripped"
    binary = Path("target") / arguments.target / "release" / binary_name
    require(binary.is_file(), f"Missing server binary: {binary}")
    binary_version = run(str(binary.resolve()), "version")
    require(binary_version == version,
            f"Server version {binary_version!r} does not match release {version}")
    if system == "linux":
        require("INTERP" not in run("readelf", "--program-headers", str(binary)),
                "Linux server must not require a dynamic loader")
        require("(NEEDED)" not in run("readelf", "--dynamic", str(binary)),
                "Linux server must be statically linked")

    destination = arguments.directory
    destination.mkdir(parents=True, exist_ok=True)
    archive_path = destination / asset_name(arguments.target)
    if extension == "zip":
        with zipfile.ZipFile(archive_path, "w", zipfile.ZIP_DEFLATED) as archive:
            archive.write(binary, "remote_server.exe")
    else:
        with binary.open("rb") as source, archive_path.open("wb") as output:
            with gzip.GzipFile(filename="", fileobj=output, mode="wb", mtime=0) as archive:
                shutil.copyfileobj(source, archive)
    metadata = {
        "repository": REPOSITORY,
        "version": version,
        "commit": commit,
        "target": arguments.target,
        "asset": archive_path.name,
        "sha256": sha256(archive_path),
    }
    archive_path.with_name(archive_path.name + ".json").write_text(
        json.dumps(metadata, indent=2) + "\n", encoding="utf-8"
    )
    print(archive_path)


def validate_assets(directory, version, commit):
    expected_files = []
    for target in TARGETS:
        archive_path = directory / asset_name(target)
        metadata_path = archive_path.with_name(archive_path.name + ".json")
        metadata = json.loads(metadata_path.read_text(encoding="utf-8"))
        for key, expected in {
            "repository": REPOSITORY,
            "version": version,
            "commit": commit,
            "target": target,
            "asset": archive_path.name,
            "sha256": sha256(archive_path),
        }.items():
            require(metadata.get(key) == expected, f"{archive_path.name}: mismatched {key}")
        if archive_path.suffix == ".zip":
            with zipfile.ZipFile(archive_path) as archive:
                require(archive.namelist() == ["remote_server.exe"],
                        f"{archive_path.name}: expected remote_server.exe at ZIP root")
                require(archive.testzip() is None, f"Corrupt ZIP: {archive_path}")
                require(archive.getinfo("remote_server.exe").file_size > 0,
                        f"Empty binary: {archive_path}")
        else:
            with gzip.open(archive_path, "rb") as archive:
                require(bool(archive.read(1)), f"Empty binary: {archive_path}")
                while archive.read(1024 * 1024):
                    pass
        expected_files.extend([archive_path, metadata_path])

    for name in CLIENT_ASSETS:
        path = directory / name
        require(path.is_file(), f"Missing client asset: {name}")
        require(path.stat().st_size > 0, f"Empty client asset: {name}")
        if name.endswith(".exe"):
            require(path.read_bytes()[:2] == b"MZ", f"{name}: not a Windows executable")
        elif name.startswith("zed-linux-"):
            with tarfile.open(path, "r:gz") as archive:
                folder = "qmrzed-preview.app" if release_track(version) == PREVIEW else "qmrzed.app"
                files = {info.name for info in archive if info.isfile() and info.size}
                for binary in ("libexec/qmrzed-editor", "bin/qmrzed"):
                    require(f"{folder}/{binary}" in files,
                            f"{name}: missing {binary} in {folder}")
        elif name.endswith(".gz"):
            with gzip.open(path, "rb") as archive:
                require(bool(archive.read(1)), f"Empty binary: {name}")
        expected_files.append(path)
    checksums_path = directory / "SHA256SUMS.txt"
    unexpected_files = set(directory.iterdir()).difference(expected_files, [checksums_path])
    require(not unexpected_files,
            f"Unexpected release assets: {', '.join(sorted(path.name for path in unexpected_files))}")
    # Windows paths sort case-insensitively; match the Linux publisher byte for byte.
    ordered_files = sorted(expected_files, key=lambda path: path.name)
    checksums_path.write_text(
        "".join(f"{sha256(path)}  {path.name}\n" for path in ordered_files),
        encoding="ascii", newline="\n",
    )
    return expected_files


def main():
    parser = argparse.ArgumentParser(description="Package and validate QMR Zed release artifacts")
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("check-version", help="Verify the manifest and lockfile and print the public tag")
    commands.add_parser("check-notes", help="Check the announcement for the manifest version and print its path")
    for name in ["check-tag", "package-server", "verify-assets"]:
        command = commands.add_parser(name)
        command.add_argument("--tag", required=True)
        command.add_argument("--commit")
        if name != "check-tag":
            command.add_argument("--directory", type=Path, default=Path("target/qmr-release"))
        if name == "package-server":
            command.add_argument("--target", choices=TARGETS, required=True)
    arguments = parser.parse_args()
    if arguments.command == "check-version":
        print(release_tag(release_version()))
        return
    if arguments.command == "check-notes":
        print(release_notes(release_version()).as_posix())
        return
    if arguments.command == "package-server":
        package_server(arguments)
        return
    version, commit = release_identity(arguments.tag, arguments.commit)
    if arguments.command == "verify-assets":
        files = validate_assets(arguments.directory, version, commit)
        print(f"Verified {len(files)} artifacts for {arguments.tag} at {commit}")
    elif "GITHUB_OUTPUT" in os.environ:
        track = release_track(version)
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
            output.write(f"version={version}\ncommit={commit}\ntag={arguments.tag}\n")
            output.write(f"channel={track.channel}\nalias={track.alias}\n")
    else:
        track = release_track(version)
        print(f"{arguments.tag} {commit} ({track.branch} -> {track.channel}, alias: {track.alias})")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.CalledProcessError, zipfile.BadZipFile, tarfile.TarError) as error:
        print(f"Release validation failed: {error}", file=sys.stderr)
        sys.exit(1)
