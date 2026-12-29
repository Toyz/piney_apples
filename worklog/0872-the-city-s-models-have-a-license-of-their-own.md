---
number: 872
title: The city's models have a license of their own
date: 2026-12-28
area: content, build
files: mods/lia-fail/LICENSE-ART.txt, crates/piney-launcher/build.rs, crates/piney-launcher/src/licenses.rs
---

# 872. The city's models have a license of their own

The models and pictures of the city of Lia Fail have a license of their own,
[LICENSE-ART.txt](../mods/lia-fail/LICENSE-ART.txt), by the user's decision: they may be used in
piney apples and its forks, nowhere else, and every use has to give credit. Everything else in the
repository stays MIT or Apache-2.0, the mod's scripts and tables among it.

## What had to be said

The user's words were a sentence. Four things in it can be read two ways, and the text settles them:

- **A fork** is a project whose program is built from this repository's source. Without that, any
  project that copied one file could call itself one.
- **Mods** that run in piney apples or a fork may use the models. They run nowhere else.
- **Pictures and video** of the game running are free. The license is about the files.
- **Changed versions**, in any file format, stay under it, else an export from Blender would be a way
  out.

It covers the two pictures of the town's map as well ([[871]]): one is the models seen from above.

## When it holds from

The models came with [[869]], which was not pushed when this was decided, so nobody was ever given them
under the project's license. The text says that it holds for every revision that has them, because the
commits before this one do too.

## Where it stands

A file beside the mod can be lost when a model is copied. So each of the seven `.glb` files says it in
itself, in `asset.copyright`, the field glTF has for that. Nothing else in them changed: their other
JSON and their data are equal to the commit's before.

The program carries the models, so it carries the text too: `LICENSE-ART.txt` is among the files of the
shipped mod, and the launcher's Licenses page and the downloads' `THIRD-PARTY.txt` have the city as a
part, with its license named however few parts are under it, as the GPL's and the MPL's are.
`licenses::tests::everything_built_in_has_its_text_and_its_source` looks for it, and
`the_program_has_the_folders_files` that the text is in the program. The README and CONTRIBUTING.md
name the exception.

The code's licenses do not stand against it: neither MIT nor Apache-2.0 asks anything of what is put
beside the code.

**Still unknown:** how far copyright protects models that an AI agent made to a person's directions; it
differs from country to country, and the license can say no more than what the user wants.
