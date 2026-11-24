---
name: api-security-assessment
description: "Assess an authorized REST, GraphQL or gRPC API: reconcile contracts, then test object, function and property authorization, input handling and business flows with paired evidence. Use for in-scope endpoints and API leads from web or mobile work. Not for browser/DOM behavior (web-security-assessment)."
source: "Duskcode"
author: "Duskcode"
license: MIT
tags: [security, assessment]
---

# API assessment

Use security-assessment for scope, stage gates and evidence.
Authorized testing only: act on the assigned in-scope targets with the supplied
identities and methods; anything else is a lead for the parent.
Use OWASP API Security Top 10 as a risk taxonomy, not an assertion that a fixed
checklist proves security.

## Surface

Reconcile supplied OpenAPI/GraphQL/gRPC contracts, source handlers, proxy traffic
and web/mobile leads. Record endpoint or operation, method, content type, parameters,
object IDs, auth scheme, roles/tenants, version and provenance. Introspection and
schema retrieval must follow scope; do not assume enabled features or tool support.

## Authorization matrix

Build a small permission matrix with provided principals and synthetic objects:

- owner;
- same-role non-owner;
- other tenant;
- lower privilege;
- anonymous/expired context, where supplied.

Test object, function and property authorization across reads, writes, lists,
exports and nested/batch operations. Verify persisted effects and response
filtering; changing an identifier or receiving 200 alone proves no bypass.

## Inputs and flows

Select targeted malformed inputs and finite fuzz corpora from the contract and
observed validation boundaries. Compare valid/invalid controls. Assess token/session
lifecycle, mass assignment, injection, SSRF, pagination/resource limits and replay or
idempotency when relevant. Use small deterministic requests and synthetic transactions;
resource exhaustion or financial/business side effects require corresponding scope.

## Tools and evidence

Use exposed API/proxy tools or installed HTTP clients; verify actual schemas and
flags first. Preserve redacted request/response and state evidence with principal,
object and baseline IDs. Hand off unresolved server prerequisites and client leads;
separate contract discrepancies, confirmed defects and unexecuted hypotheses.

## Workspace

Load security-assessment and read its `references/workspace.md` before any workspace
write. Redacted evidence goes to `.security/api/<safe-target>/attempt-<n>/`.
Work only on the assigned category/target/attempt and never write
`.security/status.json`: send phase deltas and discoveries for other targets or
categories to the coordinator. Preserve existing files and resume from recorded
evidence.
