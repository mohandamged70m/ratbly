//! Home (roadmap step 3): today's tasks (+ the selected day in the
//! week strip), next-morning carry-over, the quick-idea inbox, and
//! task/journal pages.
//!
//! Carry-over rule in the UI (docs/03): tasks left open from before
//! today are asked about: **today** (move to today, open), **later**
//! (parked with status `later`, not asked again), or **delete**.

use std::future::Future;

use chrono::{Duration, NaiveDate};
use dioxus::prelude::*;
use sqlx::sqlite::SqlitePool;

use crate::db;
use crate::db::tasks::Task;
use crate::domain::dates;
use crate::platform;
use crate::ui::editor::Editor;

type PoolSignal = Signal<Option<SqlitePool>>;

#[derive(Clone, Default)]
struct HomeData {
    tasks: Vec<Task>,
    overdue: Vec<Task>,
    ideas: Vec<(String, String)>,
    counts: Vec<(String, i64, i64)>,
    week: Vec<NaiveDate>,
    progress: Option<ProgressData>,
}

#[derive(Clone)]
struct ProgressData {
    total_xp: i64,
    level: i64,
    into_level: i64,
    per_level: i64,
    xp_tiny: i64,
    xp_normal: i64,
    xp_big: i64,
    streak_current: i64,
    streak_longest: i64,
    rest_used: bool,
    rest_enabled: bool,
    heat_weeks: Vec<Vec<NaiveDate>>,
    xp_by_day: std::collections::HashMap<String, i64>,
}

impl ProgressData {
    fn load(
        total_xp: i64,
        settings: crate::domain::progress::XpSettings,
        completed: &std::collections::BTreeSet<NaiveDate>,
        xp_by_day: std::collections::HashMap<String, i64>,
        today: NaiveDate,
        week_first: chrono::Weekday,
    ) -> Self {
        let streak = crate::domain::progress::compute_streak(
            completed,
            today,
            week_first,
            settings.rest_day_enabled,
        );
        let (into_level, _) = crate::domain::progress::level_progress(total_xp, settings.per_level);
        Self {
            total_xp,
            level: crate::domain::progress::level_for(total_xp, settings.per_level),
            into_level,
            per_level: settings.per_level,
            xp_tiny: settings.tiny,
            xp_normal: settings.normal,
            xp_big: settings.big,
            streak_current: streak.current,
            streak_longest: streak.longest,
            rest_used: streak.rest_used_this_week,
            rest_enabled: settings.rest_day_enabled,
            heat_weeks: crate::domain::progress::heatmap_columns(today, week_first, 18),
            xp_by_day,
        }
    }
}

fn parse_day(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap_or_else(|_| chrono::Local::now().date_naive())
}

/// Run a DB write, then bump `version` so resources reload.
fn spawn_write<Fut, F>(pool: PoolSignal, mut version: Signal<u64>, work: F)
where
    Fut: Future<Output = ()> + Send + 'static,
    F: FnOnce(SqlitePool) -> Fut + Send + 'static,
{
    spawn(async move {
        if let Some(p) = pool.read().clone() {
            work(p).await;
        }
        let v = *version.read();
        version.set(v + 1);
    });
}

