-- Daily journal: one page per local day (docs/07 Q3, decided: yes).
CREATE TABLE journal_days (
    day TEXT PRIMARY KEY,
    page_id TEXT NOT NULL REFERENCES pages(id),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    deleted_at TEXT
);
