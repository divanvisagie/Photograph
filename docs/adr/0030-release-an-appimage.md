# 0030. Each release ships an AppImage beside the .deb and .dmg

Date: 2026-12-24

## Status

Accepted. The user asked for AppImages the same way UnAmp does them, in the build process and on
the website. UnAmp's record is its
[ADR-0034](https://github.com/divanvisagie/UnAmp/blob/master/docs/adr/0034-release-an-appimage.md).

## Context

A release ships a `.deb` for Ubuntu and Debian and a `.dmg` for macOS, built by the release
workflow from the tag ([ADR-0024](0024-macos-again-released-by-ci.md)). Linux users on other
distributions had only crates.io or a source build, which need a Rust toolchain and GLib headers.

A sandboxed package was already ruled out: a photo browser needs to reach arbitrary locations
([ADR-0016](0016-drop-snap-packaging.md)). An AppImage isn't sandboxed.

## Decision

`make appimage` runs `scripts/appimage.sh`, copied from UnAmp's: the release binary, the launcher
and the icon in an AppDir, packed by appimagetool, which is fetched once if it isn't on the PATH.
Nothing else is bundled: libc, GLib/GIO and the Vulkan loader and driver come from the system.

The release workflow runs it on `ubuntu-22.04`, as it does the `.deb`, so the glibc it needs stays
as old as the `.deb`'s. The release gets one file, `Photograph-<version>-x86_64.AppImage`, with no
unversioned copy. The website has a download button for it under Linux, and
`scripts/update-site-links.sh` points it at each new release with the others.

## Consequences

- One file runs on most x86-64 Linux distributions, without installing anything or root.
- An AppImage doesn't update itself or add Photograph to the desktop's menus or Open With; the
  `.deb` stays the way to install it properly.
- A distribution without GLib or a Vulkan loader can't run it. Bundling GLib is the next step if
  someone hits that.
- appimagetool comes from its `continuous` release, not a pinned version, so a change there can
  break a release build. Pin it if that happens.
- A release waits for a third package job before it is published.
