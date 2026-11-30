# Nightly release bot

The instructions for the agent that cuts a ScriptFX release every night (an Orca automation on
Flemming's machine; its prompt says to follow this file). It uses `cargo xtask release auto`
(README, "Releasing"): that picks the version and refuses anything that isn't due. The agent adds
only what a script can't: a short description of the release.

## Before the agent starts

The automation's precheck runs `cargo xtask release auto --check` in the bot's worktree, after
updating it (step 1). Exit code 0: a release is due, the agent runs. 2: nothing to release, or
CI hasn't passed on the newest commit of `main` yet; the night is skipped.

## Steps

1. Work in the bot's own worktree, detached at `origin/main` (never in someone's checkout):

   ```sh
   git fetch origin --tags --force
   git checkout --detach origin/main
   git status --porcelain        # must print nothing; if it doesn't, stop and report
   ```

2. Is a release due? `cargo xtask release auto --check`. Exit 2: stop, report "nothing to release"
   with the reason it printed. Anything else but 0: stop and report the error.

3. Preview: `cargo xtask release auto --dry-run`. It prints the next version and its changelog
   section. Read it, and the commits themselves where a subject isn't clear:
   `git log $(git describe --tags --abbrev=0 --match 'v[0-9]*')..HEAD --no-merges`.

4. Write the description to a file **outside the repository** (the worktree has to stay clean),
   e.g. `$TMPDIR/scriptfx-summary.txt`:
   - one or two sentences, at most about 40 words, plain text: no headings, lists or links;
   - what someone using ScriptFX gets from this version: new patches, blocks and features first,
     then the fixes that matter; leave out docs, CI and internal changes;
   - plain words, present tense, the tone of the changelog ("Tape Machine and three reverbs
     join the factory patches; editor windows reopen reliably in Reaper.").

5. Cut it: `cargo xtask release auto --yes --summary-file "$TMPDIR/scriptfx-summary.txt"`. It
   sets the version, writes the changelog section with the description under its heading,
   commits `chore(release): vX.Y.Z`, tags it and pushes both. The tag's CI run builds the
   packages and publishes the GitHub release, with that section as its notes.

6. Check that CI started: `gh run list --workflow build.yml --branch vX.Y.Z --limit 1`. Report the
   version, the description and the run's link. Waiting for the build (about 15 minutes) is
   optional: `gh run watch <id> --exit-status`, then `gh release view vX.Y.Z`.

## Never

- push anything but what `cargo xtask release` pushes; no force pushes, no edits to other files;
- run a release with an explicit level (`minor`, `0.3.0` …) or skip the CI check: that's for people;
- retry after an error: stop and report it. If the push failed after tagging, the local tag stays;
  say so, and leave it to Flemming.
