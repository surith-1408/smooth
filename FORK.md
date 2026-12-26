# This fork

A version of [Smooth](https://github.com/fursonek/smooth) by its contributors, with changes of our own. Licence: GPL-3.0, as the original.

```
fursonek/smooth (original) ──► merge ──┐
                                       ├──► branch ──► pull request ──► main ──► tag v1.2.3 ──► release ──► Smooth offers the update
our own changes ───────────────────────┘
```

- `main` is what we use. Nothing goes there directly: every change is a branch and a pull request, so GitHub builds and tests it first.
- Versions start at 1.0.0, so they never clash with those of the original.
- The program looks for updates here (`REPO` in `crates/core/src/release.rs`), not at the original.

## Take over what is new in the original

```
git remote add upstream https://github.com/fursonek/smooth     once
git fetch --no-tags upstream main
git switch -c update-from-original main
git merge upstream/main
```

`--no-tags` matters: a pushed tag makes a release. Where both sides changed the same lines, keep what these rules say:

- In the window switcher only a click chooses, never the pointer alone.
- Home opens above the clock when the clock was clicked, and Start above the middle of the apps.
- `REPO`, the version and the links to releases stay ours.

Then push the branch and open a pull request against `main` **of this fork**.

## Make a release

1. In the pull request, raise `version` in `Cargo.toml` and `Cargo.lock` and write a section `## x.y.z` in `CHANGELOG.md`.
2. After the merge: *Actions → release → Run workflow*, with the branch `main`. GitHub builds it, sets the tag and publishes `smooth.exe`.
   Pushing a tag does the same: `git tag vx.y.z` on `main` and `git push origin vx.y.z`.

To go back, install an earlier version from the releases page.
