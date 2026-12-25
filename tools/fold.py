#!/usr/bin/env python3
"""Functions folded into statements, and two discs' versions of one compared.

    tools/fold.py show DISC REGEX             the functions whose names match
    tools/fold.py diff DISC DISC REGEX        what the second changed of the
                                              first's; --counts: lines only
    tools/fold.py sort DISC DISC [DISC ..]    every function of the first:
                                              which of the others has it alike

DISC is a volume's name (infection, mutation-jp, ..); --overlay names the
overlay (gcmn by default) or `main`. --bare leaves every disc's debug types
out: a stripped disc has none, and is compared by its bytes' offsets then.

A fold follows each register through a block and writes a line only where
something happens: a store, a call, a branch, a value that outlives its block.
Members, globals and bit fields have their names from the disc's debug types,
where it has them. It reads like C with gotos and is meant for the eye: what a rule
rests on is still checked in tools/disasm.py's listing.
"""

import argparse
import difflib
import re
import struct
import sys
from dataclasses import dataclass, replace

import disasm
import dwarf1
import elf
import mips
import volume
from demangle import parse
from image import Program

HI16, LO16, GPREL16 = 5, 6, 7

ARGUMENTS = "a0 a1 a2 a3 t0 t1 t2 t3".split()
FLOAT_ARGUMENTS = [f"f{n}" for n in range(12, 20)]
KEPT = {"s0", "s1", "s2", "s3", "s4", "s5", "s6", "s7", "fp"} | {f"f{n}" for n in range(20, 32)}
CLOBBERED = ({"v0", "v1", "at", "hi", "lo", "hi1", "lo1", "acc", "fcc"} | set(ARGUMENTS)
             | {f"t{n}" for n in range(4, 10)} | {f"f{n}" for n in range(20)})

WIDTH = {"lw": "", "sw": "", "lwc1": "f", "swc1": "f", "lh": "h", "sh": "h", "lhu": "uh", "lb": "b", "sb": "b",
         "lbu": "ub", "lwu": "uw", "ld": "d", "sd": "d", "lq": "q", "sq": "q"}
BINARY = {"addu": "+", "daddu": "+", "add.s": "+", "subu": "-", "dsubu": "-", "sub.s": "-", "mult": "*",
          "mult1": "*", "multu": "*", "mul.s": "*", "div.s": "/", "and": "&", "andi": "&", "or": "|", "ori": "|",
          "xor": "^", "xori": "^", "sll": "<<", "sllv": "<<", "dsll": "<<", "srl": ">>>", "srlv": ">>>",
          "dsrl": ">>>", "sra": ">>", "srav": ">>", "dsra": ">>", "slt": "<", "slti": "<", "sltu": "<u",
          "sltiu": "<u", "dsll32": "<<32+", "dsra32": ">>32+", "dsrl32": ">>>32+"}
UNARY = {"move": "{}", "dmove": "{}", "mov.s": "{}", "mfc1": "{}", "cvt.s.w": "float({})", "cvt.w.s": "int({})",
         "trunc.w.s": "int({})", "abs.s": "abs({})", "sqrt.s": "sqrt({})", "neg.s": "-{}", "negu": "-{}",
         "not": "~{}"}
# Shifts right that end a bit field: the register's size and the sign.
FIELD = {"srl": (32, "u"), "sra": (32, "s"), "dsrl32": (64, "u"), "dsra32": (64, "s"), "dsrl": (64, "u"),
         "dsra": (64, "s")}
MOVES = {"paddub", "move", "daddu", "addu", "or"}
ACCUMULATE = {"adda.s": "{} + {}", "suba.s": "{} - {}", "mula.s": "{} * {}", "madda.s": "acc + {} * {}",
              "msuba.s": "acc - {} * {}", "madd.s": "acc + {} * {}", "msub.s": "acc - {} * {}"}
COMPARE = {"eq": "==", "lt": "<", "olt": "<", "le": "<=", "ole": "<="}
BRANCH = {"beq": "{} == {}", "bne": "{} != {}", "beqz": "!{}", "bnez": "{}", "bgez": "{} >= 0", "bltz": "{} < 0",
          "blez": "{} <= 0", "bgtz": "{} > 0"}


@dataclass(frozen=True)
class Expr:
    """What a register holds, as text with what the next step asks of it."""
    text: str
    names: frozenset = frozenset()  # registers it still names
    memory: bool = False            # read from memory, so a store may change it
    value: int = None               # a constant's
    unit: "Expr" = None             # with `count`: it is unit * count
    count: int = 1
    root: "Expr" = None             # with `indices` and `offset`: the address
    indices: tuple = ()             # they add up to
    offset: int = 0
    points: tuple = None            # the type of what it points at
    object: str = None              # that thing's own name: `x` where it is &x
    high: bool = False              # the upper half of an address, `lui`
    field: tuple = None             # (class text, type, offset) it was read at
    kept: tuple = None              # (field, mask, new bits) put back into one

    @property
    def held(self):
        """The text, in brackets where an operator beside it needs them."""
        depth = 0
        for c in self.text:
            depth += (c in "([") - (c in ")]")
            if c == " " and depth == 0:
                return f"({self.text})"
        return self.text


def register(name, points=None):
    return Expr(name, frozenset([name]), points=points)


def constant(value):
    return Expr(str(value) if abs(value) < 256 else hex(value), value=value)


def made(text, *parts, **facts):
    """An expression of others."""
    return Expr(text, frozenset().union(*(p.names for p in parts)), any(p.memory for p in parts), **facts)


