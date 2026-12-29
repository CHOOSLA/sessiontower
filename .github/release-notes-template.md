<!--
The shape of one CHANGELOG.md section. The release workflow (dist) copies the section whose
heading names the tagged version into the GitHub release under "Release Notes", uses the
heading as the release title and adds install and download sections itself. Release notes are
therefore written in CHANGELOG.md, not on GitHub. A stable tag whose version has no heading of
its own is published with empty notes and no warning; only a prerelease tag falls back to
`## [Unreleased]`.

Before tagging vX.Y.Z:

1. In CHANGELOG.md, rename `## [Unreleased]` to `## [X.Y.Z] - YYYY-MM-DD` and put a new, empty
   `## [Unreleased]` above it.
2. Replace the section's `### Translations` with the output of
   `cargo xtask ftl-check --notes`. Every translation must cover all English strings, or its
   missing ones must be listed there (spec SC-008). CI fails when any promised language
   (`en`, `ko`, `ja`, `zh`, `es`) misses a message, so only additional community languages can
   have messages shown in English.
3. Delete the headings below that stay empty, except Translations.
4. Tag a commit on main whose CI run passed. The release workflow does not run the tests or
   ftl-check itself.
-->
## [X.Y.Z] - YYYY-MM-DD

One or two sentences on what this release is for.

### Added

- New commands, keys, options and config keys.

### Changed

- Behaviour that is different now, and what users have to do about it.

### Fixed

- Bugs fixed, described by what users saw.

### Agent formats

- Agent versions and record types newly read, and changes to what `doctor` counts as skipped.

### Upgrading

- Config keys renamed or removed, cache files rebuilt on first launch, and whether
  `sessiontower skill install` should be run again to update the skill.

### Translations

- Output of `cargo xtask ftl-check --notes`.
