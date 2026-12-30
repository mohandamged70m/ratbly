# Tratebly

**Make progress visible.**

Tratebly is a personal Windows desktop planner for organizing daily work, catching ideas before they disappear, and seeing progress add up over time. It aims to bring together the flexibility of a workspace and the simplicity of a focused planner.

The app is in active development. It starts empty: there are no sample tasks, seeded ideas, or fixed topic templates.

## What you can do today

- Plan tasks by day and move through the week.
- Complete tasks to earn XP and build a streak.
- Review your XP, level progress, and activity heatmap.
- Capture quick ideas in an inbox.
- Open task pages and a daily journal with an editor for English, Arabic, and mixed text.
- Switch between dark and light themes, and reposition or collapse the sidebar.
- Create sections to organize future work.

## In development

Some areas are not implemented yet. Goals and the done timeline are placeholders; section entries, custom fields, and list and board views are planned. See the [roadmap](docs/06-roadmap.md) for development milestones and completion checks.

## Getting started

### Requirements

- Windows
- Rust 1.87 or newer with the MSVC toolchain
- Microsoft Edge WebView2 Runtime

### Run from source

```powershell
git clone https://github.com/mohandamged70m/Tratebly.git
cd Tratebly
cargo run
```

### Run checks

```powershell
cargo fmt --check
cargo clippy --all-targets
cargo test
```

## Data and privacy

Tratebly stores its working data locally. On Windows, the SQLite database is located at:

```text
%LOCALAPPDATA%\tratebly\tratebly.db
```

On first launch, the app creates this database and applies any pending schema migrations.

Cloud sync, accounts, and automatic backups are not part of the current version. Back up the database manually with the app closed.

## Built with

- Rust
- Dioxus Desktop
- SQLite and SQLx
- Tokio

## Project structure

```text
assets/       Stylesheets and bundled fonts
docs/         Product, requirements, design, and roadmap
migrations/   SQLite schema migrations
src/db/       Database access
src/domain/   Date, editor, and progress logic
src/platform/ Windows data paths and platform helpers
src/ui/       Application screens and components
```
