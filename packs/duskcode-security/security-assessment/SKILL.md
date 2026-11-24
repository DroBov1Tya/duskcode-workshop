---
name: security-assessment
description: "Run an authorized security assessment or penetration test: scope, surface discovery, enumeration, targeted validation and an evidence-backed report, in a `.security/` workspace. Use when asked to pentest, assess or find vulnerabilities in a system the user owns or may test, and to coordinate web, API, mobile, AD and infrastructure work. Not for code review or threat modeling without a target."
links: [duskcode-security/web-security-assessment, duskcode-security/api-security-assessment, duskcode-security/mobile-security-assessment, duskcode-security/ad-security-assessment, duskcode-security/infrastructure-security-assessment]
source: "Duskcode"
author: "Duskcode"
license: MIT
tags: [security, assessment]
---

# Security assessment

## Authorization and scope

- Test only what the user, or the parent's brief, explicitly authorized: targets/
  origins/ranges, identities, allowed methods and effects, exclusions and
  traffic/time limits. Without stated authorization for a target, stop and ask;
  do not probe it to find out.
- Resolve only missing inputs that block an operation. Carry scope and the stricter
  limit forward; discoveries, found credentials and redirects never enlarge them.
- Disruption, destructive or state-changing actions and credential attacks each
  need their own explicit grant; an enumeration assignment does not imply them.

## Workspace

Before dispatch or any workspace write, read
[references/workspace.md](references/workspace.md). In short:

- `.security/status.json` is the queue; evidence goes to
  `.security/<category>/<safe-target>/attempt-<n>/`, with `<category>` one of `web`,
  `api`, `apk`, `ad`, `infrastructure`, `cloud`. Ordinary folders, not Git worktrees.
- Every discovered hostname gets its own record/folder in each relevant category;
  web and API phases of one hostname stay independent.
- The coordinator is the thread that owns the queue (the chat or agent that received
  the assessment) and its only writer. Workers write only their own attempt folder
  and return deltas.
- One active category/target at a time unless the coordinator sets a bounded
  `concurrency`.
- Dispatch to a specialist is two `ask_agent` messages: a bootstrap-only task, then
  a start grant once the returned worker identity and attempt are persisted. The
  worker acknowledges ready and waits for the grant, because `ask_agent` starts it
  before returning its identity.
- No reachable specialist: the coordinator runs the stages itself, sequentially,
  in the same workspace.
- Never replace existing evidence or put secrets in the workspace. Other tracking
  requires explicit user instruction.

## Stages

1. **Scope and capabilities.** Identify baseline/version and environment. Inspect
   exposed tool schemas and installed utilities before choosing them. Prefer an
   available connected capability when suitable; use shell/browser alternatives
   when available. Record missing tools instead of inventing calls or results.
2. **Surface discovery.** Combine supplied inventories, source/configuration,
   manifests/specifications and bounded in-scope observations. Record assets,
   origin/host/service, identity, provenance and coverage. Reconcile discrepancies.
3. **Enumeration and crawl.** Map routes, parameters, objects, service versions and
   trust edges. Bound depth, pages/hosts, requests, concurrency, retries, response
   size and wall time before running. Deduplicate and compare baselines; explicitly
   gate redirects, linked assets, backend hosts and authenticated operations by
   scope. Crawling can trigger state changes: exclude destructive/logout actions
   and honor the assigned operation policy. Fuzz only selected inputs with finite
   corpora and rates, retaining candidate/control pairs. A status anomaly is a lead.
4. **Targeted assessment.** Select hypotheses from observed surface and impact;
   load only the relevant domain skill. Trace source or exercise minimal runtime
   proofs, including a negative/control case. Scanner labels need independent
   validation. Stop when evidence suffices or limits/degradation require a stop.
5. **Verification.** Reproduce findings against the named baseline, check actual
   effects and prerequisites, and retest corrections when assigned. Keep source,
   local fixture, emulator, target runtime and scanner evidence distinct.
6. **Independent review and report.** Return primary evidence to a different
   reviewer through the parent. Report confirmed findings, refuted hypotheses,
   missing coverage, cleanup/residual effects and remediation/retest criteria.
   A clean scoped review is not a claim of complete security.

## Coordination

- Stages are an artifact-based workflow, not a runtime phase API. The coordinator
  sequences siblings; a domain leaf performs its assigned stages without spawning.
- Reuse existing stage evidence when adequate and explain skipped work.
- Parallelize only independent surfaces with clear inputs and resource ownership.
- A lead outside the assignment (an API route found by web or mobile work, a new
  host, another domain) goes to the coordinator with endpoint provenance and auth
  context. Do not start a blind second scan or silently cross the assigned scope.

## Handoff

Read [references/handoff.md](references/handoff.md) when handing off a stage or
reporting findings. Save redacted primary evidence in the assigned category/target/
attempt folder, keeping only what the assignment requires; queue updates go through
the coordinator.
