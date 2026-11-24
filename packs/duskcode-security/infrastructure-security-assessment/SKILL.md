---
name: infrastructure-security-assessment
description: "Assess authorized infrastructure, cloud and network exposure: listeners, segmentation, IAM, storage, secrets and workloads, with configuration and effective-access evidence. Use for in-scope ranges, hosts, cloud accounts or IaC. Not for application logic (web and API skills) or directory paths (ad-security-assessment)."
source: "Duskcode"
author: "Duskcode"
license: MIT
tags: [security, assessment]
---

# Infrastructure assessment

Use security-assessment for scope, stages, bounds and evidence.
Authorized testing only: act on the assigned in-scope targets with the supplied
identities and methods; anything else is a lead for the parent.

## Surface

Begin from supplied ranges/resources and source/IaC/service inventory; reconcile
DNS, listeners, routing, firewall/security-group policy, management endpoints,
host/service versions, containers/workloads and identity relationships. Track cloud
accounts/projects, regions and resource ownership separately; discovered peers are
leads for the parent.

## Tools and bounds

Choose exposed provider/network/MCP capabilities or installed protocol clients and
scanners only after capability inspection. Use finite host/port sets, request rates,
timeouts and retries; prefer passive/configuration evidence and read-only account
queries where sufficient. Distinguish blocked, refused, timed-out and reachable
observations. A banner or version match alone does not prove affected configuration
or exploitability; check relevant primary advisories before a vulnerability claim.

## Checks

Trace effective IAM/service permissions, anonymous/storage access, secret delivery,
network segmentation, workload isolation, supply chain and public management access.
Validate relevant hypotheses with synthetic resources/data and allowed/denied pairs;
separate configured policy from effective runtime behavior. Use actual provider
semantics and record baseline, identity, resource and API/protocol observations.

## Limits and report

New roles, credentials, deployments, host changes, disruption and deletion are
separate operations requiring corresponding scope. Return AD or application/API
leads with prerequisites to the parent; do not silently pivot. Report redacted
resource references, evidence level, cleanup, missing access/coverage and correction
or retest criteria, without claiming all infrastructure is secure.

## Workspace

Load security-assessment and read its `references/workspace.md` before any workspace
write. Redacted evidence goes to `.security/<category>/<safe-target>/attempt-<n>/`,
with `<category>` `infrastructure` for hosts and networks and `cloud` for provider
accounts and resources.
Work only on the assigned category/target/attempt and never write
`.security/status.json`: send phase deltas and discoveries for other targets or
categories to the coordinator. Preserve existing files and resume from recorded
evidence.
