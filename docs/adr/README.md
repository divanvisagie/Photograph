# Architecture Decision Records

This directory holds ADRs for Photograph — short records of significant architecture decisions,
written at the time they're made, following Michael Nygard's format as popularized by Martin
Fowler: <https://martinfowler.com/bliki/ArchitectureDecisionRecord.html>.

## When to write one

Write an ADR when a decision is:

- Hard, or expensive, to reverse once other code depends on it.
- Not obvious from reading the code — a "why", not a "what".
- The kind of thing that'll get re-litigated later without a record ("didn't we already decide
  this?").

Small, reversible choices don't need one. Rule of thumb: if you'd want to explain the choice to a
new contributor in a paragraph beyond what the code itself shows, it's ADR-sized.

An ADR is a point-in-time record of *a decision as it was made*, including the options considered
and rejected. It does not get rewritten later — a decision that reverses or replaces an earlier one
gets its own new ADR that supersedes the old one, which stays in place with its status updated.

## Convention

- One file per decision: `NNNN-short-kebab-title.md`, numbered sequentially, zero-padded to 4
  digits. Numbers are never reused, even for a decision that gets reversed.
- Start from [`0000-template.md`](0000-template.md) — copy it, don't write from scratch.
- `Status` is one of: `Proposed`, `Accepted`, `Rejected`, `Deprecated`, or `Superseded by
  ADR-NNNN` (linked to the superseding record).
- Every new ADR gets a row in the index below.
- Keep records short — a paragraph or two per section is normal. An ADR documents a decision and
  its reasoning, not a design document.

If you're working with Claude Code in this repo, `.claude/skills/adr/SKILL.md` automates the
mechanics of adding one.

## Index

| # | Title | Status |
|---|-------|--------|
| [0001](0001-platform-packaging-linux-and-macos.md) | Support Linux and macOS via platform-specific packaging | Superseded by [ADR-0008](0008-drop-macos-packaging.md) |
| [0002](0002-edit-state-sidecar-persistence.md) | Persist edit state via per-image JSON sidecar files | Accepted |
| [0003](0003-require-vulkan-gpu.md) | Require Vulkan GPU (prefer discrete, allow integrated) for normal runtime | Superseded by [ADR-0020](0020-portable-gpu-backend-selection.md) |
| [0004](0004-cpu-fallback-debug-only.md) | Allow CPU fallback only with explicit debug env flag | Accepted |
| [0005](0005-shared-preview-export-backend.md) | Use one GPU pipeline for both preview and export | Accepted |
| [0006](0006-preview-cancellation.md) | Keep async preview generation/cancellation semantics | Accepted |
| [0007](0007-guard-parity-tests.md) | Use parity tests with guarded fill-skip behavior | Accepted |
| [0008](0008-drop-macos-packaging.md) | Drop macOS packaging, ship Linux .deb only | Superseded by [ADR-0011](0011-restore-macos-metal-backend.md) |
| [0009](0009-raw-highlight-recovery.md) | Apply highlight recovery during RAW develop, before sRGB gamma | Accepted |
| [0010](0010-snap-packaging-vulkan-gpu-2404.md) | Package for Linux via snap, using the gpu-2404 content interface for Vulkan | Superseded by [ADR-0016](0016-drop-snap-packaging.md) |
| [0011](0011-restore-macos-metal-backend.md) | Restore macOS support via a Metal GPU backend | Superseded by [ADR-0012](0012-drop-macos-support-linux-only.md) |
| [0012](0012-drop-macos-support-linux-only.md) | Drop macOS support; Photograph is Linux-only | Superseded by [ADR-0024](0024-macos-again-released-by-ci.md) |
| [0013](0013-network-mounts-deb-only.md) | Network drive browsing is .deb-only; the Snap build disables it | Superseded by [ADR-0015](0015-drop-specialized-network-mounts.md) |
| [0014](0014-unify-grid-selection-model.md) | Unify grid selection to drive fullscreen view, filmstrip, and Render targeting | Accepted |
| [0015](0015-drop-specialized-network-mounts.md) | Drop specialized network-mount logic in favor of local mounts | Superseded by [ADR-0017](0017-discover-mounts-for-sidebar.md) |
| [0016](0016-drop-snap-packaging.md) | Drop Snap packaging; ship Linux .deb only | Accepted |
| [0017](0017-discover-mounts-for-sidebar.md) | Discover storage and network mounts for the sidebar | Accepted; GVfs discovery superseded by [ADR-0029](0029-browse-and-mount-network-shares-through-gvfs.md) |
| [0018](0018-spot-removal-in-source-coordinates.md) | Spot removal (clone and heal) as the first pipeline stage, in source-image coordinates | Accepted |
| [0019](0019-painted-adjustment-masks.md) | Painted adjustment masks stored as brush strokes | Accepted |
| [0020](0020-portable-gpu-backend-selection.md) | Select each platform's primary GPU backend instead of Vulkan only | Accepted |
| [0021](0021-follow-desktop-color-scheme.md) | Follow the desktop's light/dark setting through the XDG portal | Accepted |
| [0022](0022-draw-own-window-frame.md) | Draw Photograph's own window frame | Accepted |
| [0023](0023-tools-show-all-geometry.md) | The spot and mask tools show all of the edit's geometry | Accepted |
| [0024](0024-macos-again-released-by-ci.md) | Ship a macOS build again, with every release built on GitHub from one `make release` | Accepted |
| [0025](0025-build-on-patina.md) | Build on Patina: its frame, appearance watcher and skins | Accepted (menus Proposed); its Photograph skin superseded by [ADR-0028](0028-dark-orange-by-default.md) |
| [0026](0026-sidebar-folder-tree.md) | A folder tree in the sidebar, from Patina | Accepted (layout Proposed) |
| [0027](0027-render-top-right-gpu-in-status-bar.md) | Render at the top right, GPU status in a status bar | Accepted |
| [0028](0028-dark-orange-by-default.md) | Dark Orange by default, dark whatever the desktop's setting | Accepted |
| [0029](0029-browse-and-mount-network-shares-through-gvfs.md) | Browse and mount network shares through GVfs, as Files does | Accepted |
| [0030](0030-release-an-appimage.md) | Each release ships an AppImage beside the `.deb` and `.dmg` | Accepted |

