#!/usr/bin/env python3

from contextlib import chdir, redirect_stdout
import gzip
import importlib.util
import io
import json
from pathlib import Path
import subprocess
import tarfile
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import call, patch
import zipfile


spec = importlib.util.spec_from_file_location("qmr_release", Path(__file__).with_name("qmr-release.py"))
release = importlib.util.module_from_spec(spec)
spec.loader.exec_module(release)


class ReleaseVersionTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.manifest = self.root / "crates/zed/Cargo.toml"
        self.manifest.parent.mkdir(parents=True)

    def write_versions(self, manifest_version, lock_version):
        self.manifest.write_text(f'[package]\nversion = "{manifest_version}"\n', encoding="utf-8")
        (self.root / "Cargo.lock").write_text(
            f'[[package]]\nname = "zed"\nversion = "{lock_version}"\n', encoding="utf-8"
        )

    def test_valid_matching_versions(self):
        for version in ("2026.11.8", "2028.2.29", "2026.12.13-pre.1", "2028.2.29-pre.65535"):
            with self.subTest(version=version):
                self.write_versions(version, version)
                self.assertEqual(release.release_version(self.root), version)

    def test_public_preview_tags_are_distinct_from_the_package_version(self):
        for package, tag in [
            ("2026.12.19-pre.1", "v2026.12.19pre1"),
            ("2027.1.2-pre.10", "v2027.1.2pre10"),
            ("2028.2.29-pre.65535", "v2028.2.29pre65535"),
            ("2026.12.19", "v2026.12.19"),
            ("2026.12.13-pre.3", "v2026.12.13-pre.3"),
        ]:
            with self.subTest(package=package):
                self.write_versions(package, package)
                with (
                    chdir(self.root),
                    redirect_stdout(io.StringIO()) as output,
                    patch.object(release.sys, "argv", ["qmr-release.py", "check-version"]),
                ):
                    release.main()
                self.assertEqual(output.getvalue().strip(), tag)
                self.assertEqual(release.release_version(self.root), package)

    def test_invalid_release_versions(self):
        for version in ("1.30.0", "2026.11.08", "2026.11.8+local", "2026.11.8-qmr.2", "2026.2.29",
                        "2026.2.29-pre.1", "2026.11.8-pre", "2026.11.8-pre.0", "2026.11.8-pre.01",
                        "2026.11.8-pre.65536", "2026.11.8-pre.1+local", "2026.12.19pre1",
                        "2026.12.19-pre1", "stable", "test"):
            with self.subTest(version=version):
                self.write_versions(version, version)
                with self.assertRaisesRegex(ValueError, "Invalid QMR release"):
                    release.release_version(self.root)

    def test_lockfile_version_must_match(self):
        self.write_versions("2026.11.8", "2026.10.28")
        with self.assertRaisesRegex(ValueError, "Cargo.lock must contain the workspace zed version 2026.11.8"):
            release.release_version(self.root)

    def test_preview_must_not_use_stable_lockfile(self):
        self.write_versions("2026.12.13-pre.1", "2026.12.13")
        with self.assertRaisesRegex(ValueError, "Cargo.lock must contain"):
            release.release_version(self.root)

    def test_release_tracks(self):
        self.assertEqual(release.release_track("2026.12.13"), ("stable", "main", "stable"))
        self.assertEqual(release.release_track("2026.12.13-pre.1"), ("preview", "dev", "test"))

    def test_only_version_tags_on_the_matching_first_parent_history_are_releasable(self):
        def git(*arguments):
            return subprocess.check_output(
                ["git", "-c", "user.name=Release test", "-c", "user.email=test@example.com",
                 "-c", "commit.gpgSign=false", "-c", "tag.gpgSign=false", *arguments],
                text=True,
            ).strip()

        with chdir(self.root):
            git("init", "--quiet", "--initial-branch=dev")
            git("commit", "--quiet", "--allow-empty", "-m", "base")
            base = git("rev-parse", "HEAD")
            for version, branch, tag in (
                ("2026.12.19-pre.1", "dev", "v2026.12.19pre1"),
                ("2026.12.19", "main", "v2026.12.19"),
            ):
                with self.subTest(version=version):
                    self.write_versions(version, version)
                    git("add", ".")
                    git("commit", "--quiet", "-m", version)
                    commit = git("rev-parse", "HEAD")
                    git("tag", "-a", tag, "-m", tag)
                    # A merged topic commit is reachable but is not the release merge itself.
                    merge = git("commit-tree", "HEAD^{tree}", "-p", base, "-p", commit, "-m", "merge")
                    ref = f"refs/remotes/origin/{branch}"
                    git("update-ref", ref, merge)
                    with self.assertRaisesRegex(ValueError, f"first-parent history of {branch}"):
                        release.release_identity(tag)
                    git("update-ref", ref, commit)
                    self.assertEqual(release.release_identity(tag, commit), (version, commit))
                    with self.assertRaisesRegex(ValueError, "source commit"):
                        release.release_identity(tag, base)
                    for invalid in ("stable", "test", f"v{version}-other", "v2026.12.19-pre.1",
                                    "v12.19pre1", "v2026.12.19pre01", "v2026.12.19pre2"):
                        with self.assertRaisesRegex(ValueError, "must equal"):
                            release.release_identity(invalid)


class ReleaseNotesTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.version = "2026.12.2"
        self.notes = self.root / "release-notes" / "v2026.12.2.md"
        self.notes.parent.mkdir()

    def test_accepts_the_sections_with_changes(self):
        features = "## New Feats\n\n- 新增终端入口。\n"
        fixes = "## Bug Fix\n\n- 修复文件拖放。\n"
        for contents in (features, fixes, features + "\n" + fixes):
            with self.subTest(contents=contents):
                self.notes.write_text(contents, encoding="utf-8")
                self.assertEqual(release.release_notes(self.version, self.root), self.notes)

    def test_preview_notes_use_the_public_tag(self):
        path = self.notes.with_name("v2026.12.19pre1.md")
        path.write_text("## New Feats\n\n- 新增设置入口。\n", encoding="utf-8")
        self.assertEqual(release.release_notes("2026.12.19-pre.1", self.root), path)

    def test_rejects_empty_or_unrecognized_sections(self):
        for contents in ("", "- change", "## New Feats\n-  ", "## Other\n- change",
                         "## New Feats\n## Bug Fix\n- fix", "## Bug Fix\n- fix\n## Bug Fix\n- fix"):
            with self.subTest(contents=contents):
                self.notes.write_text(contents, encoding="utf-8")
                with self.assertRaises(ValueError):
                    release.release_notes(self.version, self.root)

    def test_previous_versions_notes_do_not_satisfy_the_release(self):
        self.notes.write_text("## Bug Fix\n\n- 修复文件拖放。\n", encoding="utf-8")
        with self.assertRaises(FileNotFoundError):
            release.release_notes("2026.12.3", self.root)


class ReleaseValidationTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.directory = Path(self.temporary.name)
        self.version = "2026.10.13"
        self.commit = "a" * 40
        for target in release.TARGETS:
            archive_path = self.directory / release.asset_name(target)
            if archive_path.suffix == ".zip":
                with zipfile.ZipFile(archive_path, "w") as archive:
                    archive.writestr("remote_server.exe", b"server")
            else:
                with gzip.open(archive_path, "wb") as archive:
                    archive.write(b"server")
            self.write_server_metadata(target)
        self.write_clients()

    def write_server_metadata(self, target, **overrides):
        archive_path = self.directory / release.asset_name(target)
        metadata = {
            "repository": release.REPOSITORY,
            "version": self.version,
            "commit": self.commit,
            "target": target,
            "asset": archive_path.name,
            "sha256": release.sha256(archive_path),
        }
        metadata.update(overrides)
        archive_path.with_name(archive_path.name + ".json").write_text(json.dumps(metadata))

    def write_clients(self, missing=None, folder="qmrzed.app"):
        for name in release.CLIENT_ASSETS:
            path = self.directory / name
            if name == missing:
                path.unlink(missing_ok=True)
                continue
            if name.endswith(".exe"):
                path.write_bytes(b"MZ" + b"installer" * 64)
            elif name.startswith("zed-linux-"):
                buffer = io.BytesIO()
                with tarfile.open(fileobj=buffer, mode="w:gz") as archive:
                    for binary in ("libexec/qmrzed-editor", "bin/qmrzed"):
                        info = tarfile.TarInfo(f"{folder}/{binary}")
                        info.size = len(binary)
                        archive.addfile(info, io.BytesIO(binary.encode()))
                path.write_bytes(buffer.getvalue())
            else:
                path.write_bytes(gzip.compress(b"bwrap"))

    def validate(self):
        return release.validate_assets(self.directory, self.version, self.commit)

    def test_linux_package_checks_and_compresses_the_stripped_server(self):
        target = "x86_64-unknown-linux-musl"
        build = self.directory / "target" / target / "release"
        build.mkdir(parents=True)
        (build / "remote_server").write_bytes(b"server with debug info")
        stripped = build / "remote_server.stripped"
        stripped.write_bytes(b"server")
        arguments = SimpleNamespace(
            tag=f"v{self.version}", commit=self.commit, target=target, directory=self.directory,
        )

        with (
            chdir(self.directory),
            redirect_stdout(io.StringIO()),
            patch.object(release, "release_identity", return_value=(self.version, self.commit)),
            patch.object(release, "run", side_effect=[self.version, "", ""]) as run,
        ):
            release.package_server(arguments)
            staged = str(stripped.relative_to(self.directory))
            self.assertEqual(run.call_args_list, [
                call(str(stripped.resolve()), "version"),
                call("readelf", "--program-headers", staged),
                call("readelf", "--dynamic", staged),
            ])
            stripped.unlink()
            with self.assertRaisesRegex(ValueError, "Missing server binary"):
                release.package_server(arguments)

        archive = self.directory / release.asset_name(target)
        self.assertEqual(gzip.decompress(archive.read_bytes()), b"server")
        metadata = json.loads(archive.with_name(archive.name + ".json").read_text())
        self.assertEqual(metadata["sha256"], release.sha256(archive))

    def test_complete_matching_release(self):
        files = self.validate()
        self.assertEqual({path.name for path in files}, {
            "QMRZed-x86_64.exe",
            "zed-linux-x86_64.tar.gz",
            "bwrap-linux-x86_64.gz",
            "zed-remote-server-linux-x86_64.gz",
            "zed-remote-server-linux-x86_64.gz.json",
            "zed-remote-server-windows-x86_64.zip",
            "zed-remote-server-windows-x86_64.zip.json",
        })
        checksums = (self.directory / "SHA256SUMS.txt").read_bytes()
        expected = "".join(f"{release.sha256(self.directory / name)}  {name}\n"
                           for name in sorted(path.name for path in files))
        self.assertEqual(checksums, expected.encode("ascii"))
        self.assertEqual(self.validate(), files)

    def test_unexpected_asset_prevents_release(self):
        (self.directory / "Zed-aarch64.dmg").write_bytes(b"old installer")
        with self.assertRaisesRegex(ValueError, "Unexpected release assets: Zed-aarch64.dmg"):
            self.validate()
        self.assertFalse((self.directory / "SHA256SUMS.txt").exists())

    def test_preview_and_stable_clients_are_not_interchangeable(self):
        self.write_clients(folder="qmrzed-preview.app")
        with self.assertRaisesRegex(ValueError, "in qmrzed.app"):
            self.validate()
        self.version += "-pre.1"
        with self.assertRaisesRegex(ValueError, "mismatched version"):
            self.validate()
        for target in release.TARGETS:
            self.write_server_metadata(target)
        self.assertEqual(len(self.validate()), 7)
        self.write_clients()
        with self.assertRaisesRegex(ValueError, "in qmrzed-preview.app"):
            self.validate()

    def test_missing_server_prevents_release(self):
        (self.directory / release.asset_name("x86_64-unknown-linux-musl")).unlink()
        with self.assertRaises(FileNotFoundError):
            self.validate()
        self.assertFalse((self.directory / "SHA256SUMS.txt").exists())

    def test_mixed_source_commits_prevent_release(self):
        self.write_server_metadata("x86_64-pc-windows-msvc", commit="b" * 40)
        with self.assertRaisesRegex(ValueError, "mismatched commit"):
            self.validate()

    def test_tampered_server_prevents_release(self):
        archive = self.directory / release.asset_name("x86_64-unknown-linux-musl")
        archive.write_bytes(b"corrupt download")
        with self.assertRaisesRegex(ValueError, "mismatched sha256"):
            self.validate()

    def test_windows_archive_requires_root_executable(self):
        target = "x86_64-pc-windows-msvc"
        with zipfile.ZipFile(self.directory / release.asset_name(target), "w") as archive:
            archive.writestr("nested/remote_server.exe", b"server")
        self.write_server_metadata(target)
        with self.assertRaisesRegex(ValueError, "at ZIP root"):
            self.validate()

    def test_missing_client_asset_prevents_release(self):
        self.write_clients(missing="QMRZed-x86_64.exe")
        with self.assertRaisesRegex(ValueError, "Missing client asset: QMRZed-x86_64.exe"):
            self.validate()

    def test_upstream_windows_installer_name_does_not_satisfy_release(self):
        (self.directory / "QMRZed-x86_64.exe").rename(self.directory / "Zed-x86_64.exe")
        with self.assertRaisesRegex(ValueError, "Missing client asset: QMRZed-x86_64.exe"):
            self.validate()

    def test_invalid_windows_installer_prevents_release(self):
        (self.directory / "QMRZed-x86_64.exe").write_bytes(b"not an executable")
        with self.assertRaisesRegex(ValueError, "not a Windows executable"):
            self.validate()

    def test_linux_archive_requires_editor(self):
        path = self.directory / "zed-linux-x86_64.tar.gz"
        buffer = io.BytesIO()
        with tarfile.open(fileobj=buffer, mode="w:gz") as archive:
            payload = b"cli"
            info = tarfile.TarInfo("qmrzed.app/bin/qmrzed")
            info.size = len(payload)
            archive.addfile(info, io.BytesIO(payload))
        path.write_bytes(buffer.getvalue())
        with self.assertRaisesRegex(ValueError, "missing libexec/qmrzed-editor"):
            self.validate()


if __name__ == "__main__":
    unittest.main()
