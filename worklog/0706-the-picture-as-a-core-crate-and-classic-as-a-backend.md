---
number: 706
title: The picture as a core crate and Classic as a backend, nothing drawn differently
date: 2026-12-22
area: render, build
files: crates/piney-render/src/renderer.rs, crates/piney-render/src/gpu.rs, crates/piney-render/src/present.rs, crates/piney-render-classic/src/lib.rs, crates/piney-game/src/render.rs, plans/modern.md
started: 2026-12-22T09:40:32-07:00
took: 1h 57m
---

# 706. The picture as a core crate and Classic as a backend, nothing drawn differently

The first step of the modern pass (plans/modern.md, "Crates") for the
picture: what the game asks to be drawn is now one crate, and what draws it
another. Nothing is drawn differently.

| crate | what it is | before |
| --- | --- | --- |
| `piney-render` | the frame types, the files they name (`Assets`), and with the `gpu` feature the `Renderer` trait, the device (`Gpu`) and the window's `Presenter` | piney-draw, and piney-gs's assets, device and presenter |
| `piney-render-classic` | `Gs`, which draws those frames as the GS does | piney-gs |

The game holds a `Box<dyn Renderer>` and names a renderer in one file,
`crates/piney-game/src/render.rs`. Its tests' pictures come through the same
file, so a second renderer can be put under them there.

## What decided the shape

- **The GPU half of the core is a feature.** Nine crates build frames and only
  the game shows them. Without `gpu`, the core does not depend on wgpu, so
  neither do piney-world and the others when built alone.
- **The device is its own type.** `Gpu` is a device, its queue and whether it
  is lost, and `Gpu::headless` is the one a process's headless renderers
  share ([[467]]). A second renderer would have needed the same three things.
- **`renew(&mut self, gpu)` replaces `renewed(self, device, queue)`.** A
  trait object cannot be taken by value. As before, the files read, the scale
  and the rules' looks are kept, and the rest is made again.
- **The presenter takes a `Picture`**: the drawn frame's view and whether it
  is in field mode, which is all it read of `Gs`.
- No `--renderer` setting yet. It would have one value.

## Checked

`--shot` from both builds (`7181b006` and this one) on Mesa's CPU Vulkan
driver: the title, the desktop, Mac Anu, Dun Loireag, field and dungeon 14,
arena 8, the first model test card, the quit prompt, the console and Mac Anu
at twice the size on each disc, and events 4 and 22 on Infection. A picture
every 20 frames, 1,652 in all, every one the same byte for byte. One scene
(Mac Anu, 120 frames) was drawn twice by the old build and also came out the
same, so a difference would have been the change's and not the driver's.
`--shot` does not go through the presenter; `piney-render-classic`'s
`present_*` tests read its output back.

The crates that build or draw frames pass their tests: piney-render 4,
piney-render-classic 28, piney-mpeg 9, piney-demo 15, piney-stream 46,
piney-effect 44, piney-toppage 14, piney-desktop 76, piney-fieldui 34,
piney-world 140 and piney-game 430. So do piney-viewer 5, piney-eemu 21 and
piney-launcher 75, where only a dependency line or a comment changed.
piney-world has one more marked `ignore` and piney-game 161, which were not
run. The five harnesses that name the renamed crates or draw through them
(`test_demo_rs`, `test_shadow_rs`, `test_lights_rs`, `test_boss_effect_rs`,
`test_toppage_rs`) pass on all four discs: 160 tests, 11 of them skipped on
discs without the boss or the movie drawing they test. The full sweep of [[705]]
was not run again.

**Still unknown:** nothing.
