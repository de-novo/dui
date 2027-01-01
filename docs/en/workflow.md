# dui workflow

English | [简体中文](../zh-CN/workflow.md) | [한국어](../ko/workflow.md)

> Status: decided 2026-11-20 · source of truth for how work moves through GitHub in `de-novo/dui`. Code structure: [Architecture](architecture.md). Product design: [Runtime contract](roadmap.md).

This document defines how dui uses GitHub Discussions, Issues, Labels, Milestones, the Projects board, and pull requests. Each tool owns one kind of information. Other places link to it instead of copying it.

## 1. Who owns what

| Information | Source of truth | Everywhere else |
|---|---|---|
| Product definition, specs, principles | Docs: [Runtime contract](roadmap.md), [Architecture](architecture.md), [Supported frameworks](supported-frameworks.md) | Link only |
| Terms and translations | [Glossary](../i18n.md) | Use the term; do not redefine it |
| Decisions | The English doc section that records the decision, marked "decided YYYY-MM-DD" | Link only |
| Open questions and proposals | Discussions | Link from the doc or issue; close when done |
| A unit of work and its done criteria | Issue | PR body says `Closes #N` |
| Version scope and goal | Milestone (1–3 line goal + link to the goal doc section) | The issue's milestone field only |
| Progress state | Projects board `Status` field | Never in labels or issue bodies |
| Classification | Labels | Not copied into text |
| What changed and the evidence | PR body | The issue links the PR only |
| Release history | CHANGELOG and GitHub Releases | Never rewritten |

Chat messages and bot notes are not a source of truth. Within 24 hours, move anything that matters into a doc, a Discussion, or an issue. When a decision was approved in chat, quote the approval and its date in the PR body.

## 2. Lifecycle

```mermaid
flowchart LR
  I([Idea]) --> D[Discussion<br/>Ideas or RFC]
  D -->|needs a decision| R[RFC conclusion<br/>written into the English doc]
  D -->|work is clear| IS[Issue<br/>one task + done criteria]
  R --> IS
  IS --> M[Milestone + board<br/>Status: Todo]
  M --> B[Branch + commits<br/>signed off]
  B --> PR[PR<br/>Closes #N + evidence]
  PR -->|checks pass, no conflicts,<br/>no review blockers| MG([Merge<br/>issue closes, Status: Done])
```

1. **Idea or question.** Open a Discussion in `Ideas`.
2. **Needs a decision.** Move it to `RFC`, or open the RFC directly. The RFC lists options and a recommendation.
3. **Decided.** Write the conclusion into the English doc that owns the topic (and the zh-CN and ko files in the same PR, see §7). Link the PR in the Discussion and close it.
4. **Work is clear.** Open an issue with done criteria. Link the Discussion and the doc section. Do not copy the spec into the issue.
5. **Planned.** Give the issue its labels (§4), a milestone (§5), and add it to the board (§6).
6. **Built.** One branch, one PR, one purpose. The PR closes the issue.
7. **Merged.** The issue closes; the board moves to `Done`.

Small changes that need no decision skip Discussions: issue → PR.

## 3. Discussions

Only two categories. GitHub's default categories (Announcements, General, Q&A, Show and tell, Polls) are not used.

| Category | Use for | When it ends |
|---|---|---|
| `Ideas` | Proposals not yet decided as work, open questions, questions about using dui | Work becomes clear → open an issue, link both ways, close. A decision is needed → move to `RFC` |
| `RFC` | A topic that needs a decision: design, architecture, supported stacks, policy | Write the conclusion into the owning doc in a PR, link the PR, close |

| Template | Fields | Required |
|---|---|---|
| `Ideas` | One-line summary | yes |
| | What you want to do | yes |
| | Related doc links | if any |
| `RFC` | Background | yes |
| | Options (one line of pros and cons each) | yes |
| | Recommendation and why | yes |
| | Related doc links | if any |

- The RFC template has no "conclusion" field. Conclusions live only in docs. Do not rewrite the Discussion body into a conclusion.
- Discussions are not used for progress tracking, task lists, spec text, or announcements.
- Discussions may be written in English, Simplified Chinese, or Korean. Conclusions are written in English first.

## 4. Issues and labels

### 4.1 Issues

One issue = one task + done criteria.

| Rule | Detail |
|---|---|
| Body | Done criteria as a checklist, and links to the doc sections it implements |
| Not issues | Ideas and open questions (→ Discussions), status notes (→ board), QA, meta, or epic issues without done criteria |
| Required | Exactly 1 type, 1 priority, 1 area and 1 platform label; a milestone; on the board |
| Parent / sub-issues | Only when one task needs several PRs. The parent has its own done criteria. One level deep. Parent and subs close within one milestone |
| Language | English, so every contributor can read it |
| Closing | Use GitHub close reasons (completed, not planned, duplicate) instead of `duplicate` / `wontfix` labels. "Not planned" leaves a reason or a link |
| Blocked | Do not guess. Add `needs-decision` with the question and a recommendation in the issue |

