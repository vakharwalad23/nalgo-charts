# ASCII only

Every committed text file, file name, branch name and commit message is 7-bit ASCII. Editors swap in
typographic dashes, quotes and arrows without asking, which breaks search, diffs and copied commands.

| Instead of | Write |
|---|---|
| a long dash | `-` with spaces |
| curly quotes | `'` and `"` |
| an ellipsis character | `...` |
| an arrow character | `->`, `<-`, `=>` |
| a multiplication sign | `x` |
| a currency sign in prose | its code, such as `EUR` |

The engine itself draws any script. Tests and default data of other scripts use escapes: `\u{20ac}` in
Rust, `\u20ac` in TypeScript and Dart.

`make check` and the Git hooks run `scripts/ascii-check.sh`.