#[component]
pub fn HomeView() -> Element {
    let pool = use_context::<PoolSignal>();
    let today = platform::today_local();
    let mut selected_day = use_signal(|| today.clone());
    let mut version = use_signal(|| 0u64);
    let mut new_title = use_signal(String::new);
    let mut new_size = use_signal(|| "normal".to_string());
    let mut new_idea = use_signal(String::new);
    let mut detail_task = use_signal(|| None::<String>);
    let mut detail_journal = use_signal(|| None::<String>);

    let data = use_resource(move || async move {
        let day = selected_day.read().clone();
        let _ = *version.read();
        let Some(pool) = pool.read().clone() else {
            return HomeData::default();
        };
        let today_str = platform::today_local();
        let setting = db::get_setting(&pool, "week_start_day")
            .await
            .ok()
            .flatten();
        let first = dates::parse_week_start(setting.as_deref());
        let selected = parse_day(&day);
        let week = dates::week_days(selected, first);
        let week_from = week.first().unwrap().format("%Y-%m-%d").to_string();
        let week_to = week.last().unwrap().format("%Y-%m-%d").to_string();
        let (tasks, overdue, ideas, counts) = tokio::join!(
            db::tasks::list_tasks(&pool, &day),
            db::tasks::overdue_open_tasks(&pool, &today_str),
            db::ideas::list_ideas(&pool),
            db::tasks::day_counts(&pool, &week_from, &week_to),
        );
        let progress = {
            let settings = db::progress::load_xp_settings(&pool).await;
            let total = db::progress::total_xp(&pool).await.unwrap_or(0);
            let completed = db::progress::completed_days(&pool)
                .await
                .unwrap_or_default();
            let today_naive = parse_day(&today_str);
            let heat_first = crate::domain::progress::heatmap_columns(today_naive, first, 18)
                .first()
                .and_then(|c| c.first())
                .map(|d| d.format("%Y-%m-%d").to_string())
                .unwrap_or_else(|| today_str.clone());
            let xp_map = db::progress::xp_by_day(&pool, &heat_first, &today_str)
                .await
                .unwrap_or_default();
            Some(ProgressData::load(
                total,
                settings,
                &completed,
                xp_map,
                today_naive,
                first,
            ))
        };
        HomeData {
            tasks: tasks.unwrap_or_default(),
            overdue: overdue.unwrap_or_default(),
            ideas: ideas.unwrap_or_default(),
            counts: counts.unwrap_or_default(),
            week,
            progress,
        }
    });

    // Task / journal detail replaces the day view.
    if let Some(task_id) = detail_task.read().clone() {
        return rsx! {
            TaskPageView {
                task_id,
                pool,
                version,
                on_back: move |_| {
                    detail_task.set(None);
                    let v = *version.read();
                    version.set(v + 1);
                },
            }
        };
    }
    if let Some(day) = detail_journal.read().clone() {
        return rsx! {
            JournalPageView {
                day,
                pool,
                on_back: move |_| detail_journal.set(None),
            }
        };
    }

    let data = data.read().clone().unwrap_or_default();
    let selected = selected_day.read().clone();
    let is_today = selected == today;
    let (xp_tiny, xp_normal, xp_big) = xp_values(&data);
    let tiny_label = size_label("tiny", xp_tiny, xp_normal, xp_big);
    let normal_label = size_label("normal", xp_tiny, xp_normal, xp_big);
    let big_label = size_label("big", xp_tiny, xp_normal, xp_big);

    rsx! {
        div { class: "view home" ,
            header { class: "home-head" ,
                h1 { if is_today { "Today" } else { "{selected}" } }
                div { class: "home-head-actions" ,
                    button {
                        class: "secondary",
                        onclick: move |_| {
                            let d = parse_day(&selected_day.read()) - Duration::days(7);
                            selected_day.set(d.format("%Y-%m-%d").to_string());
                        },
                        "‹ Week"
                    }
                    button {
                        class: "secondary",
                        onclick: move |_| {
                            let d = parse_day(&selected_day.read()) + Duration::days(7);
                            selected_day.set(d.format("%Y-%m-%d").to_string());
                        },
                        "Week ›"
                    }
                    button {
                        class: "secondary",
                        onclick: move |_| detail_journal.set(Some(selected_day.read().clone())),
                        "Journal"
                    }
                }
            }

            if let Some(p) = &data.progress {
                {
                    let pct = if p.per_level > 0 {
                        (p.into_level * 100) / p.per_level
                    } else {
                        0
                    };
                    let fill_style = format!("width: {pct}%");
                    let rest_note = if !p.rest_enabled {
                        "rest day off".to_string()
                    } else if p.rest_used {
                        "rest day used this week".to_string()
                    } else {
                        "rest day available this week".to_string()
                    };
                    let today_naive = parse_day(&today);
                    rsx! {
                        section { class: "panel progress-panel" ,
                            div { class: "progress-top" ,
                                span { class: "level-badge", "Level {p.level}" }
                                span { "{p.total_xp} XP" }
                                span { class: "muted", "{p.into_level} / {p.per_level} XP to next level" }
                            }
                            div { class: "xp-bar" ,
                                div { class: "xp-fill", style: "{fill_style}" }
                            }
                            p { class: "streak-line",
                                "Streak: "
                                strong { "{p.streak_current} days" }
                                " · best {p.streak_longest} · {rest_note}"
                            }
                            div { class: "heatmap", aria_label: "Activity heatmap" ,
                                for week in p.heat_weeks.clone() {
                                    div { class: "heat-col" ,
                                        for day in week {
                                            {
                                                let day_str = day.format("%Y-%m-%d").to_string();
                                                let xp = p.xp_by_day.get(&day_str).copied().unwrap_or(0);
                                                let lvl = crate::domain::progress::heat_level(xp);
                                                let mut cls = format!("heat-cell lvl{lvl}");
                                                if day > today_naive { cls.push_str(" future"); }
                                                rsx! {
                                                    span { class: "{cls}", title: "{day_str} · {xp} XP" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if !data.week.is_empty() {
                div { class: "week-strip" ,
                    for day in data.week.clone() {
                        {
                            let day_str = day.format("%Y-%m-%d").to_string();
                            let label = dates::day_label(day);
                            let count = data.counts.iter().find(|(d, _, _)| d == &day_str);
                            let (open, total) = count.map(|(_, o, t)| (*o, *t)).unwrap_or((0, 0));
                            let mut cls = "day-cell".to_string();
                            if day_str == selected { cls.push_str(" selected"); }
                            if day_str == today { cls.push_str(" today"); }
                            let count_label = if total > 0 {
                                format!("{open}/{total}")
                            } else {
                                "·".to_string()
                            };
                            rsx! {
                                button {
                                    class: "{cls}",
                                    onclick: move |_| selected_day.set(day_str.clone()),
                                    span { class: "day-name", "{label}" }
                                    span { class: "day-count", "{count_label}" }
                                }
                            }
                        }
                    }
                }
            }

            if !data.overdue.is_empty() {
                section { class: "carryover panel" ,
                    h2 { "Leftover from before today" }
                    p { class: "muted", "For each unfinished task: today, later, or delete." }
                    for task in data.overdue.clone() {
                        {
                            let tid_today = task.id.clone();
                            let tid_later = task.id.clone();
                            let tid_delete = task.id.clone();
                            let ttitle = task.title.clone();
                            let tday = task.day.clone();
                            rsx! {
                                div { class: "carry-row" ,
                                    span { class: "carry-title", "{ttitle}" }
                                    span { class: "muted", "{tday}" }
                                    button {
                                        class: "secondary",
                                        onclick: move |_| {
                                            let id = tid_today.clone();
                                            let t = platform::today_local();
                                            spawn_write(pool, version, move |p| async move {
                                                let _ = db::tasks::set_day(&p, &id, &t).await;
                                            });
                                        },
                                        "Today"
                                    }
                                    button {
                                        class: "secondary",
                                        onclick: move |_| {
                                            let id = tid_later.clone();
                                            spawn_write(pool, version, move |p| async move {
                                                let _ = db::tasks::set_status(&p, &id, "later").await;
                                            });
                                        },
                                        "Later"
                                    }
                                    button {
                                        class: "secondary danger",
                                        onclick: move |_| {
                                            let id = tid_delete.clone();
                                            spawn_write(pool, version, move |p| async move {
                                                let _ = db::tasks::soft_delete(&p, &id).await;
                                            });
                                        },
                                        "Delete"
                                    }
                                }
                            }
                        }
                    }
                }
            }

            section { class: "panel tasks-panel" ,
                div { class: "add-row" ,
                    input {
                        class: "text-input grow",
                        placeholder: "New task for {selected}…",
                        value: new_title.read().clone(),
                        oninput: move |e| new_title.set(e.value()),
                    }
                    select {
                        class: "size-select",
                        onchange: move |e| new_size.set(e.value()),
                        option { value: "tiny", selected: *new_size.read() == "tiny", "{tiny_label}" }
                        option { value: "normal", selected: *new_size.read() == "normal", "{normal_label}" }
                        option { value: "big", selected: *new_size.read() == "big", "{big_label}" }
                    }
                    button {
                        class: "primary",
                        onclick: move |_| {
                            let title = new_title.read().trim().to_string();
                            if title.is_empty() { return; }
                            new_title.set(String::new());
                            let day = selected_day.read().clone();
                            let size = new_size.read().clone();
                            spawn_write(pool, version, move |p| async move {
                                let _ = db::tasks::insert_task(&p, &title, &day, &size).await;
                            });
                        },
                        "Add"
                    }
                }
                if data.tasks.is_empty() {
                    p { class: "muted empty-note",
                        if is_today { "No tasks for today yet." } else { "No tasks this day." }
                    }
                }
                for task in data.tasks.clone() {
                    {
                        let tid = task.id.clone();
                        let ttitle = task.title.clone();
                        let tsize = task.size.clone();
                        let tdone = task.is_done();
                        let tstatus = task.status.clone();
                        let row_class = if tdone { "task-row done" } else { "task-row" };
                        let badge_label =
                            size_label(&tsize, xp_tiny, xp_normal, xp_big);
                        let badge_class = format!("size-badge size-{tsize}");
                        let open_id = tid.clone();
                        let delete_id = tid.clone();
                        let toggle_size = tsize.clone();
                        rsx! {
                            div { class: "{row_class}" ,
                                input {
                                    r#type: "checkbox",
                                    checked: tdone,
                                    onchange: move |_| {
                                        let id = tid.clone();
                                        let next = if tdone { "open" } else { "done" };
                                        let size = toggle_size.clone();
                                        spawn_write(pool, version, move |p| async move {
                                            let _ = db::tasks::set_status(&p, &id, next).await;
                                            // XP ledger (docs/03): completing
                                            // awards once; unticking reverses.
                                            if next == "done" {
                                                let today = platform::today_local();
                                                let _ = db::progress::complete_task(
                                                    &p, &id, &size, &today,
                                                )
                                                .await;
                                            } else {
                                                let _ = db::progress::uncomplete_task(&p, &id)
                                                    .await;
                                            }
                                        });
                                    },
                                }
                                button {
                                    class: "task-title",
                                    onclick: move |_| detail_task.set(Some(open_id.clone())),
                                    "{ttitle}"
                                }
                                span { class: "{badge_class}", "{badge_label}" }
                                if tstatus == "later" {
                                    span { class: "muted", "later" }
                                }
                                button {
                                    class: "icon-btn",
                                    title: "Delete",
                                    onclick: move |_| {
                                        let id = delete_id.clone();
                                        spawn_write(pool, version, move |p| async move {
                                            let _ = db::tasks::soft_delete(&p, &id).await;
                                        });
                                    },
                                    "×"
                                }
                            }
                        }
                    }
                }
            }

            section { class: "panel ideas-panel" ,
                h2 { "Ideas" }
                div { class: "add-row" ,
                    input {
                        class: "text-input grow",
                        placeholder: "Quick idea…",
                        value: new_idea.read().clone(),
                        oninput: move |e| new_idea.set(e.value()),
                    }
                    button {
                        class: "primary",
                        onclick: move |_| {
                            let text = new_idea.read().trim().to_string();
                            if text.is_empty() { return; }
                            new_idea.set(String::new());
                            spawn_write(pool, version, move |p| async move {
                                let _ = db::ideas::insert_idea(&p, &text).await;
                            });
                        },
                        "Capture"
                    }
                }
                if data.ideas.is_empty() {
                    p { class: "muted empty-note", "No ideas yet." }
                }
                for (id, text) in data.ideas.clone() {
                    div { class: "idea-row" ,
                        span { class: "idea-text", dir: "auto", "{text}" }
                        button {
                            class: "icon-btn",
                            title: "Delete idea",
                            onclick: move |_| {
                                let id = id.clone();
                                spawn_write(pool, version, move |p| async move {
                                    let _ = db::ideas::soft_delete(&p, &id).await;
                                });
                            },
                            "×"
                        }
                    }
                }
            }
        }
    }
}

/// Editable task page: title/size editing plus its writing page.
#[component]
fn TaskPageView(
    task_id: String,
    pool: PoolSignal,
    version: Signal<u64>,
    on_back: EventHandler<()>,
) -> Element {
    let mut title = use_signal(String::new);
    let mut size = use_signal(|| "normal".to_string());
    let mut text = use_signal(String::new);
    let mut page_id = use_signal(|| None::<String>);
    let mut loaded = use_signal(|| false);

    let task_id_for_load = task_id.clone();
    let loaded_data = use_resource(move || {
        let task_id_for_load = task_id_for_load.clone();
        async move {
            let pool = pool.read().clone()?;
            let task = db::tasks::get_task(&pool, &task_id_for_load)
                .await
                .ok()
                .flatten()?;
            let page = db::pages::ensure_task_page(&pool, &task_id_for_load)
                .await
                .ok()?;
            let body = db::pages::get_page_text(&pool, &page).await.ok()?;
            Some((task, page, body))
        }
    });

    use_effect(move || {
        if *loaded.read() {
            return;
        }
        if let Some(Some((task, page, body))) = loaded_data.read().clone() {
            title.set(task.title.clone());
            size.set(task.size.clone());
            page_id.set(Some(page));
            text.set(body);
            loaded.set(true);
        }
    });

    let save_task_id = task_id.clone();
    let save_meta = move |_| {
        let t = title.read().trim().to_string();
        if t.is_empty() {
            return;
        }
        let s = size.read().clone();
        let id = save_task_id.clone();
        spawn_write(pool, version, move |p| async move {
            let _ = db::tasks::update_task(&p, &id, &t, &s).await;
        });
    };

    rsx! {
        div { class: "view page-view" ,
            header { class: "page-head" ,
                button { class: "secondary", onclick: move |_| on_back.call(()), "‹ Back to Home" }
                h1 { "Task" }
            }
            if !*loaded.read() {
                p { class: "muted", "Loading…" }
            } else {
                div { class: "add-row" ,
                    input {
                        class: "text-input grow",
                        value: title.read().clone(),
                        oninput: move |e| title.set(e.value()),
                    }
                    select {
                        class: "size-select",
                        onchange: move |e| size.set(e.value()),
                        option { value: "tiny", selected: *size.read() == "tiny", "Tiny · 5" }
                        option { value: "normal", selected: *size.read() == "normal", "Normal · 15" }
                        option { value: "big", selected: *size.read() == "big", "Big · 40" }
                    }
                    button { class: "primary", onclick: save_meta, "Save" }
                    button {
                        class: "secondary danger",
                        onclick: move |_| {
                            let id = task_id.clone();
                            spawn_write(pool, version, move |p| async move {
                                let _ = db::tasks::soft_delete(&p, &id).await;
                            });
                            on_back.call(());
                        },
                        "Delete task"
                    }
                }
                Editor {
                    text,
                    on_change: move |value: String| {
                        if let (Some(pg), Some(p)) = (page_id.read().clone(), pool.read().clone()) {
                            spawn(async move {
                                let _ = db::pages::save_page_text(&p, &pg, &value).await;
                            });
                        }
                    },
                }
                p { class: "muted", "This page autosaves as you type." }
            }
        }
    }
}

/// Daily journal page for one day (docs/07 Q3: yes, a page per day).
#[component]
fn JournalPageView(day: String, pool: PoolSignal, on_back: EventHandler<()>) -> Element {
    let mut text = use_signal(String::new);
    let mut page_id = use_signal(|| None::<String>);
    let mut loaded = use_signal(|| false);
    let day_for_load = day.clone();

    let loaded_data = use_resource(move || {
        let day_for_load = day_for_load.clone();
        async move {
            let pool = pool.read().clone()?;
            let page = db::pages::ensure_journal_page(&pool, &day_for_load)
                .await
                .ok()?;
            let body = db::pages::get_page_text(&pool, &page).await.ok()?;
            Some((page, body))
        }
    });

    use_effect(move || {
        if *loaded.read() {
            return;
        }
        if let Some(Some((page, body))) = loaded_data.read().clone() {
            page_id.set(Some(page));
            text.set(body);
            loaded.set(true);
        }
    });

    rsx! {
        div { class: "view page-view" ,
            header { class: "page-head" ,
                button { class: "secondary", onclick: move |_| on_back.call(()), "‹ Back to Home" }
                h1 { "Journal · {day}" }
            }
            if !*loaded.read() {
                p { class: "muted", "Loading…" }
            } else {
                Editor {
                    text,
                    on_change: move |value: String| {
                        if let (Some(pg), Some(p)) = (page_id.read().clone(), pool.read().clone()) {
                            spawn(async move {
                                let _ = db::pages::save_page_text(&p, &pg, &value).await;
                            });
                        }
                    },
                }
                p { class: "muted", "This page autosaves as you type." }
            }
        }
    }
}
