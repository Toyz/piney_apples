---
number: 664
title: True widescreen - the world renders wider, the frame stretch undoes it
date: 2026-12-19
area: render
files: crates/piney-desktop/src/camera.rs, crates/piney-world/src/camera/mod.rs, crates/piney-world/src/field/area.rs, crates/piney-world/src/draw.rs, crates/piney-game/src/lib.rs, crates/piney-game/src/settings/table.rs
started: 2026-12-19T11:29:10+13:00
took: 19m
---

# 664. True widescreen - the world renders wider, the frame stretch undoes it

The 16:9 picture shape of [[0660]] stretched the finished 4:3 frame wide, the world flattening with everything else. It now renders the world widescreen for real, the way PCSX2's widescreen patches do it: the projection's horizontal view widens so more of the world is visible to the sides, compressed into the same 4:3 frame, and the presentation's stretch - which the port already did - undoes the squeeze exactly. The world stands at its own proportions on a wide window; the interface, drawn in screen space outside the projection, simply stretches as it did before.

The arithmetic is one multiplication. The projection matrix the EE computes (`ccSetViewScreenClipMatrix`, documented in docs/engine/desktop.md) scales x by `scrz * ax` where `scrz = W / (2 tan(fov/2))` - smaller is a wider view. Times (4:3)/(16:9) = 0.75 the horizontal field of view widens by exactly the ratio the presentation stretches by, so a feature's screen position is where a true widescreen render would put it. The vertical is untouched. At exactly 1.0 - the 4:3 shape - the matrix is the game's own bit for bit, which the existing bit-exact camera tests pin down without knowing anything changed.

What made this cheap is the port's shape: the matrix is computed in Rust, in two places. [[crates/piney-desktop/src/camera.rs]] recomputes it in the EE's arithmetic for the desktop's and the streams' views, and its test proves the result is the const [[crates/piney-world/src/camera/mod.rs]] bakes for the world camera. A global scale (the same shape as the draw distance's of [[0662]]) goes in the desktop's `view_screen` itself, so streams and the desktop's 3D layer inherit it; the world camera's two `cameraSet` sites and the shadows' view take it through a `view_screen()` that scales the const. Both `cameraSet` sites rebuild `world_screen` fresh every frame, so the setting is live and save states carry nothing. Effects and sprite billboards receive the matrix down the Camera struct; they never compute their own.

The danger in every widescreen hack is culling: objects vanishing at the new edges because the game decides visibility with the old frustum. This game culls in the luckiest way possible - `mc0_CheckBoundingBoxShadow` projects the model's box corners through the very same `world_screen` matrix and tests them against the frame's pixel bounds, so the cull can never disagree with the render: whatever compresses into the frame passes the cull, whatever does not was invisible anyway. Nothing had to change there, and that is worth understanding as luck rather than design - a view-space frustum cull would have needed the same treatment as the matrix.

The interface is the deliberate casualty, as the user asked for: the HUD, the menus, the desktop's mail and forums and the pre-rendered movies are 2D in the frame and stretch, the classic PCSX2 widescreen look. What the tests cannot say - the verification is arithmetic again: the wide-x test in the desktop's camera, the wiring test in the world's - is what the wider view shows at its edges. The sky and mountains are world geometry sized for the 4:3 view; at glancing angles the wider frame may see past them where the fog does not cover, the same artifact the draw distance already risks, and event cameras framed for 4:3 will show more of a scene's edges than the direction intended.

**Still unknown:** how it looks in play - in particular whether the sky and mountain layers cover the wider angles in the open fields, whether any event framing reads wrong with its edges showing, and whether the desktop's own 3D layer (which inherits the scale, the user not minding either way) sits oddly against its stretched 2D interface.
