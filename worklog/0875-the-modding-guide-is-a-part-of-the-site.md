---
number: 875
title: The modding guide is a part of the site
date: 2026-12-29
area: tooling
files: web/guide.ts, web/src/apps/modding.tsx, web/src/sections.ts, web/src/md.tsx, web/src/releases.ts
---

# 875. The modding guide is a part of the site

[imoq.dev/modding](https://imoq.dev/modding) has the pages of `docs/port/` that are for people who
make mods, in groups by what one wants to change, with a search over every hook, function and
heading, and the example mods with a link to the newest zip of them.

## Nothing is written twice

`web/guide.ts` is a plugin of the site's build. It reads the pages from `docs/port/`, takes off the
front matter and the part called "For the port", which only this repository's authors need, and hands
the rest to the app `Modding`. The examples come from the `mod.toml` files in `mods/`. The site is
built on every push to main, so a push that changes a page changes the guide.

Only the list of groups is kept by hand, `GROUPS`, with a line for each page: a new page needs one. A
page that is listed and not there yet is left out, and the build says so.

The search's index is made in the build too: each name that a table's row explains and each heading,
with where it is. It is loaded once somebody searches (16 kB packed), as each page is once it is opened.

## Links

The pages link to each other by file and heading, as GitHub shows them. The build makes the headings'
addresses by GitHub's rule and warns of a link whose heading is not there. It found one at once:
`encounters.md` sent readers to `mods.md#what-a-script-can-hear`, which has been called "The hooks" for
some time. That was dead on GitHub as well.

The built site was then walked through in a browser: 32 entries in the list, 500 links inside the guide,
none of them dead, no page with Markdown left unread or a table wider than its place.

## A beta is not the newest release

The download buttons took the first release GitHub lists, which was 0.1.19-beta.1. They offer the
newest finished one again, and a beta newer than that has a link of its own beside them.

No clock ran on this piece, so it has no `took`.

**Still unknown:** nothing.