Use the [task template](../../.github/ISSUE_TEMPLATE/task.md) to record the baseline, prerequisites, owned files, case IDs and acceptance commands. Check the board before taking a task. One owner coordinates changes to a shared schema or generator. Use the [PR template](../../.github/pull_request_template.md) to hand off evidence and remaining gaps.

### 4.2 Labels

Labels classify only. State and releases are never labels.

| Group | Values | Per issue |
|---|---|---|
| type | `bug` `feature` `refactor` `chore` `docs` | 1 |
| priority | `P0` `P1` `P2` | 1 |
| area | 8 values below | 1 |
| platform | `platform:web` `platform:flutter` `platform:react-native` `platform:ios` `platform:android` `platform:desktop` `platform:shared` | 1 |
| helper | `needs-decision` `blocked` | 0–1, removed when resolved |

Apply one platform label to each issue and PR. Use `platform:desktop` for desktop app inputs and `platform:shared` for common engines, viewers and tooling. Milestones indicate version scope.

**type** — if several apply, pick the first in this order:

| Label | Meaning |
|---|---|
| `bug` | Behaves differently from the docs |
| `feature` | Adds or changes behavior a user (human or AI agent) can see, including CLI / MCP output, defaults, and wording |
| `refactor` | Same behavior; structure or names change |
| `chore` | Outside product code: build, CI, dependencies, release, repo upkeep, tests only |
| `docs` | Docs only. A PR that changes code and docs takes the code's type |

**priority**

| Label | Meaning |
|---|---|
| `P0` | Stop other work: `main` broken, security or secret leak, the open milestone blocked. Set by the maintainer only; others may suggest it |
| `P1` | Needed for the current milestone's done criteria |
| `P2` | Everything else |

Size and difficulty are not priority.

