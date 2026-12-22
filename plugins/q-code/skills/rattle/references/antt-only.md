# AnTT only: check specifications without the Rattle compiler

For a machine that can build AnTT but not Rattle. AnTT checks the mathematics: the definitions of `specs/` and the lemmas about them. It does not read `.rt` files, so a pass here says nothing about the program. What it does give: a contract vocabulary that type-checks, bounds that hold or a counterexample, and lemmas to carry into the crate's `proofs/`.

Run on 22 December 2026 on Linux x86_64 (4 cores, 15 GiB RAM) with the pinned commit.

## Contents

- [Build the checker](#build-the-checker)
- [A first project](#a-first-project)
- [Loop](#loop)
- [Check the files of a real crate](#check-the-files-of-a-real-crate)
- [Pin the meaning of a specification](#pin-the-meaning-of-a-specification)
- [Moving on to Rattle](#moving-on-to-rattle)

## Build the checker

```
cd <checkout>/antt
cargo build --release -p antt
```

Skip this when `target/release/antt` exists. Otherwise ask first: rustup downloads the nightly toolchain that `rust-toolchain.toml` pins, and cargo downloads crates, about 1.3 GB in all. The project states 15 minutes and 9 GiB of memory; on 4 cores the build took 23 minutes (with `-p antt-core` added). The last step prints nothing for many minutes: run it in the background with a long limit.

## A first project

```
stock/
  antt-project.json
  src/Lib.antt
```

`antt-project.json`, with the checkout's absolute path in place of `<checkout>`:

```json
{"name": "stock", "mounts": {"std": "<checkout>/antt/lib", "native": "<checkout>/antt/lib/native"}, "native-extensions": ["nat"]}
```

`src/Lib.antt`, checked as printed. It shows that a `u64` holds the sum of up to 1,000 `u32` values:

```antt
from Prim.Native.Nat use ℕ, ◌*◌, ◌+◌, ◌<◌, ◌≤◌
from native.List use length
from std.List use List, [], ◌∷◌

-- The specification: the exact sum.
abbrev pub total : List ℕ → ℕ
total [] = 0
total (x ∷ rest) = x + total rest

-- Every element is at most `bound`.
abbrev pub AllUpTo : ℕ → List ℕ → Type 0
AllUpTo _ [] = Unit {0}
AllUpTo bound (x ∷ rest) = (x ≤ bound) × AllUpTo bound rest

-- Induction by clauses; the recursive call is passed to `omega` as a fact.
pub total-bound : (xs : List ℕ) → AllUpTo 4294967295 xs → total xs ≤ length xs * 4294967295
total-bound [] _ = omega
total-bound (x ∷ rest) all = omega (all.0, total-bound rest all.1)

-- Up to 1,000 values of 32 bits never overflow 64 bits.
pub total-fits : (xs : List ℕ) → AllUpTo 4294967295 xs → length xs ≤ 1000 → total xs < 18446744073709551616
total-fits xs all short = omega (total-bound xs all, short)
```

## Loop

```
antt check --allow-holes src/Lib.antt    # while working: write ?name for a missing proof, read the goal
antt check --no-cache src                # to finish
```

- Exit code 0 of the second command is the only pass. Report any axiom that it prints, and add no `"axioms"` entry to `antt-project.json` without the user's agreement. With `--allow-holes`, a file that still has holes also ends with 0; the summary line then says "1 with holes".
- Without `--no-cache`, AnTT takes earlier results from its cache on trust.
- A refusal by `omega` often prints numbers that break the claim. Read them before changing the proof: with the limit raised from 1,000 to 5,000,000,000 items, the example is refused with a `length xs` of 4,294,967,298, which is a real overflow.
- `antt type src/Lib.antt NAME` prints what a name states. Compare it with the sentence agreed with the user.

Syntax, tactics and error messages: `<checkout>/skills/antt/SKILL.md`.

## Check the files of a real crate

A lemma file of a crate imports `Rattle.CRATE.specs`, which only the Rattle build provides. Outside it, a small stand-in library named `Rattle` does the same for `specs/` and for lemma files that cite no goal. With the crate in `stock/`:

```
mkdir -p check/src check/shim/src/stock
ln -s ../../../../stock/specs/Lib.antt check/shim/src/stock/specs.antt
ln -s ../../stock/proofs/Counting.antt check/src/Counting.antt
echo 'pub mod stock' > check/shim/src/Lib.antt
echo 'pub mod specs' > check/shim/src/stock.antt
echo 'pub mod Counting' > check/src/Lib.antt
```

- `check/shim/antt-project.json` is the project file above with the name `Rattle`.
- `check/antt-project.json` is the same with the name `check` and one more mount: `"Rattle": "shim"`.
- Run `antt check --no-cache src` in `check/`. The crate's own files are read through the links, so nothing is copied.

Files that import `RattleGenerated`, such as `proofs/Lib.antt` and `proofs/Invariants.antt`, stay unchecked, like every `.rt` file.

## Pin the meaning of a specification

Add examples with known answers, including the boundary, below the imports of `check/src/Lib.antt` (`refl` and `◌≡◌` come from `std.Path`):

```antt
total-example : total [ 3, 5, 7 ] ≡ 15
total-example = refl
```

Give each example its own name. Change 15 to 16 once and confirm that the check refuses it.

## Moving on to Rattle

Take `ℕ` and its operators from `Prim.Native.Nat` and `length` from `native.List`, as above: the `ℕ` of `std.Nat` and the `length` of `std.List` do not fit a clause. For a result of type `Option`, write `from std.Option use Option, none as None, some as Some`. Write `abbrev pub` so that contracts can name a definition and tactics can see inside it.

Everything about the program is still open at that point: that the loop computes this sum, that no addition in the code overflows, that the function ends. List those as open in the report.
