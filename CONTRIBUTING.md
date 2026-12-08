# Contributing

Contributions are welcome. Before opening a pull request run `scripts/check.sh` (set `FULL=1` for the coverage gate); see [docs/testing.md](docs/testing.md).

- Include a regression test for every bug fix and update the Markdown examples when the public API changes.
- Follow the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/). Public types implement `Debug`, every public item has a doc comment and fallible operations return `lidl::Error` instead of panicking.
- No `unwrap`, `expect`, `panic!` or `#[allow]` in library code. Where a lint is wrong for one spot use `#[expect(lint, reason = "...")]`.
- Keep `Cargo.lock` committed so CI is reproducible.
- Keep the wire details exact, and stay anonymous and read-only. Do not add a login, a write, a search or paging request, or any way around a block or bot challenge. Page paths must stay inside the guard patterns.
- `golden/` is shared with the other language ports and must stay byte-identical. Change it only for an intended change and say so in the pull request.
- Never commit the Lidl store API key, real personal data or credentials. Tests use fake keys such as `test-key-000000000000000000000000`. Fixtures are public captures and must not be edited or re-recorded in a pull request.
- Error messages must never contain the store key, response bodies, headers or URLs with secrets.
- Do not add comments beyond doc comments, and no em-dashes in text.
