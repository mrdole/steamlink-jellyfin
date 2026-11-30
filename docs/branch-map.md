# Branch map and consolidation plan (2026-11-29)

Read-only survey of this repo, its 7 worktrees and 17 local branches. Nothing below has been run.
Remote state was read with `git ls-remote` and `gh pr list` (no fetch), so local `origin/*` refs are as they were.

## Short version

- **GitHub is further along than the handoff note said.** PRs 1 to 14 are all merged (squash). `origin/main` is
  `21ec223` and holds everything up to channels release 1a. Tags `v0.1.0-alpha.1` to `.6` are pushed.
- **GitHub has only `main` now.** Every other remote branch was deleted there; the 7 `origin/*` branch refs still
  shown locally are stale.
- **Unpushed work that exists only on this machine:**
  1. `claude/web-setup-build`: 5 commits (settings + web setup spec `7d05389`, then start-from-the-top channels and
     the fetch-ahead fix, `b13b798` `5b45d49` `61e9f07` `8cf4715`). Per the board this build is what the Link runs.
  2. `feat/open-app-at-boot`: 1 commit, `52f2558` (an older set of VS Code tasks), plus this doc.
- **No commit is at risk in a detached worktree.** All three detached HEADs sit on commits that a branch or
  `origin/main` already holds (table below).
- All 7 worktrees are clean (no uncommitted or untracked files). No stashes.
- Local `main` (`fc74e58`, = tag alpha.6) is 1 behind `origin/main`.

## How "merged" was checked

`main` only takes squash merges, so `git log main..<ref>` lists commits even for merged work. A branch counts as
merged here when its tip is the head commit of a merged PR and that head's tree is identical to the PR's squash
commit (true for all 14 PRs).

## Worktrees

| Worktree | On | Clean | State | After consolidation |
|---|---|---|---|---|
| `~/Projects/steamlink-jellyfin` | `feat/open-app-at-boot` `52f2558` | yes | PR 5 merged; holds unpushed `52f2558` + this doc | keep; switch to `main` |
| `~/Projects/steamlink-jellyfin-boot` | `main` `fc74e58` | yes | release checkout, 1 behind `origin/main` | remove (so the main folder can hold `main`) |
| `~/Projects/steamlink-jellyfin-stutter` | `fix/live-tv-bumper-stutter` `b3210ce` | yes | PR 3 merged | remove |
| `~/Projects/steamlink-jellyfin-web` | `claude/web-setup-build` `8cf4715` | yes | **5 unpushed commits, needs a PR** | remove after its PR merges |
| `.claude/worktrees/dazzling-lichterman-88452e` | detached `7d05389` | yes | commit is on `claude/trusting-chebyshev-a29c66` and `claude/web-setup-build` | remove |
| `.claude/worktrees/feat-volume-7e71e6` | detached `89fd983` | yes | commit is on `main` (alpha.4 release) | remove |
| `.claude/worktrees/home-screen-guide-static-3e92a0` | detached `47393d0` | yes | PR 14 squash; content is in `origin/main` (same tree as `21ec223`) | remove |

## Branches

"Beyond main" = `git log main..<ref> --oneline` count. "Really new" = content that `origin/main` does not have.