**area** — one per issue, mapped to a unit in [Architecture §5](../en/architecture.md#5-workspace). At most 8. Adding or changing an area is a decision (RFC).

| Label | Covers |
|---|---|
| `area:core` | `dui-core`: model, pipeline, rules engine, session (Decider), hashing |
| `area:ports` | `dui-ports`: the `TypeOracle`, `Host`, `Renderer` contracts |
| `area:adapters` | `crates/adapters/*` and `packages/ts-sidecar`: language, host, and renderer adapters |
| `area:app` | `dui-app` and `dui`: effect interpreter, cache, CLI, MCP server, canvas server |
| `area:rules` | `rules/` packs and schema, `stacks.toml`, `fixtures/` |
| `area:canvas` | the GPUI viewer (`adapters/render-gpui`, `apps/desktop`) and `packages/schemas` |
| `area:docs` | `docs/`, READMEs, `CONTRIBUTING.md`, `AGENTS.md` |
| `area:tooling` | `tools/check`, CI workflows, license and dependency checks, Renovate config |

Other labels are not used, including GitHub's defaults such as `documentation`, `enhancement`, `question`, `duplicate`, `wontfix`, and `invalid`. Deleting old labels is irreversible and needs maintainer approval (§8).

### 4.3 Keep issues current

Decided 2026-12-30. dui is open source, and work is driven by issues.

- No work starts without an issue, small changes and agent tasks included. Every PR names its issue with `Closes #N` or `Refs #N`.
- The issue is the public record. The plan, decisions with their reasons, measured results and remaining gaps go there. Chats and agent threads are not visible to contributors.
- Never write private paths, machine names, costs or account data into an issue.

An issue must let someone who has read nothing else continue the work. Whoever causes one of these events updates the issue at that time, not at the end of the day.

| When | Update |
|---|---|
| Work starts or changes owner | Board status, and the assignee or a comment that says the work is taken. Check that the baseline and the done criteria still hold on current `main` |
| The scope, order or approach changes | Edit the issue body so that it states only what is valid now. Add a dated comment with what changed, why, and the maintainer's words if they decided it |
| A decision replaces another issue's plan | Link both issues. Park or close the replaced one with the reason |
| A PR opens | `Closes #N` for the full task, `Refs #N` for a part. The board status stays `In progress` |
| A PR merges | Tick the done criteria that it proved, with the PR link. Close the issue when all are met. Otherwise name the next step |
| A problem is found outside the task | Open its own issue with a reproducer. Do not widen the current one |
| A priority changes | Priority label and milestone together |

- **Pinned issues**: at most 3. They hold the current plan and the largest running work. The lead unpins them when they close.
- **Regular check**: before each scheduled status report, the lead compares open PRs, merged PRs and the maintainer's decisions since the last report with the issues, milestones and board, and corrects the differences. The report names what could not be corrected.
- **Lasting rules** still go into the owning doc (§1). The issue links to them.

## 5. Milestones and versions

[Module boundaries and versions](modules.md)

One milestone = one version. Names are `vX.Y.Z` only. The description gives the goal in 1–3 lines and links the goal section in the docs.

| Rule | Detail |
|---|---|
| Open milestones | At most 2: current and next |
| Due dates | Only when the maintainer sets one. If a due date passes, move the remaining issues to the next milestone and close it |
| Versioning | Open only the current and next milestones. Keep later work as P2 in the next backlog until its version opens. Use the [platform sequence](roadmap.md#visual-priority) for assignments. Preserve closed milestones under an archive prefix when reusing a number. |
| Channels | nightly `vX.Y.Z-nightly.YYYYMMDD.N` → release candidate `vX.Y.Z-rc.N` → release `vX.Y.Z` |
| Tags | All product channels are paused under the [platform gate](roadmap.md#release-gate). Existing approval requirements still apply. |
| Release notes | Built from the PRs merged in that milestone. Past CHANGELOG entries and Releases are never edited |

The website and source installer use the highest published stable tag, or `main` when there are no stable tags. An exact release tag must match the Cargo workspace version. An untagged checkout reports `X.Y.Z-dev+<commit>` and a null `tag`; a source archive reports `X.Y.Z-dev`. Update checks compare against stable tags and offer the matching stable version for a development build. Keep pending notes under `## [Unreleased] — vX.Y.Z` in all three changelogs. When the approved tag is published, move those notes to its dated release heading and update the Unreleased comparison link.

`.github/workflows/release.yml` only verifies packages on manual dispatch. It cannot publish assets or update Homebrew.

## 6. Projects board

One board for the repo. Progress state lives only in its `Status` field.

```mermaid
stateDiagram-v2
  [*] --> Todo: issue planned
  Todo --> InProgress: work starts
  InProgress --> Done: PR merged, criteria met
  Done --> [*]
```

| Rule | Detail |
|---|---|
| Status values | `Todo`, `In progress`, `Done`. An issue with an open PR stays `In progress`; the linked PR shows the review. Being blocked is the `blocked` label, not a status |
| Views | By milestone, by area, `needs-decision`. More views are fine; more boards are not |
| Extra fields | None |
| Issues | Every open issue is on the board. Issue bodies do not carry status |

## 7. Pull requests

```mermaid
flowchart LR
  A[Branch from main] --> B[Commits with<br/>Signed-off-by]
  B --> C[PR: Closes #N<br/>checks + evidence]
  C --> D{Checks pass?<br/>No conflicts?<br/>No review blockers?}
  D -->|yes| E([Merge])
  D -->|no| B
```

**Branches and commits**

| Rule | Detail |
|---|---|
| Branch | `feat/`, `fix/`, `refactor/`, `chore/`, `docs/` + a short name. Target `main` |
| Commits | Conventional Commits (`feat:`, `fix:`, `docs:` …), each signed off with `git commit -s` ([DCO](../../CONTRIBUTING.md#1-sign-off-every-commit-dco)). Unsigned commits cannot be merged |
| Merge method | Merge commit (not squash), so every original commit keeps its sign-off |

**PR body**

| Field | Content |
|---|---|
| Summary | What changed and why, 1–3 lines |
| Links | `Closes #N`; the doc sections or RFC it follows |
| Checks | The checks that apply (below) and their results |
| Evidence | Rendered images or CLI / MCP output for behavior changes |
| Docs | Docs changed, or "no doc change" and why |
| Approval | For an irreversible step, the maintainer's approval quoted with its date |

**Checks that apply** — the CI checks in [Architecture §6.2](architecture.md#62-automated-checks-ci-fails-on-any-violation): workspace lints, core purity, `npm run check:deps`, `npm run check:licenses`, `npm run support:matrix -- --check` freshness, and fixtures. When crate sources, Cargo manifests or other inputs that Rust builds and tests read change, the `Rust workspace tests` workflow runs `cargo test --locked --workspace`; this covers the touched crates' tests and `insta` snapshots, including every `dui` integration test target. Docs-only PRs need no CI; the author checks that links resolve and that the three languages keep the same structure (below). A failing check is fixed in the code, never by loosening the check.

**Draft PRs run a part of the checks**. On a draft, `Source style` runs only `style-source`, and `Rust workspace tests` tests only the changed crates, without `browserless_expand_cli`. Leaving draft runs all checks on the same commit, so leave draft as soon as the work is ready for a full check. A draft has no check named `cargo test --locked --workspace`, `style`, `render-web` or `pictures`. GitHub can drop the event when a push and leaving draft come within seconds of each other. If these names do not appear, turn the PR into a draft and back.

**Compare PR captures locally**. Build `dui` in the clean base checkout. From the head checkout run `cargo run --locked -p dui-check --example pr-captures -- DUI BASE_DIR HEAD_DIR BASE_SHA HEAD_SHA`. Pass the base executable, both checkout paths and both full commit IDs. Set `DUI_CHROMIUM` for this opt-in verification. The Rust driver runs the same executable on both sides, prepares the Workspace build from indexed files and checks each archive in a fresh home. Exit `0` means no new regressions, `2` means inconclusive and `5` means a regression. A project present on only one side is listed separately. Run `cargo test --locked -p dui-check --example pr-captures` for the offline cases.

**PR verification edits (decided 2026-12-12, [#1041](https://github.com/de-novo/dui/issues/1041))** — `.github/workflows/pr-verification.yml` keeps `pull_request` `edited` in its trigger types, `permissions: contents: read`, and its single non-skipping `Compare base and head captures` job. GitHub has no separate base-retarget trigger and lets authors change `title`, `body`, and `base` together; omitting `edited` drops retarget coverage, workflow-level concurrency applies before job guards, conditional `skipped` jobs count as passing and can mask prior failures, and there is no atomic, unprivileged way under `contents: read` to prove and reuse an authoritative verdict for a `(PR, base ref, base SHA, head SHA, verifier)` tuple across concurrent runs, re-runs, base advances, and fork PRs.

To avoid unnecessary restarts without weakening the gate:

1. Include available CLI output, checks, and evidence in the initial PR body when opening the PR.
2. Use ordinary PR comments for interim updates while **Compare base and head captures** is queued or running.
3. Batch any required final PR body corrections into one edit after the comparison finishes, then wait for that run and verify its reported base and head SHAs before merging.

Any future change that reuses results across metadata-only edits must preserve read-only permissions and satisfy this acceptance matrix (enforced by `tools/check/examples/pr-captures/policy.rs`):

| Event or state | Required outcome |
|---|---|
| Open, reopen, synchronize including force-push | Run a fresh comparison on the event pair |
| Base retarget, including same SHA or simultaneous title/body changes | Run a fresh comparison |
| Title only, body only, or both after success | Reuse only proven current evidence for the same PR, base ref and SHA, head SHA and verifier, with no superseding attempt |
| Edit after base advances on the same ref, or head changes | Compare the new pair even if the edit lists only metadata |
| Edit during queued or active work, repeated edits, late edit racing a push or retarget | Preserve pending and running comparisons and their real conclusions. No substitute pass |
| Edit after regression (5), inconclusive (2), setup failure, timeout, cancellation or during retry | No skip or synthetic success. Only a genuine passing comparison can establish a pass |
| Missing, unknown or mixed changes, fork with limited data, unavailable or stale evidence | Compare when inputs are known. Otherwise block pending evidence. Never elevate permissions |
| No delivered run, including merge conflict | No inference of success. Require evidence for the resolved pair before merge |

**Three-language docs rule** — every doc change follows the [translation rules](../i18n.md#rules):

- Change the English file first. In the same PR, update `zh-CN` and `ko`, or add the "outdated" banner to each file not updated.
- Numbers, links, code, tables, and diagrams stay identical. All three files keep the same headings, tables, and code blocks.
- Code that changes a spec or a term ships with the doc change, in the same PR or after a docs PR is merged.

**Merge conditions** — a PR is merged when all three hold:

1. All required checks pass.
2. No merge conflicts with `main`.
3. No unresolved review blockers.

For the first condition, `cargo test --locked --workspace`, `style`, `render-web` and `pictures` must each be green on the exact head commit. A missing, skipped or cancelled check is not a pass: run it again. `cargo test --locked --workspace` may be missing only when the PR changes no file that starts `Rust workspace tests`.

Then the lead (the maintainer, or an agent assigned to the repo) may merge without further approval. One PR, one purpose.

A temporary exception to these conditions needs the maintainer's decision. Record its scope, its end and the checks that replace it in the pinned plan issue. It never covers DCO, conflicts or review blockers.

## 8. Approvals

Reversible work is done directly and reported in a batch. Irreversible work waits for the maintainer.

| Done directly, then reported | Needs the maintainer's explicit approval |
|---|---|
| Adding or changing labels, milestone and board assignment | Making the repository or any artifact public |
| Rewriting issues, closing finished or duplicate issues | Release candidate and release tag pushes, publishing packages |
| Merging PRs that meet §7 | Force-push, rewriting `main` history, skipping checks (`--no-verify`) |
| Doc cleanup, branch cleanup | Deleting labels, milestones, Discussions, or other GitHub objects |
| Local packaging checks | Spending money, adding paid services |

An agent's agreement is not approval. Ask for several irreversible items in one batch. If the maintainer does not answer within 24 hours, do only the reversible part of the recommendation and keep waiting for the rest.

Never put secrets, tokens, one-time codes, or private data in the repo, issues, PRs, or Discussions.