def float_text(bits, sure=False):
    """A float's shortest text. Unless it is `sure` to be one, None for bits
    that are not plainly a float's."""
    f = struct.unpack("<f", struct.pack("<I", bits))[0]
    if not sure and not (bits & 0x1ff == 0 and 0x70 <= (bits >> 23) & 0xff <= 0x92 and f == round(f, 4)):
        return None
    texts = (f"{f:.{digits}g}" for digits in (6, 7, 8, 9))
    return next((t for t in texts if struct.pack("<f", float(t)) == struct.pack("<I", bits)), str(f)) + "f"


def signed(offset):
    size = abs(offset)
    return f"{'-' if offset < 0 else '+'} {size if size < 10 else hex(size)}"


def bare(name):
    return name.lstrip("$")


def uncast(t):
    """A type without its const and volatile, a named one by its name alone:
    each source file declares the classes it uses anew."""
    while t and t[0] == "cv":
        t = t[-1]
    if t and t[0] == "base" and len(t) > 2 and not (isinstance(t[2], dwarf1.Die) and not t[2].name):
        return t[:2]
    if t and t[0] in ("ptr", "ref"):
        return t[0], uncast(t[1])
    return ("array", t[1], uncast(t[2])) if t and t[0] == "array" else t


def mask_field(mask):
    """(lowest bit, bits) of a mask of neighbouring bits, or None."""
    low = (mask & -mask).bit_length() - 1
    return (low, (mask >> low).bit_length()) if mask > 0 and (mask >> low) & ((mask >> low) + 1) == 0 else None


class Types:
    """A disc's debug types: what lies where in a class, what functions take
    and return, what the globals are. A stripped disc's know nothing."""

    def __init__(self, path, bare=False):
        self.named, self.globals, self.results, self.takes = {}, {}, {}, {}
        self._layouts = {}
        try:
            self.dwarf = None if bare else dwarf1.Dwarf(elf.Elf(path))
        except ValueError:  # no .debug section
            self.dwarf = None
        if self.dwarf is None:
            return
        for d in self.dwarf.dies.values():
            if d.tag in dwarf1.AGGREGATES and d.name and d.children:
                self.named.setdefault(d.name, d)
        for g in self.dwarf.globals().values():
            mangled = g["die"].attrs.get(dwarf1.AT_MW_mangled)
            self.globals.setdefault(mangled or g["die"].name, g["type"])
        for f in self.dwarf.funcs:
            name = self.dwarf.mangled(f) or f.name
            self.results.setdefault(name, uncast(self.dwarf.type_of(f)))
            self.takes.setdefault(name, [t for _, t in self.dwarf.params(f)])

    def target(self, t):
        """What a pointer type points at, None for anything else."""
        t = uncast(t)
        return t[1] if t and t[0] in ("ptr", "ref") and t[1][0] != "func" else None

    def aggregate(self, t):
        """The debug entry of a class type, or None."""
        if t[0] != "base":
            return None
        die = t[2] if len(t) > 2 and isinstance(t[2], dwarf1.Die) else None
        if die is None or not die.children:
            die = self.named.get(t[1].rsplit("::", 1)[-1])
        return die if die is not None and die.tag != dwarf1.TAG_enumeration_type else None

    def size(self, t):
        t = uncast(t)
        if t[0] == "array":
            inner = self.size(t[2])
            return inner * t[1] if inner and t[1] else None
        die = self.aggregate(t)
        if die is not None:
            return die.attrs.get(dwarf1.AT_byte_size)
        if t[0] == "base" and len(t) < 3:
            return next((size for name, size in dwarf1.FT.values() if name == t[1]), None)
        return self.dwarf.sizeof(t) if self.dwarf else None

    def layout(self, die):
        """[(offset, name, type, None or (bit, bits))] of a class, its bases'
        members among them."""
        if die.off not in self._layouts:
            rows = []
            for c in die.children:
                at = dwarf1.member_offset(c) if c.tag in (dwarf1.TAG_member, dwarf1.TAG_inheritance) else None
                if at is None:
                    continue
                t = uncast(self.dwarf.type_of(c) or dwarf1.VOID)
                if c.tag == dwarf1.TAG_inheritance:
                    base = self.aggregate(t)
                    rows += [(at + off, *rest) for off, *rest in (self.layout(base) if base else [])]
                    continue
                size = c.attrs.get(dwarf1.AT_bit_size)
                bits = (c.attrs.get(dwarf1.AT_bit_offset, 0), size) if size else None
                rows.append((at, c.name.removeprefix("m_"), t, bits))
            self._layouts[die.off] = sorted(rows, key=lambda r: r[0])
        return self._layouts[die.off]

    def inside(self, t, offset, width, indices=()):
        """(text, type) of what lies `offset` into a `t`, `.name[2].x`: the
        value of `width` bytes there, or with None the outermost thing that
        starts there. `indices` step over arrays whose elements have their
        size. None where the types do not lead there."""
        t = uncast(t)
        if t[0] == "array":
            size = self.size(t[2])
            if not size:
                return None
            index = next((i for i in indices if i.count == size), None)
            if index is None and offset == 0 and (width is None or width == self.size(t)):
                return None if indices else ("", t)
            if index is not None:
                indices = tuple(i for i in indices if i is not index)
            n, rest = divmod(offset, size)
            if n < 0 or index is None and t[1] and n >= t[1]:
                return None
            which = f"{index.unit.text if index.unit else index.text}{f' + {n}' if n else ''}" if index else str(n)
            inner = self.inside(t[2], rest, width, indices)
            return inner and (f"[{which}]{inner[0]}", inner[1])
        die = self.aggregate(t)
        if die is not None:
            if offset == 0 and not indices and (width is None or width == self.size(t)):
                return "", t
            for at, name, inner, bits in reversed(self.layout(die)):
                if at <= offset and not bits and offset - at < (self.size(inner) or 1):
                    found = self.inside(inner, offset - at, width, indices)
                    if found:
                        return f".{name}{found[0]}", found[1]
            return None
        if offset or indices or width not in (None, self.size(t)):
            return None
        return "", t

    def bit_field(self, t, offset, bit, bits):
        """The name of the bit field at `bit` of the word `offset` into a
        class, or None."""
        die = self.aggregate(uncast(t))
        for at, name, inner, field in self.layout(die) if die is not None else ():
            if field and (at * 8 + field[0], field[1]) == (offset * 8 + bit, bits):
                return "." + name
            if not field and at <= offset < at + (self.size(inner) or 0) and self.aggregate(inner) is not None:
                found = self.bit_field(inner, offset - at, bit, bits)
                if found:
                    return f".{name}{found}"
        return None