| Branch | Tip | Beyond main | Builds on | Merged | Really new | Proposed |
|---|---|---|---|---|---|---|
| `main` | `fc74e58` | 0 | | 1 behind `origin/main` | | fast-forward |
| `claude/web-setup-build` | `8cf4715` | 7 | `claude/trusting-chebyshev-a29c66` (`7d05389`), which builds on PR 14's squash `47393d0` | **no, not pushed** | 5 commits: spec + channels start-from-the-top + fetch-ahead fix (10 files, +511) | **PR to main** |
| `claude/trusting-chebyshev-a29c66` | `7d05389` | 3 | `47393d0` | **no, not pushed** | 1 commit, the spec (also inside `claude/web-setup-build`) | delete once the PR above merges |
| `feat/open-app-at-boot` | `52f2558` | 2 | `29e18dd` (alpha.2) | `fe5042a` merged as PR 5; `52f2558` not | `52f2558`: `.vscode/tasks.json` with 11 tasks. `origin/main` already has a different, newer `.vscode/tasks.json` (7 tasks, from PR 9), so this does not apply cleanly | decision 3; then delete |
| `feat/open-app-at-boot-pr` | `5597f2e` | 2 | `29e18dd` | yes, PR 5 head | none | delete |
| `fix/live-tv-bumper-stutter` | `b3210ce` | 1 | `b39763a` | yes, PR 3 head | none | delete |
| `chore/release-0.1.0-alpha.3` / `.4` / `.5` | `1d549b2` `d31328a` `a1b87aa` | 1 each | | yes, PR 6 / 8 / 10 heads | none | delete |
| `claude/feat-volume-7e71e6` | `e455307` | 2 | `0d18e0e` (alpha.3) | yes, PR 7 head | none | delete |
| `claude/dazzling-lichterman-88452e` | `395fb05` | 1 | `89fd983` (alpha.4) | yes, PR 9 head | none | delete |
| `claude/fix-live-static-worse-230795` | `184e0a2` | 4 | `b825406` (alpha.5) | yes, PR 11 head | none | delete |
| `claude/link-channels-stage1a` | `c49caa5` | 31 | `claude/design-link-side-channels-3baba9` | yes, PR 14 head (into the design branch, then PR 13 to main) | none | delete |
| `claude/design-link-side-channels-3baba9` | `47393d0` | 2 | `fc74e58` | yes, PR 13 head | none | delete |
| `claude/sleepy-goldberg-8d6d5f` | `47393d0` | 2 | same commit as the line above | yes | none | delete |
| `feat/home-screen-guide-static` | `6a2ca1c` | 2 | `0d18e0e` | superseded: first draft of the design + plan docs; PR 9 carries later versions | old doc wording only | delete |
| `claude/home-screen-guide-static-3e92a0` | `ba73e61` | 15 | `feat/home-screen-guide-static` | superseded: Tasks 1-7 of the home screen build before it was squashed into PR 9. Not an ancestor of the PR 9 head, so git cannot prove it; PR 9 touches the same files and adds the review fixes | `docs/superpowers/plans/2026-11-21-task8-handoff.md` (a finished working note) | delete (kept in the bundle, step 0) |

Stale remote-tracking refs (branch gone on GitHub): `origin/chore/release-0.1.0-alpha.4`, `.5`, `.6`,
`origin/claude/dazzling-lichterman-88452e`, `origin/claude/design-link-side-channels-3baba9`,
`origin/claude/feat-volume-7e71e6`, `origin/claude/fix-live-static-worse-230795`,
`origin/claude/link-channels-stage1a`.

Commits found only in reflogs (on no branch or tag): `26f581c`, `6fa3029`, `7f59a1c`, `ac0f7c9` (heads of PRs 1, 2, 4)
and `0688ffc`, `13abfeb`, `3f3c751`, `ecbb388` (steps of the PR 9 branch before it was squashed to `395fb05`).
Their content is in `main`; nothing to save.

## What runs on the Link

Not checked live. From the board (`/srv/agent-work/STATUS.md`) and `~/Projects/home-network/tools/steamlink`:

- The board lists one Steam Link (MAC `e0:31:9e:33:d0:68`, at the TV, dynamic address .132, `.38` planned). "Bench
  Link (.132)" and "living-room Link" in the board lines look like the same box; if there is a second one, the board
  does not record it.
- Last release deployed: `v0.1.0-alpha.6` (2026-11-21). `home-network/tools/steamlink/UPSTREAM` pins alpha.6.
- On top of that, board 2026-11-21: `claude/link-channels-stage1a` `c49caa5` was deployed with `--any-ref` (now in
  `origin/main`), and board 2026-11-22: the **`claude/web-setup-build` build is on the Link** with config
  `channel_start: "top"` (backup `config.json.bak-20261122`).
- So the Link runs code that is in no release and not on GitHub. A plain `house-deploy` would put alpha.6 back
  and drop start-from-the-top. Fix: steps 2 and 5 below.

## Proposed order (commands not run)

`main` is protected: PR + CI + squash. All commands from `~/Projects/steamlink-jellyfin` unless a `-C` says otherwise.

**0. Safety copy of every branch and tag** (one file, outside the repo):

```bash
git bundle create ~/Projects/steamlink-jellyfin-2026-11-29.bundle --all
```

**1. Sync with GitHub**

```bash
git fetch --prune origin
git -C ../steamlink-jellyfin-boot merge --ff-only origin/main
```

**2. PR: start-from-the-top channels + the settings/web setup spec** (the only code not on GitHub). `47393d0` and
`origin/main` have the same tree, so the rebase replays 5 commits without conflicts.

```bash
git -C ../steamlink-jellyfin-web rebase --onto origin/main 47393d0 claude/web-setup-build
git -C ../steamlink-jellyfin-web log --oneline origin/main..HEAD     # expect 5 commits
(cd ../steamlink-jellyfin-web && scripts/check.sh)
git -C ../steamlink-jellyfin-web push -u origin claude/web-setup-build
gh pr create --base main --head claude/web-setup-build --title "Channels: start from the top; settings and web setup design" --body "Start-from-the-top channels (channel_start / channel_starts), fetch-ahead ends its server encodes, and the design for settings on the TV + the setup web page. Tested on the Link 2026-11-22."
gh pr merge --squash --delete-branch claude/web-setup-build          # after CI is green
```

