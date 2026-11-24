---
name: web-security-assessment
description: "Assess an authorized web application: bounded crawl, targeted fuzzing and browser/server evidence for XSS, CSRF, sessions, CORS, uploads, SSRF and caching. Use for an in-scope site, origin or web UI. Not for API contracts (api-security-assessment) or source-only review."
source: "Duskcode"
author: "Duskcode"
license: MIT
tags: [security, assessment]
---

# Web assessment

Use security-assessment for scope, stage gates, bounds and evidence handoffs.
Authorized testing only: act on the assigned in-scope targets with the supplied
identities and methods; anything else is a lead for the parent.
Use OWASP WSTG as a coverage taxonomy, selecting relevant tests rather than claiming
full coverage. Record the consulted version/reference when using specific guidance.

## Surface

Start with origins, virtual hosts, technologies, auth states and source routes.
Reconcile browser navigation, proxy traffic, forms, JavaScript routes and declared
APIs. Crawl allowed origins with separate anonymous/authenticated coverage; record
methods, inputs, state-changing actions and unvisited paths. Return discovered API
routes/specs and token/role context to the parent for API work.

## Tools and bounds

Use available browser/proxy/MCP tools for actual traffic and DOM behavior; shell
HTTP clients or crawlers may complement them when installed. Inspect schemas/help
and capabilities first. Do not claim browser execution from an HTTP-only response.
Select finite parameter/path corpora from observed inputs; compare content,
redirects and timing to a baseline, not merely status codes. No unbounded path
brute force, and no automated form submission outside the assigned operation policy.

## Checks

Validate what the surface makes relevant: XSS/DOM encoding, CSRF/session flows,
origin/CORS decisions, upload/path handling, SSRF, caching and proxy/parser
boundaries. Use synthetic markers and controlled endpoints within scope.
Distinguish:

- reflection from execution;
- a missing header from exploitability;
- DNS/HTTP reachability from data access.

Reproduce candidate/control behavior with exact auth state and browser/server
baseline. Report untested client behavior and any unavailable out-of-band callback
endpoint.

## Workspace

Load security-assessment and read its `references/workspace.md` before any workspace
write. Redacted evidence goes to `.security/web/<safe-target>/attempt-<n>/`.
Work only on the assigned category/target/attempt and never write
`.security/status.json`: send phase deltas and discoveries for other targets or
categories to the coordinator. Preserve existing files and resume from recorded
evidence.