def method_class(name):
    """The class a mangled name is a method of, or None."""
    m = re.search(r"__(?:Q\d)?(\d+)", name)
    return name[m.end():m.end() + int(m[1])] if m else None


def parsed(name):
    """A mangled function name's parts, None where it does not say."""
    try:
        symbol = parse(name) if "__" in name else None
    except (ValueError, IndexError):
        return None
    return symbol if symbol and symbol.is_func else None


def parameters(name):
    """How many whole and how many float parameters a mangled name's function
    takes, `this` among them; None where the name does not say."""
    symbol = parsed(name)
    if symbol is None:
        return None
    kinds = [uncast(t) for t in symbol.params if t != ("base", "void")]
    floats = kinds.count(("base", "float"))
    return len(kinds) - floats + (method_class(name) is not None), floats


class Calls:
    """What the functions of a program take."""

    def __init__(self, prog):
        self.prog, self._taken = prog, {}

    def leaves(self, ins):
        """Whether `ins` jumps on into another function, its last call."""
        here = self.prog.function_at(ins.pc)
        return ins.mnemonic == "j" and here is not None and not here.value <= ins.target < here.value + here.size

    def name(self, ins):
        """The called function's name; None through a register."""
        if ins.target is None:
            return None
        name = next((self.prog.reloc_target_name(r) for r in self.prog.relocs_at(ins.pc) if r.type == 4), None)
        return name or self.prog.name_at(ins.target) or f"0x{ins.target:08x}"

    def taken(self, ins):
        """(whole, float) parameters of the function `ins` calls: as its name
        says, else as many as its own code reads; None where neither tells."""
        name = self.name(ins)
        if name is None:
            return None
        if name not in self._taken:
            self._taken[name] = None  # should it call itself
            self._taken[name] = parameters(name) or self._read(ins.target)
            if self._taken[name] == (len(ARGUMENTS), len(FLOAT_ARGUMENTS)):
                self._taken[name] = None  # it saves them all for its `...`
        return self._taken[name]

    def _read(self, va):
        f = self.prog.function_at(va)
        if f is None or f.value != va:
            return None
        insns = disasm.decode_range(self.prog, va, va + f.size)
        entry = Blocks(insns, va, va + f.size, self).entry
        return tuple(next((k for k, r in enumerate(regs) if r not in entry), len(regs))
                     for regs in (ARGUMENTS, FLOAT_ARGUMENTS))

    def reads_writes(self, ins):
        """The registers an instruction reads and writes, a call's by the ABI."""
        reads, writes = {bare(r) for r in ins.reads}, {bare(r) for r in ins.writes}
        if ins.call or self.leaves(ins):
            whole, floats = self.taken(ins) or (len(ARGUMENTS), len(FLOAT_ARGUMENTS))
            reads |= {*ARGUMENTS[:whole], *FLOAT_ARGUMENTS[:floats]}
            writes |= CLOBBERED
        return reads, writes


class Blocks:
    """A function's basic blocks (a branch with its delay slot ends one) and
    the registers live after each."""

    def __init__(self, insns, start, end, calls):
        self.insns, self.calls = insns, calls
        self.labels = {i.target for i in insns if i.target is not None and not i.call and start <= i.target < end}
        self.blocks, block, slot = [], [], False
        for ins in insns:
            if ins.pc in self.labels and block and not slot:
                self.blocks.append(block)
                block = []
            block.append(ins)
            if slot:
                self.blocks.append(block)
                block = []
            slot = not slot and ins.delay and not ins.call
        if block:
            self.blocks.append(block)
        self._live()

    @staticmethod
    def branch(block):
        return next((i for i in block[-2:] if i.delay and not i.call), None)

    def _next(self, n, at):
        branch = self.branch(self.blocks[n])
        if branch is None:
            return [n + 1]
        if branch.mnemonic == "jr" and "$ra" not in branch.operands:
            return range(len(self.blocks))
        return ([at[branch.target]] if branch.target in at else []) + ([n + 1] if branch.cond else [])

    def _live(self):
        at = {b[0].pc: n for n, b in enumerate(self.blocks)}
        following = [[x for x in self._next(n, at) if x < len(self.blocks)] for n in range(len(self.blocks))]
        used, written = [], []
        for block in self.blocks:
            u, w = set(), set()
            for ins in self.ordered(block):
                reads, writes = self.calls.reads_writes(ins)
                u |= reads - w
                w |= writes
            used.append(u)
            written.append(w)
        entry = [set() for _ in self.blocks]
        self.after = [set() for _ in self.blocks]
        changed = True
        while changed:
            changed = False
            for n in reversed(range(len(self.blocks))):
                after = set().union(*(entry[x] for x in following[n])) if following[n] else {"v0", "f0"}
                before = used[n] | (after - written[n])
                if after != self.after[n] or before != entry[n]:
                    self.after[n], entry[n], changed = after, before, True
        self.entry = entry[0] if entry else set()

    @staticmethod
    def ordered(block):
        """A block's instructions as they take effect: a call after its slot."""
        out = list(block)
        for k, ins in enumerate(block[:-1]):
            if ins.call:
                out[k], out[k + 1] = out[k + 1], ins
        return out

    def live(self, n):
        """{address: what is live after it} for block `n`'s instructions."""
        now, out = set(self.after[n]), {}
        for ins in reversed(self.ordered(self.blocks[n])):
            out[ins.pc] = set(now)
            reads, writes = self.calls.reads_writes(ins)
            now = (now - writes) | reads
        return out


