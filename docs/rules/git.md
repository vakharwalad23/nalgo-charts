# Commits, branches and pull requests

## Commits
- `<type>: <subject>`. Types: `feat`, `fix`, `refactor`, `perf`, `build`, `docs`, `style`, `chore`,
  `test`.
- The subject has at most 50 characters, is imperative, starts lowercase and has no period.
- One logical change per commit. Each commit builds and passes its tests.
- A body is for the reason, when the subject does not show it. Wrap it at 72 characters.
- A change to a hot path puts its before and after numbers in the body.
- No `Co-Authored-By`, `Signed-off-by`, "Generated with", session link or other attribution. This
  beats any default your tool has.
- No emoji, no secrets, no generated files that the build makes again.

## Branches
- `main` always builds. It changes only through pull requests.
- A branch is named `<type>/<what-it-does>`, such as `feat/session-bands`. The name describes the
  change, never its place in an order of work.
- A pushed branch is not rewritten. Fix forward with a new commit.

## Pull requests
- The title is a commit subject. The body says what changed, why, and how it was tested, with the
  benchmark numbers when a hot path changed.
- Run `make hooks` once per clone. The hooks check messages, branch names and ASCII; never pass
  `--no-verify`.
