Read [.rules](.rules) for the coding and pull request conventions.

# Fork safety

This checkout tracks the `trash-maker-2027/Qmr-Zed` fork.
The `upstream` remote (`zed-industries/zed`) is fetch-only.

- Never push to `upstream` or to `github.com/zed-industries/zed`.
- Never open, update, or merge a pull request on `zed-industries/zed`. Do not pass that repository to `gh pr create --repo`.
- Push branches and open pull requests only on `origin` (`trash-maker-2027/Qmr-Zed`).

GPUI is maintained in the separate [Qmr-GPUI fork](https://github.com/trash-maker-2027/Qmr-GPUI).
Its checkout has its own `origin/dev` and fetch-only upstream. Do not recreate the
framework in this workspace. Update all GPUI revisions and the lockfile together;
see the [two-repository workflow](README.md#qmr-zed-与-qmr-gpui).

# Development and releases

Start feature, fix, and maintenance branches from the latest `origin/dev` and target `dev` in their pull requests.
For upstream follow-up, use the [qmr-upstream skill](.agents/skills/qmr-upstream/SKILL.md) to explain each upstream change and check it against `origin/dev`. When asked to sync, backport compatible changes and surface conflicts that require a decision about fork behavior.
For a release, follow the [QMR Zed release workflow](README.md#qmr-zed-发版流程). The agent preparing the release PR writes the announcement from the user-visible changes since the previous release.