def jump_tables(prog, f):
    """{target: [case]} of the jump tables a function's code points at."""
    start, end = f.value, f.value + f.size
    cases, tables = {}, []
    built = mips.track_lui(disasm.decode_range(prog, start, end), prog.gp)
    for _, table in sorted(built.items()):
        if table in tables or table & 3 or start <= table < end:
            continue
        case = 0
        while True:
            try:
                target = prog.u32(table + 4 * case)
            except KeyError:
                break
            if not start <= target < end or target & 3:
                break
            if case == 0:
                tables.append(table)
            which = f"({len(tables)})" if len(tables) > 1 else ""
            cases.setdefault(target, []).append(f"{case}{which}")
            case += 1
    return cases


class Fold:
    """One function's statements, in `lines`."""

    def __init__(self, prog, f, types, calls):
        self.prog, self.types, self.calls = prog, types, calls
        self.start, self.end = f.value, f.value + f.size
        self.insns = disasm.decode_range(prog, self.start, self.end)
        self.tracked = mips.track_lui(self.insns, prog.gp)
        self.entry = self._parameters(f.name)
        self.cases = jump_tables(prog, f)
        self.flow = Blocks(self.insns, self.start, self.end, calls)
        self.fixed = {r: self.entry["a0"] for r in self._keepers()} if "a0" in self.entry else {}
        # What each register points at wherever a block finds it: only if
        # all that is ever written to it says so. A first guess leaves out
        # the writes that do not say; the next ones know more.
        self.holds, self.slots, strict = {}, {}, False
        for _ in range(8):
            self.written, self.lines = {}, []
            for reg, e in self.entry.items():
                self._wrote(reg, e)
            for n in range(len(self.flow.blocks)):
                self._block(n)
            holds = {reg: kinds[0] for reg, kinds in self.written.items()
                     if kinds[0] and all(k == kinds[0] or k is None and not strict for k in kinds)}
            if holds == self.holds and strict:
                break
            strict = strict or holds == self.holds
            self.holds = holds

    def _parameters(self, name):
        """What the registers hold on entry."""
        out, cls = {}, method_class(name)
        taken = parsed(name)
        types = [uncast(t) for t in (taken.params if taken else self.types.takes.get(name, ()))]
        if cls:
            out["a0"] = Expr("this", points=("base", cls), object="this")
        whole = iter(ARGUMENTS[1:] if cls else ARGUMENTS)
        for t in types:
            if t != ("base", "float"):
                reg = next(whole, None)
                if reg and self.types.target(t):
                    out[reg] = register(reg, self.types.target(t))
        return out

    def _keepers(self):
        """The kept registers that hold a method's `this` all through: written
        once, near the start, from a0 (the epilogue's reload aside)."""
        writes = {}
        for ins in self.insns:
            if ins.base == "$sp" and not ins.store:
                continue
            for r in map(bare, ins.writes):
                writes.setdefault(r, []).append(ins)
        for r in KEPT if self.entry["a0"].text == "this" else ():
            if len(writes.get(r, ())) == 1:
                ins = writes[r][0]
                if ins.mnemonic in MOVES and ins.operands[1] == "$a0" and ins.pc < self.start + 0x80:
                    yield r

    # -- addresses ----------------------------------------------------------

    def address(self, ins):
        """(thing, offset) of the address an instruction completes, or None."""
        for r in self.prog.relocs_at(ins.pc):
            if r.type not in (HI16, LO16, GPREL16):
                continue
            if self.prog.foreign(r.symbol):
                return Expr(f"&{r.symbol.name}", object=r.symbol.name), 0
            at = self.tracked.get(ins.pc, r.addr) if r.type == LO16 else r.addr
            if at is not None:
                return self._named(at, self.prog.reloc_target_name(r, at))
            if r.type == HI16:  # no lower half beside it says where in the thing
                return Expr(f"&{r.symbol.name or '?'}", object=r.symbol.name or "?"), 0
        at = self.tracked.get(ins.pc)
        if at is not None and (self.prog.mapped(at) or self.prog.symbol_at(at)):
            return self._named(at, self.prog.name_at(at) or f"0x{at:08x}")
        return None

    def _named(self, at, name):
        """A literal's name says nothing: its text stands for it."""
        text = self.prog.string_at(at) if name.startswith(("@", "0x")) else None
        if text:
            return Expr(disasm._quote(text)), 0
        base, sign, off = re.fullmatch(r"(.*?)(?:([+-])0x([0-9a-f]+))?", name).groups()
        return (Expr(f"&{base}", points=uncast(self.types.globals.get(base)), object=base),
                int(off, 16) * (-1 if sign == "-" else 1) if off else 0)

    def reach(self, root, indices, offset, width):
        """(text, type) of the thing `width` bytes wide at an address, by the
        types; None where they do not say."""
        if root.points is None:
            return None
        if root.object:
            found = self.types.inside(root.points, offset, width, indices)
            return found and (root.object + found[0], found[1])
        size = self.types.size(root.points)
        found = self.types.inside(("array", None, root.points), offset, width, indices)
        if not found or not indices and size and self.types.aggregate(root.points) and not 0 <= offset < size:
            return None
        text = found[0].removeprefix("[0]") if found[0].startswith("[0].") else found[0]
        return root.held + text, found[1]

    def plus(self, base, offset, index=None):
        """An address with something more added."""
        if base.value is not None and index is None:
            return constant(base.value + offset)
        if index is not None and index.value is not None:
            index, offset = None, offset + index.value
        root = base.root or base
        indices = base.indices + ((index,) if index else ())
        offset += base.offset
        if not indices and offset == 0:
            return root
        facts = dict(root=root, indices=indices, offset=offset)
        found = self.reach(root, indices, offset, None)
        if found:
            return made(f"&{found[0]}", root, *indices, points=found[1], object=found[0], **facts)
        parts = [root.held, *(i.held for i in indices)]
        return made(" + ".join(parts) + (f" {signed(offset)}" if offset else ""), root, *indices, **facts)

    def completed(self, ins, base):
        """The address `ins` makes of its base register and its immediate."""
        named = self.address(ins) if ins.base != "$sp" else None
        if not named:
            return self.plus(base, ins.offset if ins.base else ins.imm)
        root, offset = named
        for index in base.indices if base.root is not None and base.root.high else ():
            root, offset = self.plus(root, offset, index), 0
        if not (base.high or base.root is not None and base.root.high or ins.pc in self.tracked
                or "$gp" in ins.reads):
            root, offset = self.plus(root, offset, base), 0
        return self.plus(root, offset)

    def place(self, ins, base):
        """What a load or store reaches, as an expression."""
        at = self.completed(ins, base)
        root = at.root or at
        found = self.reach(root, at.indices, at.offset, ins.size)
        if root.field and not at.indices and self._has_virtuals(root.field[1]):
            return Expr(f"{root.field[0]}.virtual[{hex(at.offset)}]", root.names, True)
        if ins.base == "$sp" and not at.indices:
            slot = self.holds.get(f"sp{at.offset}")
            if slot == self.entry.get("a0", at).points and self.slots.get(at.offset) == {"this"}:
                return self.entry["a0"]
            return replace(self._raw(ins, at), points=slot)
        if found:
            return replace(made(found[0], at, points=self.types.target(found[1])), memory=True)
        above = self.types.aggregate(root.points) if root.points else None
        field = (root.object or root.held, root.points, at.offset) if above and not at.indices else None
        return replace(self._raw(ins, at), field=field)

    @staticmethod
    def _raw(ins, at):
        """What lies at an address no type names, its width before it."""
        return Expr(f"{WIDTH.get(ins.mnemonic, ins.mnemonic + ' ')}[{at.text}]", at.names, True)

    def _has_virtuals(self, t):
        name = t[1].rsplit("::", 1)[-1] if t[0] == "base" else ""
        return self.prog.symbol_named(f"__vt__{len(name)}{name}") is not None

    # -- statements ---------------------------------------------------------

    def _block(self, n):
        block = self.flow.blocks[n]
        after = self.after = self.flow.live(n)
        self.known, self.given = dict(self.fixed), set()
        if n == 0:
            self.known.update(self.entry)
            self.given.update(self.entry)
        if block[0].pc in self.flow.labels:
            self.lines.append(f".{block[0].pc & 0xfffff:x}:")
        self.lines += [f"case {c}:" for c in self.cases.get(block[0].pc, ())]
        k = 0
        while k < len(block):
            ins, self.live = block[k], after[block[k].pc]
            slot = block[k + 1] if ins.delay and k + 1 < len(block) else None
            if ins.call:
                self._call(ins, slot)
            elif ins.delay:
                self._branch(ins, slot, self.flow.after[n])
            else:
                self._step(ins)
            k += 2 if ins.delay else 1
        if self.flow.branch(block) is None:
            self._outlive(self.flow.after[n])

    def emit(self, text):
        self.lines.append("  " + text)

    def get(self, reg):
        reg = bare(reg)
        return constant(0) if reg == "zero" else self.known.get(reg) or register(reg, self.holds.get(reg))

    def _wrote(self, reg, e):
        """Notes what a register was given to point at; 0 says nothing."""
        if e.value != 0:
            self.written.setdefault(reg, []).append(e.points)

    def write_out(self, reg):
        """The statement that gives a register the value it stands for."""
        e = self.known.get(reg)
        if e is not None and reg not in self.fixed and e.text != reg:
            self.emit(f"{reg} = {e.text}")
            self._wrote(reg, e)
        if reg not in self.fixed:
            self.known.pop(reg, None)

    def set(self, reg, e):
        reg = bare(reg)
        if reg in ("zero", "sp") or reg in self.fixed:
            return
        for other, held in list(self.known.items()):
            if other != reg and reg in held.names:
                if other in self.live:
                    self.write_out(other)
                self.known.pop(other, None)
        if reg not in KEPT:
            self.known[reg] = e
            self.given.add(reg)
            return
        self.emit(f"{reg} = {e.text}")
        self._wrote(reg, e)
        self.known.pop(reg, None)
        if e.value is not None:
            self.known[reg] = e

    def _settle(self, live):
        """Before memory changes: the values read from it that are still
        wanted become statements."""
        for reg, e in list(self.known.items()):
            if e.memory and reg in live and reg in CLOBBERED:
                self.write_out(reg)

    def _outlive(self, live):
        for reg in list(self.known):
            if reg in live and reg in CLOBBERED:
                self.write_out(reg)

    def _call(self, ins, slot):
        if slot is not None:
            self.live = self.after[slot.pc]
            self._step(slot)
        name = self.calls.name(ins) or f"(*{self.get(ins.operands[-1]).text})"
        taken = self.calls.taken(ins)
        if taken is None:
            count = max((k + 1 for k, r in enumerate(ARGUMENTS) if r in self.given), default=0)
            taken = count, sum(r in self.given for r in FLOAT_ARGUMENTS)
        whole = [self.get(r).text for r in ARGUMENTS[:taken[0]]]
        floats = [self.get(r).text for r in FLOAT_ARGUMENTS[:taken[1]]]
        self.emit(f"{name}({', '.join(whole)}{'; ' + ', '.join(floats) if floats else ''})")
        for reg in CLOBBERED:
            self.known.pop(reg, None)
        points = self.types.target(self.types.results.get(name) or dwarf1.VOID)
        self._wrote("v0", Expr("v0", points=points))
        if points:
            self.known["v0"] = register("v0", points)
        self.given = set()

    def _branch(self, ins, slot, live):
        condition = None
        if ins.cond:
            for reg in map(bare, ins.reads):
                if reg in live and reg in CLOBBERED and self.get(reg).value is None:
                    self.write_out(reg)
            name = ins.mnemonic if ins.mnemonic in ("bc1t", "bc1f") else ins.mnemonic.rstrip("l")
            if name in ("bc1t", "bc1f"):
                held = self.get("fcc").text
                condition = held if name == "bc1t" else f"!({held})"
            elif name in BRANCH:
                sides = [self.get(o) for o in ins.operands[:-1]]
                condition = BRANCH[name].format(*(s.held if name == "beqz" else s.text for s in sides))
            else:
                condition = ins.text
        if slot is not None and not ins.likely:
            self._step(slot)
        if ins.mnemonic == "jr" and "$ra" in ins.operands:
            result = [self.known[r].text for r in ("v0", "f0") if r in self.known]
            self.emit("return " + ", ".join(result) if result else "return")
            return
        self._outlive(live)
        to = f".{ins.target & 0xfffff:x}" if ins.target else f"({self.get(ins.operands[0]).text})"
        taken = self._apart(slot) if ins.likely and slot is not None else ""
        self.emit((f"if {condition}: " if condition else "") + f"goto {to}" + (f"   {{{taken}}}" if taken else ""))

    def _apart(self, slot):
        """What a likely branch's slot does, which only its target sees."""
        known, given, lines = dict(self.known), set(self.given), self.lines
        self.lines = []
        self._step(slot)
        for reg in map(bare, slot.writes):
            self.write_out(reg)
        text = "; ".join(line.strip() for line in self.lines)
        self.known, self.given, self.lines = known, given, lines
        return text

    def _step(self, ins):
        m, o = ins.mnemonic, ins.operands
        if m in ("nop", "sync", "sync.p"):
            return
        if ins.base is not None:
            self._memory(ins)
        elif m in ("li", "lui"):
            value = (ins.imm & 0xffff) << 16 if m == "lui" else int(o[1], 0)
            named = self.address(ins) if m == "lui" else None
            self.set(o[0], Expr(self.plus(*named).text, high=True) if named else constant(value))
        elif m in MOVES and len(o) < 3 or m in MOVES and o[2] == "$zero":
            self.set(o[0], self.get(o[1]))
        elif m == "mtc1":
            e = self.get(o[0])
            text = float_text(e.value & 0xffffffff, True) if e.value is not None else None
            self.set(o[1], Expr(text) if text else e)
        elif m in UNARY:
            e = self.get(o[-1])
            text = e.text if "(" in UNARY[m] else e.held
            self.set(o[0], e if UNARY[m] == "{}" else made(UNARY[m].format(text), e))
        elif m in ("addiu", "daddiu", "addi", "daddi"):
            self.set(o[0], self.completed(ins, self.get(o[1])))
        elif m in ACCUMULATE:
            self._accumulate(ins)
        elif m in BINARY and len(o) == 3:
            self._binary(ins)
        elif m.rstrip("u1") in ("mult", "div"):
            a, b = self.get(o[-2]), self.get(o[-1])
            divides, second = m.startswith("div"), "1" if m.endswith("1") else ""
            low, high = ("{} / {}", "{} % {}") if divides else ("{} * {}", "hi({} * {})")
            self.set("lo" + second, made(low.format(a.held, b.held), a, b))
            self.set("hi" + second, made(high.format(a.held, b.held), a, b))
        elif m in ("mflo", "mfhi", "mflo1", "mfhi1"):
            self.set(o[0], self.get(m[2:]))
        elif m in ("movz", "movn"):
            old, new, test = (self.get(r) for r in o)
            sign = "==" if m == "movz" else "!="
            self.set(o[0], made(f"({test.text} {sign} 0 ? {new.text} : {old.text})", old, new, test))
        elif m.startswith("c.") and m.endswith(".s"):
            a, b = self.get(o[-2]), self.get(o[-1])
            self.set("fcc", made(f"{a.text} {COMPARE.get(m[2:-2], m)} {b.text}", a, b))
        else:
            for reg in map(bare, ins.reads):
                self.write_out(reg)
            self.emit(ins.text)
            for reg in map(bare, ins.writes):
                self.known.pop(reg, None)

    def _memory(self, ins):
        reg = bare(ins.operands[0])
        if ins.base == "$sp" and reg in KEPT | {"ra", "gp"} and ins.mnemonic in WIDTH:
            return  # the prologue's saves and the epilogue's reloads
        place = self.place(ins, self.get(ins.base))
        if ins.store and ins.base == "$sp":
            place = self._raw(ins, self.plus(self.get("$sp"), ins.offset))
        if not ins.store:
            if ins.mnemonic not in WIDTH:
                self.write_out(reg)
            self.set(reg, place)
            return
        e = self.get(reg)
        if ins.base == "$sp":
            self._wrote(f"sp{ins.offset}", e)
            self.slots.setdefault(ins.offset, set()).add(e.text)
        text = float_text(e.value & 0xffffffff) if e.value and ins.mnemonic == "sw" else None
        self._settle(self.live)
        if e.kept and place.field and e.kept[0] == place.field:
            named = self._bits_put(ins, *e.kept)
            if named:
                self.emit(named)
                return
        self.emit(f"{place.text} = {text or e.text}")

    def _bits_put(self, ins, field, mask, new):
        """A bit field's new value, where a store changes just the one."""
        bits = mask_field(~mask & ((1 << 8 * ins.size) - 1))
        named = bits and self.types.bit_field(*field[1:], *bits)
        if not named:
            return None
        if new is None or new.value is not None:
            text = str((new.value if new else 0) >> bits[0])
        else:
            text = new.unit.text if new.unit and new.count == 1 << bits[0] else \
                f"{new.held} >>> {bits[0]}" if bits[0] else new.text
        return f"{field[0]}{named} = {text}"

    def _accumulate(self, ins):
        a, b = self.get(ins.operands[-2]), self.get(ins.operands[-1])
        text = ACCUMULATE[ins.mnemonic].format(a.held, b.held)
        parts = [a, b]
        if text.startswith("acc"):
            acc = self.get("acc")
            parts.append(acc)
            text = acc.text + text.removeprefix("acc")
        self.set(ins.operands[0] if ins.mnemonic in ("madd.s", "msub.s") else "acc", made(text, *parts))

    def _binary(self, ins):
        m, to = ins.mnemonic, ins.operands[0]
        a, b = (self.get(x) if x.startswith("$") else constant(int(x, 0)) for x in ins.operands[1:])
        sign = BINARY[m]
        if m in ("ori", "or") and a.value is not None and b.value is not None:
            e = constant(a.value | b.value)
        elif m == "sll":
            e = self._times(a, 1 << b.value)
        elif m in FIELD and a.unit is not None and b.value is not None and self._field(m, a, b.value):
            e = self._field(m, a, b.value)
        elif m in ("andi", "and") and a.field and b.value is not None:
            e = replace(made(f"{a.held} & {b.text}", a, b), kept=(a.field, b.value, None))
            bits = mask_field(b.value)
            named = bits and self.types.bit_field(*a.field[1:], *bits)
            if named:
                e = made(a.field[0] + named, a, unit=None)
                e = self._times(e, 1 << bits[0]) if bits[0] else e
        elif m in ("or", "ori") and (a.kept or b.kept):
            old, new = (a, b) if a.kept else (b, a)
            e = replace(made(f"{a.held} | {b.held}", a, b), kept=(*old.kept[:2], new) if not old.kept[2] else None)
        elif m == "dsll32":
            e = self._times(a, 1 << (32 + b.value))
        elif m in ("addu", "subu") and a.unit is not None and a.unit == b:
            e = self._times(b, a.count + (1 if m == "addu" else -1))
        elif m == "addu" and b.unit is not None and b.unit == a:
            e = self._times(a, b.count + 1)
        elif m == "addu" and self._is_address(a) != self._is_address(b):
            e = self.plus(a, 0, b) if self._is_address(a) else self.plus(b, 0, a)
        else:
            e = made(f"{a.held} {sign} {b.held}", a, b)
        self.set(to, e)
        if m in ("mult", "multu"):
            self.set("hi", made(f"hi({a.held} * {b.held})", a, b))

    @staticmethod
    def _is_address(e):
        return bool(e.high or e.points or e.root is not None and (e.root.high or e.root.points))

    def _field(self, m, e, right):
        """A shift up and down again: a bit field, or a narrower number."""
        size, sign = FIELD[m]
        left, right = e.count.bit_length() - 1, right + (32 if m.endswith("32") else 0)
        if e.count != 1 << left or right < left:
            return None
        at, width = right - left, size - right
        named = e.unit.field and self.types.bit_field(*e.unit.field[1:], at, width)
        if named:
            return made(e.unit.field[0] + named, e.unit)
        whole = at == 0 and width in (8, 16, 32)
        return made(f"{sign}{width}({e.unit.text})" if whole else f"{sign}bits({e.unit.text}, {at}, {width})", e.unit)

    @staticmethod
    def _times(e, count):
        if e.unit is not None:
            e, count = e.unit, e.count * count
        return e if count == 1 else made(f"{e.held} * {count}", e, unit=e, count=count)


