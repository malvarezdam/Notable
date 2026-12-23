# Contributing

[Español](CONTRIBUTING.md) · **English**

Thanks for wanting to help with Notable! This is a personal, open project: any contribution is
welcome, from reporting a bug to sending code.

## Report a bug or ask for something

Open an [issue](https://github.com/malvarezdam/Notable/issues/new/choose), in Spanish or English,
and choose the template:

- **Bug (Error):** what you did, what you expected and what happened. Include the system (Windows,
  Linux, Android) and the Notable version. If it is a calculation, include the grades, weights and
  settings: that is enough to reproduce it.
- **Idea:** what you would like to be able to do and why. Many grading rules vary by university;
  tell us how yours works.

For **security** problems do not open a public issue: follow [SECURITY.en.md](SECURITY.en.md).

## Project principles

Before proposing changes, it helps to know the rules in [PLAN.md](PLAN.md) (in Spanish):

1. **Everything configurable and optional.** No rule from a particular institution is fixed: it is
   offered as an option the user turns on (and it comes off).
2. **Simple by default.** Simple average; weights and rules are turned on when needed.
3. **Local first.** The app works fully without internet and without an account.
4. **The calculation matters most.** It lives in `crates/notable-core`, with no interface or
   database, and **every new rule comes with tests**.
5. **Simple look.** Few screens and few visible buttons.
6. **No secrets in the repo.** Only the Supabase URL and *publishable* key.

## Set up the environment

You need stable Rust, the `wasm32-unknown-unknown` target, [Trunk](https://trunkrs.dev) and the
Tauri 2 CLI:

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk
cargo install tauri-cli --version "^2"
```

On Linux, also the Tauri dependencies (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `librsvg2-dev`). For
Android, see [docs/CONFIGURATION.md](docs/CONFIGURATION.md).

```bash
cd app/src-tauri && cargo tauri dev    # the app with automatic reload
```

## Before sending a pull request

The same things CI checks:

```bash
cargo fmt --all
cargo clippy --workspace --exclude notable-ui --all-targets -- -D warnings
cargo clippy -p notable-ui --target wasm32-unknown-unknown -- -D warnings
cargo clippy -p notable-ui --target wasm32-unknown-unknown --features web -- -D warnings
cargo test --workspace --exclude notable-ui
```

- **Language:** every text the user sees is written in **Spanish and English** with `t!` or `tf!`
  (`crates/notable-i18n`). If you change a manual, change its translation too. Code and identifiers
  are in **English**; code comments, in Spanish.
- One pull request per topic, with a description of what changes and why.
- If you change the saved data format, old data must still load (new fields with a default value),
  and add a migration in `crates/notable-store` if it touches SQLite.

## License of contributions

By contributing you agree that your contribution is published under the project's
[MIT license](LICENSE).
