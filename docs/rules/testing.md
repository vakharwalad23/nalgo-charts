# Testing

- Every change comes with its tests. A fixed bug gets a test that fails without the fix.
- Unit tests sit beside the code. Tests of a crate's public API sit in its `tests/`.
- A test names the behavior it holds, not the function it calls.
- Random data comes from a seeded generator. No real market data in the repository.
- Time is a value the test passes in. No sleeps and no wall clock.
- Expected values come from a published formula or an independent calculation, never from the code
  under test or from another chart product.
- Drawing is tested through the recorded paint calls or scene, not by looking at pixels, except for the
  golden images of a host's painter.
- A red test is fixed. It is never skipped, ignored or deleted to get green.
- [testing.md](../testing.md) tells how to run them on each platform.
