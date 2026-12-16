---
title: QMR Zed release notes
description: Prepare user-facing notes for a stable or preview QMR Zed release.
---

# Release notes

Use the [fork's release workflow](https://github.com/trash-maker-2027/Qmr-Zed/blob/dev/README.md#qmr-zed-发版流程). The release PR includes a Chinese announcement in `release-notes/v<version>.md`.

1. Compare a stable build with the previous stable tag. For a preview, compare it with the previous preview or a newer stable release.
2. Summarize the changes users can see. Use one sentence per item under `## New Feats` or `## Bug Fix`. Omit empty sections.
3. Check the version against the editor manifest and lockfile. The version tag includes `v` and keeps any `-pre.N` suffix.

See the [sample release notes](https://github.com/trash-maker-2027/Qmr-Zed/blob/dev/release-notes/v2026.12.2.md). Published installers and matching remote servers are on [QMR Zed releases](https://github.com/trash-maker-2027/Qmr-Zed/releases).
