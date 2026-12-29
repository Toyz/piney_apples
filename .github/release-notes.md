piney apples VERSION: a native port of the four .hack games for the PlayStation 2, built on your computer from your own discs. Nothing from the games is in these downloads.

**Which file**

- Windows 10 or 11: `piney-apples-VERSION-windows-x86_64.zip`. Unzip it anywhere you can write and run `piney-apples.exe`.
- Linux, Steam Deck included: `piney-apples-VERSION-x86_64.AppImage`. Make it executable and run it.
- Linux, as a plain program: `piney-apples-VERSION-linux-x86_64.tar.gz`. Unpack it anywhere you can write and run `piney-apples`.
- Example mods, for any system and not needed to play: `piney-apples-mods-VERSION.zip`. Copy the folders you want into `piney-apples-data/mods`; its `README.txt` has the steps.

The program keeps everything it makes (the game, your saves, settings and logs) in a `piney-apples-data` folder beside itself. To update, replace the program and keep that folder; it remakes the game by itself.

To check that a file was built by GitHub from this repository, and from which commit: `gh attestation verify FILE --repo Toyz/piney_apples` with the [GitHub CLI](https://cli.github.com).

What it is built from, each project with its license and source, is on the launcher's Licenses page and in `licenses/THIRD-PARTY.txt` (in the AppImage under `usr/share/licenses/piney-apples`).

**Discs**

You need disc images (`.iso`) of the North American releases: Infection (SLUS_202.67), Mutation (SLUS_205.62), Outbreak (SLUS_205.63), Quarantine (SLUS_205.64). Mutation, Outbreak and Quarantine are built with Infection's disc beside them. The four Japanese volumes work too: Kansen Kakudai (SLPS_251.21), Akusei Hen'i (SLPS_251.43), Shinshoku Osen (SLPS_251.58) and Zettai Houi (SLPS_252.02), which is built with Shinshoku Osen's disc beside it. PAL discs are not supported yet.

The README covers the Steam Deck, the controls and how to report a bug: https://github.com/Toyz/piney_apples#readme
