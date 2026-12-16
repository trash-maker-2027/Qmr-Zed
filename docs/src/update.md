---
title: Update QMR Zed
description: Check the installed version, read release notes locally, and update from the fork's releases.
---

# Update QMR Zed

QMR Zed doesn't poll for application updates or install upstream Zed builds.
The old `auto_update` setting has no effect.

1. Check the current version with {#action zed::About} or `qmrzed --version`.
2. Run {#action auto_update::Check} to open the fork's [releases](https://github.com/trash-maker-2027/Qmr-Zed/releases) in your browser.
3. Choose your channel and follow the [installation instructions](./installation.md). Close the running editor before replacing its files.

To read the bundled release notes without visiting GitHub, use
{#action auto_update::ViewReleaseNotesLocally}. A development build may not
have release notes for its version. {#action auto_update::ViewReleaseNotes}
opens the corresponding release or development history in your browser.

[Extension updates](./extensions/installing-extensions.md) are separate.