**3. PR: this doc** (and, if wanted, the extra VS Code tasks: see decision 3)

```bash
git switch -c docs/branch-map origin/main
git cherry-pick $(git log -1 --format=%H feat/open-app-at-boot -- docs/branch-map.md)
git push -u origin docs/branch-map
gh pr create --base main --head docs/branch-map --title "Docs: branch map" --label skip-changelog --body "State of branches and worktrees on 2026-11-29 and the cleanup done."
gh pr merge --squash --delete-branch docs/branch-map
```

**4. Remove the worktrees** (all clean today; `git worktree remove` refuses if one has changes)

```bash
git worktree remove ../steamlink-jellyfin-stutter
git worktree remove ../steamlink-jellyfin-web
git worktree remove ../steamlink-jellyfin-boot
git worktree remove .claude/worktrees/dazzling-lichterman-88452e
git worktree remove .claude/worktrees/feat-volume-7e71e6
git worktree remove .claude/worktrees/home-screen-guide-static-3e92a0
git switch main
git merge --ff-only origin/main
```

Then take the three sibling folders out of `~/Projects/workspaces/steamlink-jellyfin.code-workspace`.

**5. Delete the local branches** (`-D` because squash merges leave them "unmerged" for git; the bundle has them)

```bash
git branch -D chore/release-0.1.0-alpha.3 chore/release-0.1.0-alpha.4 chore/release-0.1.0-alpha.5
git branch -D claude/dazzling-lichterman-88452e claude/design-link-side-channels-3baba9 claude/sleepy-goldberg-8d6d5f
git branch -D claude/feat-volume-7e71e6 claude/fix-live-static-worse-230795 claude/link-channels-stage1a
git branch -D feat/open-app-at-boot-pr fix/live-tv-bumper-stutter
git branch -D feat/home-screen-guide-static claude/home-screen-guide-static-3e92a0
git branch -D claude/trusting-chebyshev-a29c66 claude/web-setup-build     # only after step 2 merged
git branch -D feat/open-app-at-boot docs/branch-map                       # only after step 3 merged
git branch                                                                # expect: main
```

**6. Release, so the Link runs a tagged build again** (docs/RELEASING.md; the tag push is revan's)

```bash
git switch -c chore/release-0.1.0-alpha.7 origin/main
scripts/bump-version 0.1.0-alpha.7
git commit -am "Release 0.1.0-alpha.7"
git push -u origin chore/release-0.1.0-alpha.7
gh pr create --fill --label skip-changelog
gh pr merge --squash --delete-branch      # after CI is green
git switch main
git pull --ff-only
scripts/release.sh                        # tags and pushes the tag: revan runs this one
```

Then in `home-network`: set `tools/steamlink/UPSTREAM` to `v0.1.0-alpha.7` and run `tools/steamlink/house-deploy`.

## Open product threads

| Thread | State | Waits on |
|---|---|---|
| Ch 12 Kids (PAW Patrol + Bluey + G/PG family animation movies) | not built; the other channels run on the Link (10, 11, 13, 14, 15, 16, 17, 18, 90 in `sljfd`) | revan: which movies go on it |
| Static gap on channels without bumpers (10, 11, 13, 16, 17) | with `"pad": true` up to ~6 min of static after an episode | revan: add bumpers/filler, or an "auto pad" setting (code change) |
| Settings page + setup web page | spec only (`7d05389`, `docs/superpowers/specs/2026-11-21-settings-and-web-setup-design.md`); build stages 1-3 not started | step 2 above, then a build task |
| Roku Live TV re-test (6M profile) | open since 2026-11-17 (home-network, ErsatzTV on PottsNet) | revan at the TV |
| Toonami bumper files | open since 2026-11-17 (board: "waiting on revan") | revan: the files (run them through `safe-scan` first) |
| alpha.5 checks at the TV | guide from the couch, Home/Back with the real remote; `home-network/VERIFY.md` not ticked | revan |
| Channels 1a follow-ups | parked: "read-ahead ran out" log noise, late first item not shortened in the player, read-ahead off after an `sljfd` restart until the next tune, 670 of 3,772 Adult Swim bumpers on the stick | a task when wanted |
| Test data on PottsNet | playlist "Channel 18 Adult Swim" (keep while ch 18 is used); collections "Channel 90 Test" and "Bumpers 90" (remove when channels work is done) | revan |
| YouTube casting to the Link | idea only, needs its own design | later |

`DESK.md` in the repo root (untracked, git-excluded) is from the retired desk experiment; its still-open lines are in
the table above.
