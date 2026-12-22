# C++: find the build, compile one file, sanitizers

How to run the four steps of the check order by hand, and what each platform can run. Commands checked on Linux with g++ 13.3, clang-tidy 18.1.3 and CMake 3.28 (2026-12-22). Lines about Windows, MSVC and macOS were not run: they are marked "not verified".

## Contents

- `## Find the build`: presets, standard, `compile_commands.json`
- `## Compile one file`: GCC, Clang, MSVC, clang-tidy, a changed header
- `## Sanitizers`: when, which flags, how to read the result
- `## Which platform has what`

## Find the build

Read in this order and stop at the first that answers:

1. `CMakePresets.json`: `cmake --list-presets` lists the presets. Use them as they are: `cmake --preset <name>`, `cmake --build --preset <name>`, `ctest --preset <name>`. Build and test presets have their own names: `cmake --list-presets=all`.
2. `CMakeLists.txt` with no presets: use the build folder that exists. A new one (`cmake -S <folder> -B <new folder>`) is a question for the user.
3. Another build system (`meson.build`, `BUILD.bazel`, `*.vcxproj`, `Makefile`): use the command of the project's README or CI file.
4. None of these: ask the user how the project is built.

The standard is the first of these that you find:

- `-std=` or `/std:` in the flags of the file (`compile_commands.json`), the only one that shows what the compiler gets;
- `target_compile_features(<target> ... cxx_std_NN)`, a lower bound: CMake may add no `-std=` flag when the compiler's default is already newer;
- `CMAKE_CXX_STANDARD`, or the property `CXX_STANDARD` of the target. Without `CXX_STANDARD_REQUIRED`, CMake falls back to an older standard when the compiler lacks this one.

`compile_commands.json` holds the exact command of each source file. `-DCMAKE_EXPORT_COMPILE_COMMANDS=ON` writes it, only with a Ninja or Makefile generator; the Visual Studio generators ignore it. There, ask for a second build folder with `-G Ninja`, or for the compile line of the project. The option changes the build folder, so ask first.

## Compile one file

Take the flags from `compile_commands.json`, leave out its `-o` and `-c`, and run in the `directory` of the entry:

```
<compiler> <flags of the file> -Wall -Wextra -O2 -c -o <temporary file> <file>
clang++ <flags of the file> -Wall -Wextra -fsyntax-only <file>
cl <flags of the file> /W4 /Zs <file>
```

- The first line is for GCC. GCC reports uninitialised reads and returned local addresses only in an optimised compile; `-fsyntax-only` is enough for Clang.
- The third line is for MSVC (not verified): `/Zs` checks the syntax only, `/analyze` finds more when the project uses it.
- The project's own warning flags stay. "No new warning" means: compare with the same command on the code before the change.

```
clang-tidy -p <build folder> <file>
clang-tidy -p <build folder> --checks=-*,<names> --header-filter=<header name> <file>
```

- No `.clang-tidy`: pass the checks of the pack for the group you touched with `--checks=-*,<names>` and say in the report that this is the pack's list, not the project's. `q code rules cpp --group <GROUP>` prints the names (`tidy:<name>`). Without them clang-tidy 18 runs `clang-diagnostic-*` and `clang-analyzer-*` only, and a clean result says little.
- A changed header is checked through a source file that includes it, with `--header-filter=<header name>`. Without the filter clang-tidy 18 hides what it finds in headers; the default of newer versions can differ.
- In a shell, quote an argument that holds `*`.

## Sanitizers

Step 4 of the check order. Run it when the change touches pointers, iterators, indexes, integers from outside, or threads. Many rules of the pack have no static check (races, dangling iterators, unchecked indexes): this is how a machine finds them.

Use a build folder of its own; never put these flags into the project's normal build or a release.

| Fault | Flags | Rules it can show |
|---|---|---|
| Memory, undefined behaviour | `-g -O1 -fno-omit-frame-pointer -fsanitize=address,undefined -fno-sanitize-recover=undefined` | `CPP-LIFE-01`, `-03`, `-04`, `-05`, `-06`, `-07`, `CPP-CORE-02` |
| Index past the size of a container | add `-D_GLIBCXX_ASSERTIONS` (libstdc++) | `CPP-CORE-06`, `-07` |
| Data race, lock order | `-g -O1 -fno-omit-frame-pointer -fsanitize=thread` | `CPP-CONC-01`, `-03`, `-07` |

```
cmake -S <folder> -B <new folder> -DCMAKE_BUILD_TYPE=Debug "-DCMAKE_CXX_FLAGS=<flags of one row>"
cmake --build <new folder>
ctest --test-dir <new folder> --output-on-failure
```

- The address and thread sanitizers cannot share a build: the compiler refuses. Make two.
- The flags are needed when compiling and when linking; `CMAKE_CXX_FLAGS` does both.
- Without `-fno-sanitize-recover=undefined`, the undefined-behaviour sanitizer prints `runtime error:` and the program goes on to exit code 0, so the test passes. With it the test fails.
- The address sanitizer does not see `v[i]` with `i` between `size()` and `capacity()`; the assertions of the standard library do.
- A sanitizer sees only the code that runs. Pick or write a test that goes through the changed lines, else a clean run proves nothing.
- `-fsanitize=thread` reports only the races of that run, and reports false ones for libraries built without it.
- Read the first report only: kind (`heap-use-after-free`, `data race`), then the first line of the stack that is project code. Fix, run again.
- Never silence a report with a suppression file or `no_sanitize` to get a pass; ask the user.

## Which platform has what

| Tool | Linux, GCC or Clang | macOS, Clang (not verified) | Windows, Clang (not verified) | Windows, MSVC (not verified) | Windows, MinGW GCC (not verified) |
|---|---|---|---|---|---|
| Address | yes | yes | yes, less well supported | `/fsanitize=address` | usually no |
| Undefined behaviour | yes | yes | yes | no | usually no |
| Thread | yes, 64-bit | yes | no | no | no |

- A distribution may ship the runtime libraries in a package of their own: a link error such as `cannot find libclang_rt.asan` means the tool is not installed, not that the code is wrong. Install nothing; try the other compiler or report it.
- With MSVC, `_ITERATOR_DEBUG_LEVEL=2` (the default of a Debug build) checks iterators and indexes (not verified).
- Where a tool is missing, write "not run" and the reason in the report, never "passed". Then read the changed lines against the rules of the group.
- Offer the user the other platform (a CI job, WSL) for a change to threads; do not set it up unasked.

## Sources

Ideas only, in this file's own words: the Clang documentation (AddressSanitizer, ThreadSanitizer, UndefinedBehaviorSanitizer), the clang-tidy documentation, `cmake --help-manual cmake-presets.7`, `cmake --help-variable CMAKE_EXPORT_COMPILE_COMMANDS`.