## Decision Relationship

```mermaid
flowchart TD
    P1[0001: Linux + macOS packaging] --> P8[0008: Drop macOS]
    P8 --> P11[0011: Restore macOS, Metal backend]
    P11 --> P12[0012: Drop macOS, Linux-only]
    P12 --> P24[0024: macOS again, released by CI]
    P24 --> AI[0030: Release an AppImage]
    P12 --> A[0003: Vulkan GPU policy]
    A --> B[0004: Debug-only CPU fallback]
    A --> C[0005: Shared preview/export GPU contract]
    C --> E[0007: Strong parity checks]
    D[0006: Generation cancellation] --> C
    D --> E
    F[0009: RAW highlight recovery] --> C
    T[0021: Follow desktop light/dark] --> W[0022: Own window frame]
    T --> PA[0025: Built on Patina]
    W --> PA
    PA --> TR[0026: Sidebar folder tree]
    PA --> SB[0027: Render top right, status bar]
    PA --> DO[0028: Dark Orange by default]
    M17[0017: Discover mounts for the sidebar] --> N29[0029: Network shares through GVfs]
```

## Revisit Triggers

- The window frame misbehaves on a desktop — it now comes from Patina, so fix it there (see
  [ADR-0025](0025-build-on-patina.md)).
- GPU texture-size limits materially impact export workflows.
- Future `wgpu`/driver changes require backend policy adjustments.
- The GPU pipeline needs Vulkan-only features, or the macOS build keeps breaking releases — the
  point to drop the `.dmg` again rather than hold Linux back (see
  [ADR-0024](0024-macos-again-released-by-ci.md)).
- Storefront discovery (App Center, Flathub) or sandboxed installs become a priority again — see [ADR-0016](0016-drop-snap-packaging.md) for why the Snap was dropped and the Flathub/APT-repo options.