# ---------------------------------------------------------------------------
# two discs

class Disc:
    """A volume's program with one overlay (None: main's own code)."""

    def __init__(self, name, overlay, bare=False):
        self.name = name
        path = volume.paths(name)[0]
        self.prog = Program(path, None if overlay == "main" else overlay)
        self.calls = Calls(self.prog)
        self.types = Types(path, bare)
        own = self.prog.main_index if overlay == "main" else self.prog.overlay_index[overlay]
        self.functions = {}
        for f in self.prog.functions():
            if f.shndx == own and not f.name.startswith("@"):
                self.functions.setdefault(f.name, f)
        self._short = {}
        for name in self.functions:
            self._short.setdefault(short(name), []).append(name)

    def fold(self, name):
        return Fold(self.prog, self.functions[name], self.types, self.calls).lines

    def like(self, name):
        """This disc's function of another's name: the same, else the only
        one of that class and name whatever its arguments are."""
        if name in self.functions:
            return name
        alike = self._short.get(short(name), ())
        return alike[0] if len(alike) == 1 else None


def short(name):
    base, _, rest = name.rpartition("__")
    return (base, re.sub(r"F.*", "", rest)) if base else (rest, "")


NOISE = [
    (re.compile(r"(?<![\w)\]])\.[0-9a-f]{1,5}\b"), ".L"),
    (re.compile(r"[@$]\d+"), "@N"),
    (re.compile(r"\bsp [+-] (0x[0-9a-f]+|\d)"), "sp_"),
    (re.compile(r"\$?\bf[12]?\d\b(?!\[)"), "fN"),
    (re.compile(r"\$?\b([satv]\d|fp|at)\b"), "rN"),
    (re.compile(r"\b0x00[0-9a-f]{6}\b"), "ADDR"),
    (re.compile(r"__\d*\w*?F\w*(?=\()"), ""),
]
LABEL = re.compile(r"\.[0-9a-f]+:$")


