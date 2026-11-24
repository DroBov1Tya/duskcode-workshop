---
name: mobile-security-assessment
description: "Assess an authorized Android or iOS app: package, device behavior and backend boundaries, keeping package, emulator, device and backend evidence apart. Use for an in-scope APK/IPA, a build on a test device or a mobile client. Backend routes it finds go to api-security-assessment."
source: "Duskcode"
author: "Duskcode"
license: MIT
tags: [security, assessment]
---

# Mobile assessment

Use security-assessment for scope, stage handoffs and evidence.
Authorized testing only: act on the assigned in-scope targets with the supplied
identities and methods; anything else is a lead for the parent.
Use OWASP MASTG and MASVS as assessment references; record applicable platform/build
and consulted reference rather than implying certification or exhaustive coverage.

## Surface

Inventory platform, package/build/signature, supplied source, device/emulator,
permissions and test identities. Map storage, logs/backups, exported components,
intents/deep links, WebViews/bridges, IPC, native code, transport and backend endpoints.
Package analysis does not establish device or server behavior.

## Runtime

Inspect available device/package/proxy instrumentation and versions before use
(for example adb, platform tooling or instrumentation only if installed and assigned).
Run the assigned app/build on an authorized device when available. Use synthetic
data and paired cases for component exposure, storage access, WebView/origin rules,
session handling and transport behavior. Keep device modifications, rooting,
certificate installation and instrumentation within the supplied method policy.

## Evidence

Pinning bypass, obfuscation absence or extracted client configuration alone does
not establish a server vulnerability. Verify effective access at the relevant
boundary. Send observed backend/API routes with auth context and provenance to the
parent for a separately scoped API assignment. Return package/source, emulator,
physical-device and backend evidence separately with missing runtime coverage,
cleanup and precise reproduction prerequisites.

## Workspace

Load security-assessment and read its `references/workspace.md` before any workspace
write. Redacted evidence goes to `.security/apk/<safe-target>/attempt-<n>/`
(`apk` is the category for every mobile package; an iOS package is a `kind=resource`
target there).
Work only on the assigned category/target/attempt and never write
`.security/status.json`: send phase deltas and discoveries for other targets or
categories to the coordinator. Preserve existing files and resume from recorded
evidence.
