# Phai Browser's own host tests, run as Test262 runs

Tests of what the browser, not the engine, gives JavaScript, written in Test262's format and run
by the same runner:

    phai-browser --test262 tests/test262-host OUT.jsonl

- `test/waitasync`: `Atomics.waitAsync` with timeouts (Servo patches/servo/0032): many at once and
  in order, woken before the timeout, a worker that ends or is closed with its page while its waits
  are pending (this hung the page before: the engine waited for tasks no loop would run).
- `harness/`: three of Test262's own harness files and its LICENSE (BSD, Ecma International), as
  they are.
