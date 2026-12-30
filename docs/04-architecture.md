# Architecture

## Stack (agreed: all Rust)
| Layer | Choice |
|---|---|
| UI | Dioxus Desktop (Wry) |
| State | Dioxus Signals |
| Styling | CSS |
| Async | Tokio |
| Database | SQLite with SQLx |
| Search | SQLite FTS5 |
| Serialization | Serde |
| Validation | validator |
| Logging | tracing |
| Tests | cargo test |
| Packaging | Dioxus CLI |

## Adjustments (proposed)
- Use Dioxus 0.7, not the 0.8 alpha.
- No Axum: the UI calls Rust functions directly.
- Supabase (database, auth, storage) is for a later sync phase only.

## Editor (undecided, highest risk)
Candidates, neither tested:
- `dioxus-editor`, using its 1.x line for Dioxus 0.7
- `taino-edit-dioxus`

Roadmap step 1 decides. Keep the editor behind one component so it can be replaced.

## Layout (proposed)
```
src/
  main.rs
  ui/         screens and components
  domain/     XP, streak, goals (pure Rust, unit tested)
  db/         SQLx queries
  platform/   Windows startup, file paths
migrations/
assets/       CSS, fonts
```

`domain/` must not depend on Dioxus or SQLx.

## Data location (proposed)
One database file in the user's local app data folder, never beside the executable.

## Arabic (proposed)
Set text direction per block automatically (`dir="auto"`), and use a font that covers Arabic.
