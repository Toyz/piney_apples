---
number: 666
title: Widescreen is the world's - the desktop and the videos stretch whole
date: 2026-12-19
area: render
files: crates/piney-desktop/src/camera.rs
started: 2026-12-19T12:48:11+13:00
took: 2m
---

# 666. Widescreen is the world's - the desktop and the videos stretch whole

[[0664]] put the widescreen scale inside the desktop's own `view_screen`, the shared computation, so that everything projecting through it would widen at once. One evening of play showed the cost: the mail and forum pages of the desktop come out wrong, their 3D backdrop widened while the 2D layout over it is not, the two no longer meeting at the edges. The diagnosis is the mixture: anywhere a screen composites projection content with screen-space layout, widening only the projection breaks the fit. The world is the one place free of it, because everything in its frame is the world - the interface floats over it with no edge to meet.

The fix is a scoping, not a reworking: the scale comes out of the shared computation and stays only in the world camera's own copy of the matrix ([[crates/piney-world/src/camera/mod.rs]]'s `view_screen()`, where [[0664]] also put it). The desktop's pages, the streamed scenes and the movies go back to the game's own projection and stretch whole with the interface - which is what the player asked of the videos in particular: they fill the frame as one bilinear sprite in screen space, so they were never going to widen, and a stretched movie is at least a full one. The in-world event cameras keep the widescreen, being the world camera; the streamed cinematics do not, their framing and letterboxing composed for the 4:3 frame.

What this rules out is the purist's alternative: rebuilding the desktop's layout for widescreen, repositioning every panel and menu edge the way some PCSX2 patches' authors hand-edit HUDs. The port's own docs note how much of that layout is data drawn for the 4:3 frame; the player's ask was explicitly narrower - the world, with the rest simply correct.

Verification is the same arithmetic as [[0664]]'s, plus the scoping argument: the desktop camera tests pass unchanged, the world's wiring test still pins the scale on the world's matrix, and nothing outside piney-world reads the scaled matrix - checked by tracing every consumer of the shared computation. What still waits on play is [[0664]]'s open question, now the only one: how the wider world reads at its edges.

**Still unknown:** whether the sky and mountain layers cover the wider angles in the open fields, and whether any in-world event framing reads wrong with its edges showing - [[0664]]'s question, narrowed to the world where it belongs.