def plain(line):
    """A line without what a compiler or a linker chose: labels, registers,
    literals' numbers, the stack's and unnamed addresses."""
    for pattern, to in NOISE:
        line = pattern.sub(to, line)
    return line.strip()


def compare(old, new):
    """The hunks between two folds: (line before, taken out, put in)."""
    old, new = ([x.strip() for x in lines if not LABEL.match(x)] for lines in (old, new))
    match = difflib.SequenceMatcher(None, [plain(x) for x in old], [plain(x) for x in new], autojunk=False)
    return [(new[max(0, j - 1)] if new else "", old[i:i2], new[j:j2])
            for tag, i, i2, j, j2 in match.get_opcodes() if tag != "equal"]


def show(args):
    disc = Disc(args.disc, args.overlay, args.bare)
    for name, f in disc.functions.items():
        if re.search(args.regex, name):
            print(f"### {name} 0x{f.value:08x} ({f.size // 4} instructions)")
            print("\n".join(disc.fold(name)))


def diff(args):
    old, new = (Disc(name, args.overlay, args.bare) for name in (args.old, args.new))
    for name, f in new.functions.items():
        if not re.search(args.regex, name):
            continue
        its = old.like(name)
        if its is None:
            print(f"==== {name} 0x{f.value:08x}: not in {args.old}")
            continue
        hunks = compare(old.fold(its), new.fold(name))
        count = sum(len(a) + len(b) for _, a, b in hunks)
        print(f"==== {name} 0x{f.value:08x}, {args.old} 0x{old.functions[its].value:08x}: {count}")
        for before, gone, come in [] if args.counts else hunks:
            print("\n".join([f"  @@ {before[:90]}", *("  - " + x for x in gone), *("  + " + x for x in come)]))
    for name in old.functions:
        if re.search(args.regex, name) and new.like(name) is None:
            print(f"==== {name}: gone from {args.new}")


