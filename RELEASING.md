# Making a release

One run makes the downloads for Windows, the Mac and Linux together. Nobody gets anything until the last step.

## The steps

1. **Write down what is new.** In a pull request, add a heading at the top of `CHANGELOG.md`, for the people who use Waveline: `## 1.6: What is new in a few words`. A last `.0` is left out.
2. **Write down the version.** `.github/release.sh version 1.6.0` changes it in `Cargo.toml`, the only place it is written, and opens a pull request. Merge it when it is green. That publishes nothing.
3. **Make a draft.** `.github/release.sh draft` builds, tests, packs and opens everything on GitHub's computers and lays the files out as a draft. It takes about ten minutes, longer when GitHub has no Mac free.
4. **Look at the draft.** All six files are there, the notes read well, and the app for Windows opens.
5. **Publish.** `.github/release.sh publish` asks once more. **Only the maintainer does this.** Every Waveline for Windows updates itself within a day, and that cannot be taken back.

A tag does step 3 as well: `git tag v1.6 && git push origin v1.6`. Publishing makes the tag too when there is none yet, and its run then sees that the version is out and does nothing.

## Trying a branch

`gh workflow run release.yml --ref my-branch` does everything except the draft. The files wait at the bottom of the run's page.

## When something fails

| What it says | What to do |
| --- | --- |
| `CHANGELOG.md says nothing about 1.6` | The heading is missing or has another number |
| `Waveline 1.6 is out already` | Choose the next version. What is out is never replaced |
| The Mac waited for a day and was called off | On the run's page: Re-run failed jobs |
| Anything else | `gh run view RUN --log-failed`, mend it on a branch, try the branch as above |

Is a published version broken? Publish a newer one: `1.6.1` with the old code. Taking a release away does not take it off anybody's computer.

## What is in a release

| File | Made by | Tried by |
| --- | --- | --- |
| `Waveline-Setup.exe` and `.sha256` | `cargo build --release -p waveline` | `.github/installs.sh`: installs, updates, removes it |
| `Waveline.dmg` | `.github/download.sh`, `.github/bundle.sh` | `.github/opens.sh`: opens it and plays a song |
| `Waveline-linux-x86_64.deb`, `.tar.gz` | `.github/pack-linux.sh` | `.github/opens-linux.sh`: installs, opens, removes it |
| `SHA256SUMS` | the last job | |

These names never change: the app, the page and the guides point to them. The app for Windows looks for `Waveline-Setup.exe` with its `.sha256` in the newest release.

The page is not part of this. It has no number and is put online by itself: [Hosting the page](docs/HOSTING.md).
