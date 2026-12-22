beta: not verified. No line of this file was compiled or run (no GPU toolkit and no supported GPU on the authoring machine), and there is no rule pack and no check command for it yet. The rules have no codes: use them as suggestions and say so in the report.

# GPU code from C++ (beta)

For C++ that starts work on a GPU, with CUDA as the main case. Written from the model's own knowledge, without the vendor documentation at hand: the source sets of this skill hold nothing on GPU code. This is the least certain file of the skill. It covers correctness and honest measurement only. It gives no tuning advice: block sizes, memory layout and the like depend on the device and the data, and belong to `/q-code:perf` with a profile from the user's own device.

## Contents

`## Before you start`, `## Correctness`, `## Numbers`, `## Measurement`, `## Checks`, `## Least certain`.

## Before you start

- Find the API (CUDA, OpenCL, SYCL, a compute shader), the toolkit version, the device model and its memory, and how the build finds the toolkit.
- Do not install or update a toolkit or a driver.
- If this machine has no supported device, say that the code was not run. A compile is not a test of device code.
- Take the shape of an API call from the project's own code or from the toolkit's headers, not from memory.

## Correctness

- Check the result of every API call. Work on the device starts without waiting, so an error can show up in a later call: read the error state after a synchronisation point as well.
- Each device allocation has one owner that frees it with the matching call, best through a small RAII type (CPP-LIFE rules).
- A pointer to host memory is not used on the device, and a pointer to device memory is not used on the host, unless the memory was allocated as shared between the two.
- Inside a kernel, test the index against the data size. The launch grid is rounded up to whole blocks, so some threads have no element.
- Compute the global index in a type wide enough for the data: a 32-bit product overflows on large inputs.
- Two device threads that write the same element without an atomic operation are a data race. A sum, a minimum or a count over all elements uses atomic operations or a library routine.
- In CUDA, a barrier inside a block (`__syncthreads()`) is reached by every thread of the block or by none: do not place it in a branch that only some threads take.
- Device code has no exceptions and only a small part of the standard library. A function called from a kernel is marked for the device.
- A host buffer used by a copy that does not wait stays alive and unchanged until the copy is known to be done.
- Read results on the host only after the stream that produces them is synchronised.
- Handle a failed allocation: report the size asked for; do not go on with a null pointer.

## Numbers

- Results differ from the CPU in the last digits: operations are fused and sums run in another order. Compare with a tolerance and state how it was chosen.
- `float` or `double` is a decision of the project. In `float` code write `1.0f`: a `1.0` turns the whole expression into `double`.
- A result that must be the same on every run needs a fixed order of operations. Say so when the code cannot promise it.

## Measurement

- Stop the clock only after a synchronisation. Without it the time is the time to start the work, not to do it.
- Drop the first run: it holds start-up cost. Repeat, and give the spread.
- Count the copies between host and device when comparing with the CPU, and compare against a CPU version built with optimisation.
- Check that both versions give the same result, within the tolerance, before comparing speed.
- Report the device model, the driver and toolkit versions, the data size and the build flags.
- Where the vendor's library has the routine (linear algebra, transforms, sort, reductions), name it as the option before a hand-written kernel. It is a dependency: ask first.

## Checks

- Compile host and device code with the project's flags and warnings.
- Run the project's tests on a machine with the device, with the smallest and the largest input the task names, and one size that is not a multiple of the block size.
- Use the toolkit's memory checker and race checker only if the project already has them.

## Least certain

Everything here should be checked against the documentation of the toolkit version in use. Most of all: how and when errors of work that does not wait are reported; which standard-library parts device code may use; the rules for shared (unified) memory; the exact conditions under which a copy returns before it is done.
