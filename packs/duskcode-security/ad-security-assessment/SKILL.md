---
name: ad-security-assessment
description: "Assess an authorized Active Directory environment: map trusts, delegation, ACLs, GPOs and certificate services, and validate assigned identity-control hypotheses. Use for in-scope domains or forests with supplied identities. Not for host, network or cloud exposure (infrastructure-security-assessment)."
source: "Duskcode"
author: "Duskcode"
license: MIT
tags: [security, assessment]
---

# Active Directory assessment

Use security-assessment for scope, bounded enumeration and evidence.
Authorized testing only: act on the assigned in-scope targets with the supplied
identities and methods; anything else is a lead for the parent.
Treat domain, forest, tenant, host and identity boundaries as separate scope inputs.
Use MITRE ATT&CK as a technique taxonomy where relevant, not as evidence of compromise.

## Enumeration

Start with supplied inventory and authorized directory/DNS observations. Record
domains/trust directions, DCs, LDAP/Kerberos services, groups, delegated rights,
GPOs, certificate services and privileged administration paths relevant to scope.
Prefer read-only queries with provided identities; finite filters/page sizes and
concurrency prevent accidental directory-wide load. Verify tool capability and
collection behavior before invoking directory collectors or graph analysis.

## Hypotheses

Prioritize effective permissions, delegation/trust misconfiguration, ACL inheritance,
authentication policy and certificate-template leads using actual directory values
and prerequisites. A graph path or tool label is a hypothesis until each necessary
edge, identity context and effective permission is supported. Distinguish readable
metadata from usable credential material and potential privilege from exercised access.

## Validation

Validate with minimal synthetic or explicitly assigned objects and a denial/control
case. Each of these requires its own supplied authorization and limits; never infer
them from an enumeration assignment:

- credential acquisition;
- password spraying;
- relay/coercion;
- ticket abuse;
- changes to directory or host state.

Stop at sufficient proof, record residual effects and return cross-forest/cloud/host
leads to the parent. Redact identity secrets and unrelated directory data from reports.

## Workspace

Load security-assessment and read its `references/workspace.md` before any workspace
write. Redacted evidence goes to `.security/ad/<safe-target>/attempt-<n>/`.
Work only on the assigned category/target/attempt and never write
`.security/status.json`: send phase deltas and discoveries for other targets or
categories to the coordinator. Preserve existing files and resume from recorded
evidence.