def sort(args):
    first, *others = (Disc(name, args.overlay, args.bare) for name in args.discs)
    totals = {}
    for name, f in first.functions.items():
        mine, alike, near = first.fold(name), [], []
        for other in others:
            its = other.like(name)
            count = None if its is None else sum(len(a) + len(b) for _, a, b in compare(other.fold(its), mine))
            alike += [other.name] if count == 0 else []
            near.append(f"{other.name} {'-' if count is None else count}")
        kind = "as " + ", ".join(alike) if alike else "its own"
        totals[kind] = totals.get(kind, 0) + 1
        if not alike:
            print(f"0x{f.value:08x} {name}: {'; '.join(near)}")
    for kind, count in sorted(totals.items()):
        print(f"{count:5} {kind}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="cmd", required=True)
    commands = {"show": (show, ["disc", "regex"]), "diff": (diff, ["old", "new", "regex"]), "sort": (sort, [])}
    for name, (run, words) in commands.items():
        p = sub.add_parser(name)
        p.set_defaults(run=run)
        for word in words:
            p.add_argument(word)
        if name == "sort":
            p.add_argument("discs", nargs="+")
        if name == "diff":
            p.add_argument("--counts", action="store_true")
        p.add_argument("--overlay", default="gcmn")
        p.add_argument("--bare", action="store_true")
    args = parser.parse_args()
    args.run(args)


if __name__ == "__main__":
    try:
        main()
    except BrokenPipeError:
        sys.exit(0)
