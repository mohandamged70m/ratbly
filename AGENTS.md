# Instructions for AI agents

A personal Windows desktop planner for one user: a simpler Notion that shows progress and keeps motivation up.

## Read first, in this order
1. `docs/01-product.md`: why the app exists
2. `docs/02-requirements.md`: what it must do
3. `docs/03-rules.md`: XP, streaks, tasks, goals
4. `docs/04-architecture.md`: stack and structure
5. `docs/05-data-model.md`: proposed tables
6. `docs/06-roadmap.md`: build order and done checks
7. `docs/07-open-questions.md`: not decided yet
8. `docs/08-design.md`: colors, fonts and basic UI rules

## Rules
- **Agreed** items are the owner's decisions. Do not change them without asking.
- **Proposed** items are suggestions. You may improve them; say what you changed and why.
- Ask before building anything listed in `07-open-questions.md`.
- Ship no sample data and no fixed templates. The app starts empty.
- Do not hard-code the owner's topics (coding, languages, social media). They change.
- Work on one roadmap step at a time. Finish its checks before the next.
- Never delete or reset the user's database to fix a migration.
- Run `cargo fmt`, `cargo clippy` and `cargo test` before calling a step done.
- Check crate versions and APIs in their current documentation before using them.
