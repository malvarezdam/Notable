# Notable

[Español](README.md) · **English**

A grade manager for **Windows, Android and the web** (iPhone too), written in Rust.
Set up your degree, courses and assessments however you like, enter your grades, and Notable
calculates your averages and what you need to reach the grade you want.

<p align="center">
  <img src="docs/capturas/escritorio-en.jpg" alt="A course on a computer: navigation, grades and settings" width="640">
  &nbsp;&nbsp;
  <img src="docs/capturas/telefono.jpg" alt="The same course on a phone" width="170">
</p>

**Use it in:** [your browser](https://malvarezdam.github.io/Notable/) (also on iPhone) ·
[Windows and Android](https://github.com/malvarezdam/Notable/releases/latest)

## Features

### Organize it your way
- **Everything is a tree:** degree, year, semester, course, section or assessment are levels that
  you name, as many as you need.
- **Move anything** with the **⇄** button: a section goes somewhere else with everything inside
  it, without deleting anything.
- **Reorder** by dragging **⠿** (on a phone, with **✎** and the **↑ ↓** arrows) and **rename** with
  **✎**. If you delete something, you can undo it right away.
- **Sort by** name, grade, weight or pending without losing your own order, and view each level as a
  **list or cards**.
- **Navigation panel** with the whole tree and a search box, to jump anywhere.

### Calculate your grades
- **Simple average** by default: nothing to set up before you start.
- **Weighted** with the **Use weights** button, even with weights relative to another level ("worth
  20% of the course"), and **average by credits**.
- **Partial and final grade:** each level shows its average so far until everything is complete.
- **Target grade:** tells you what you need in what is left ("You need 4.3 in Exam 2"), or whether
  it is already secured or out of reach. It takes all your rules into account.
- **Warnings** that never block you: weights that do not add up to 100%, grades outside the scale
  and other problems.

### Adapt it to your university
- **Custom scales:** 1.0–7.0, 0–100 or any other, with passing grade, decimals, rounding or
  truncating. Each level inherits it or uses its own, and grades are converted between scales.
- **Rounding** at every level or only where you ask for it.
- **Optional rules**, all off until you turn them on:

| Rule | What it does |
|---|---|
| Drop the lowest | The N lowest grades do not count |
| Replacement | A final or make-up exam replaces the lowest grade or a specific one |
| Exemption | An assessment is not taken if the average of the rest is enough |
| Minimum grade | Without that minimum the level above is not passed, with an optional grade cap |
| Factor | A grade, such as the lab, is not averaged: it multiplies the grade above by a factor within a range, and can raise or lower it |

### Your data, on your devices
- **Works without an account or internet:** every change is saved instantly on the device.
- **Optional account** to sync computer, phone and web. If you change the same thing in two places,
  the most recent change wins.
- **Password:** change it from your account or recover it with a code sent by email.
- **File backup:** export everything to a `.json` and import it later, without an account.
  Importing adds without deleting what you already have.
- **Spanish or English**, chosen from the top bar.
- **Theme:** light, dark or the system's. On a computer it uses the whole window: navigation on the
  left, grades in the middle and settings on the right.

## Use it in the browser or on iPhone

Open **<https://malvarezdam.github.io/Notable/>**: it is the same app, with nothing to download. It
detects by itself whether you are on a phone or a computer.

**iPhone:** open it in Safari, tap **Share → Add to Home Screen**, and it gets its own icon like an
app. With the same account you see the same grades as on your computer and Android. Without an
account, the grades stay only in that browser; using an account is recommended, because the browser
may delete its data.

## Download

Get the latest version from [Releases](https://github.com/malvarezdam/Notable/releases/latest).
There is nothing to install on a computer:

| System | File |
|---|---|
| Windows | `Notable_…_x64-portable.exe`: double-click to open it, from anywhere |
| Android | `Notable-…-android-arm64.apk` (almost every phone; `…-android-arm.apk` for very old ones) |

**Windows:** if "Windows protected your PC" appears, click *More info → Run anyway* (the app is not
signed with a paid certificate). To update, replace the `.exe` with the new one: your grades are
kept.

**Android:** open the `.apk` on the phone and allow "install unknown apps" for the app you opened it
from (browser, Drive…). To update, install the new one on top: your grades are kept.

**Linux:** there is no ready-made download; you can [build it](#build).

## How to use it

1. **Add** whatever you want to organize: a degree, a year, a semester or a course directly. Open
   each one and add its assessments or sections (for example, "Exams" with its exams inside). You
   choose the names: everything is a tree. Put it in the wrong place? With **⇄** you move it
   elsewhere with everything inside it.
2. **Enter the grades** in the assessments; **Enter** jumps to the next one. Each level shows its
   average so far ("partial grade") until they are all in ("final grade").
3. Assessments do not count the same? Press **Use weights** and type the % of each one.
4. In each level's **⚙ Settings**: target grade, scale, rounding, credits and, folded, the
   **optional rules**. For example, if the lab multiplies the final grade (factor between 0.8 and
   1.1), open it and turn on **Multiplies the grade above**. On a wide window they stay open on the
   right; the same button hides them.
5. **Sort and find:** drag **⠿** to set your order, or choose another one in **Sort by** (it only
   changes how you see it). **☰** and **▦**, above the list, switch between list and cards. The **☰**
   button in the top bar shows or hides the navigation, with its search box.
6. **Language and theme:** choose **Español** or **English** in the top bar; next to it, **◐**
   changes the theme. Each device remembers its own choice.
7. Optional: press **☁** to create an account and sync your devices. Without one, everything is
   saved only on the device. There you can also **change your password** or, before signing in,
   press **Forgot my password** to get a code by email.
8. Backup: in **☁ → File backup** you can **export** everything to a `.json` file and **import** it
   later (or on another device). Importing adds without deleting what you already have.

## Build

You need Rust (stable), the `wasm32-unknown-unknown` target, [Trunk](https://trunkrs.dev) and the
Tauri 2 CLI (`cargo install tauri-cli --version "^2"`).

```bash
cargo test --workspace --exclude notable-ui   # tests
cd app/src-tauri && cargo tauri dev           # the app in development mode
cd app && trunk serve --features web          # the web version in development mode
cd app/src-tauri && cargo tauri build --no-bundle  # desktop executable (target/release)
powershell -ExecutionPolicy Bypass -File scripts/portable.ps1  # same on Windows, and leaves the .exe in the project root
```

For Android and the Supabase setup, see [docs/CONFIGURATION.md](docs/CONFIGURATION.md).
The development plan and decisions are in [PLAN.md](PLAN.md) (in Spanish).

| Folder | Contents |
|---|---|
| `crates/notable-core` | Model (tree of nodes), calculation, required grade and rules. No IO. |
| `crates/notable-store` | Local storage (SQLite in the app, browser storage on the web) and JSON backup. |
| `crates/notable-sync` | Account and sync with Supabase. |
| `crates/notable-state` | State and operations, shared by the app and the web. |
| `crates/notable-api` | Types exchanged between the app and the interface. |
| `crates/notable-i18n` | Current language and the macros for bilingual text. |
| `app/` | Interface (Leptos, WebAssembly), also the web version. `app/src-tauri/`: the app (Tauri 2, desktop and Android). |
| `supabase/schema.sql` | Server schema. |

## Contributing

Bug reports, ideas and pull requests are welcome: see [CONTRIBUTING.en.md](CONTRIBUTING.en.md) and
the [code of conduct](CODE_OF_CONDUCT.en.md). Security problems are reported privately
([SECURITY.en.md](SECURITY.en.md)). What data the app stores and where:
[PRIVACY.en.md](PRIVACY.en.md). Version history: [CHANGELOG.md](CHANGELOG.md) (in Spanish).

## Copyright and license

Copyright © 2026 malvarezdam. Notable is free software under the [MIT license](LICENSE): you may
use, copy, modify and distribute it, including commercially, as long as you keep the copyright
notice and the license. It is provided "as is", without warranty: check your official grades with
your institution.

Notable uses third-party libraries (Tauri, Leptos, SQLite, among others), each under its own license
(mostly MIT or Apache-2.0); their notices are kept in their packages.
