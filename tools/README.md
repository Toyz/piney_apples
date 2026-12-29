# Tools

The reverse engineering started on a machine with no tools for it, so they
are written here as the work needs them, in Python
with nothing outside the standard library:

| tool | what it does |
| --- | --- |
| `tools/iso.py` | list, extract and cat files from an ISO 9660 DVD image; map an LBA back to a file |
| `tools/elf.py` | the EE executable: headers, sections, symbols, reads by VA |
| `tools/mips.py` | R5900 instruction decoder: base MIPS, EE extensions, MMI, FPU, VU0 macro mode |
| `tools/image.py` | the program image: main plus one overlay, symbols and relocations; a stripped volume's `.syms` sidecar |
| `tools/disasm.py` | disassemble a function or range, exact xrefs from the relocations |
| `tools/fold.py` | functions folded into statements with their members' names, and two discs' versions of them compared |
| `tools/fdtbl.py` | the DATA.BIN index compiled into the executable; `check` verifies it against the archive |
| `tools/gzarc.py` | list, cat and extract the sector-aligned gzip archives (`DATA.BIN`, `STREAM/*.BIN`) |
| `tools/ccs.py` | CCSF scene files: header, name table, objects, chunk walk |
| `tools/dwarf1.py` | the DWARF 1 debug information: functions, types, globals, lines, per-unit headers |
| `tools/demangle.py` | CodeWarrior C++ symbol demangler, works like c++filt |
| `tools/ccstex.py` | textures and palettes out of CCSF files, as PNG |
| `tools/ccsmodel.py` | models out of CCSF files as Wavefront OBJ, optionally posed from an animation or a cutscene frame |
| `tools/areas.py` | the Chaos Gate keywords, the story areas, and the area generator reproduced exactly |
| `tools/tables.py` | any global table decoded through its DWARF type: enemies, skills, items, equipment, bosses |
| `tools/sound.py` | sound banks, voice lines, streamed music and cutscene audio, through the game's own indexes |
| `tools/scei.py` | Sony's SCEI .hd / .sq sound-bank formats |
| `tools/adpcm.py` | PS-ADPCM decoder |
| `tools/midi.py`, `tools/hsyn.py` | models of the IOP's MIDI sequencer and hardware synthesizer, checked against the modules |
| `tools/irx.py` | IOP module (.IRX) disassembler: imports, exports, functions |
| `tools/iopemu.py` | IOP modules run in `eemu.py`, the synthesizer's register writes recorded |
| `tools/sound_ee.py` | the game's EE sound code run in `eemu.py`, what it sends to the IOP recorded |
| `tools/wav.py` | WAV writer |
| `tools/vu.py` | VU0/VU1 microcode: labels, disassembly, and the game's model packets built in the interpreter |
| `tools/vif.py` | VIF code streams, DMA tags and GIFtags |
| `tools/evscript.py` | event scripts: list, disassemble with dialogue and voice inlined, survey, check against the game code |
| `tools/dungeon.py` | dungeon layouts from the area seed, reproduced exactly, as ASCII maps |
| `tools/battle.py` | the battle rules reproduced: effective stats, hit and damage, protect break, status, experience, Data Drain |
| `tools/field.py` | field terrain and objects from the area seed, with PNG height maps |
| `tools/anim.py` | Anime chunks evaluated at any time as the game plays them: poses, texture offsets, morphs |
| `tools/png.py` | minimal PNG writer |
| `tools/eemu.py` | a small EE interpreter: runs static initialisers, and game functions to check reimplementations against |
| `tools/font.py` | text rendering: glyph tables, measuring, and strings drawn to PNG as the game draws them |
| `tools/text.py` | the desktop's mail, bulletin board and news text, English or parody |
| `tools/portdata.py` | the port's data files (`work/data`, the build's `PINEY/TABLES`) read back for the other tools |
| `tools/save.py` | the memory-card save as each volume's own code writes it, and the carry-over into the next volume |
| `tools/xfer.py` | code compared across volumes: a body with its address fields masked, the addresses it forms, its opcode shape |
| `tools/docs.py` | regenerate and check the reference index |
