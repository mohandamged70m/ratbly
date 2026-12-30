# Data model (proposed)

Every table has `id` (UUID), `created_at`, `updated_at` and `deleted_at`, so that sync can be added later. Timestamps are UTC. Calendar days (`day`) are local dates.

| Table | Main columns |
|---|---|
| sections | name, position, counts_for_progress, default_view |
| fields | section_id, name, kind, options_json, position |
| entries | section_id, title, values_json, page_id, position, size, done_at |
| tasks | title, day, size, status, page_id, position, done_at |
| pages | content_json, plain_text |
| goals | parent_id, title, period_kind, period_start, target, manual_count, section_id |
| xp_events | source_kind, source_id, day, amount, reversed_at |
| rewards | title, rule_json, claimed_at |
| settings | key, value_json |

Notes:
- `fields.kind`: text, number, date, checkbox, choice, link
- `tasks.status`: open, done, later
- `values_json` is keyed by field `id`, so renaming a field loses nothing.
- Index `entries.section_id`, `tasks.day` and `xp_events.day`.
- Build the FTS5 index from `pages.plain_text` and titles.
- Where quick ideas are stored is an open question.
