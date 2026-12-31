# Common mistakes in tests

Read before you write or change a test. One question decides most of them: which wrong version of the code would make this test fail? No answer: the test proves nothing.

## The mistakes

| Mistake | How it shows | Instead |
|---|---|---|
| **The test was never red** | Written after the code, passed at once | Run it against the code without the change, or break the line on purpose for a moment; read that it fails for the reason you expect |
| **It tests the stand-in** | The assertion is about the mock: that it exists, that it was called | Assert what the caller gets or what is stored. Only calls with an effect outside (a mail, a payment) are worth asserting |
| **Too much replaced** | More lines set up mocks than test; the replaced part did something the test needs | Replace only what is slow, random or outside the process. Keep your own code real |
| **Half a stand-in** | The fake answer has only the fields this test reads; the real one has more, or an error form | Copy the shape of a real answer, all fields, with names, addresses and keys replaced; one case for its error form |
| **A door only for tests** | A public method, flag or `if testing` in the product code | Put the help in the test code; pass the clock, the folder or the connection in as a parameter |
| **Expected value copied from the output** | The number in the test came from running the code | Work it out from the requirement; say in a word where it comes from. Only when you pin behaviour before a refactor is the observed value right: mark it `as observed` |
| **The logic is written twice** | The test computes the expected value the way the code does | Fixed input, fixed literal result |
| **Only the good path** | No empty, limit, wrong or repeated input | One case at the limit, one on each side; one that must be refused, with the exact error |
| **It cannot fail** | No assertion; an assertion inside a `catch` or a loop that runs zero times; an async test nobody waits for | Assert the count first; use the framework's own form for expected errors; await |
| **It depends on luck** | Sleeps, today's date, order of the tests, a shared file, a real address | Wait for a condition; fixed clock and seed; its own data for each test |
| **A broken test made quiet** | Skipped, a wider tolerance, the expected value changed until it passes | Find out who is right, the code or the test. A changed requirement: name it in the report. Otherwise the code is wrong |
| **One test for everything** | Ten assertions, the name says "works" | One behaviour a test; the name says the case and the result |

## Before you call it done

- The new test failed without the change and passes with it, and you saw both results.
- The number of tests run went up by what you added. "0 tests" or "skipped" is not a pass.
- A fault is fixed: the test that shows it uses the input of the bug report.
- Logic where a wrong limit costs money, rights or data: `git diff > change.diff`, then `q code mutate --patch change.diff --apply -- <test command>` lists which of the changed lines no test checks. Tests as the whole task: `/q-code:test`.
- No existing assertion got weaker. One had to change: the report names it with the reason.
