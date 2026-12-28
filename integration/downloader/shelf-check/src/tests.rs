use super::*;
use cellweft_core::{
    Intent,
    grid::{Event, Metrics, Scene, Surface},
};

fn set(s: &mut Session, id: &str, input: &str) {
    s.send(Intent::on(id, Action::Set(Value::Text(input.to_owned()))))
        .unwrap();
}

#[test]
fn ranges_are_one_based_and_inclusive() {
    for (input, range) in [
        ("  ", None),
        ("5", Some((5, 12))),
        ("-3", Some((1, 3))),
        (" 5 - 5 ", Some((5, 5))),
        ("8-", Some((8, 12))),
        ("11-99", Some((11, 12))),
    ] {
        assert_eq!(rules::range(input, 12), Ok(range), "{input}");
    }
    for input in ["0", "0-5", "4-0", "-0", "12-11", "13", "1--5", "NaN", "5.0"] {
        assert!(rules::range(input, 12).is_err(), "{input}");
    }
}

#[test]
fn share_text_prefers_the_first_url_then_its_first_valid_parameter() {
    for (input, wanted) in [
        ("介绍 book_id=1 https://x.test/page/2", Some("2")),
        (
            "https://x.test/page/1 https://y.test/page/2?book_id=3",
            Some("1"),
        ),
        ("https://x.test/page/1?BOOKID=2&book_id=3", Some("2")),
        ("book_id=无效&bookId=7", Some("7")),
        ("/PAGE/2", None),
        ("https://x.test/t/short_token/", None),
        ("https://x.test/中文?b字=4", None),
    ] {
        assert_eq!(rules::literal_id(input), wanted);
    }
}

fn hit(s: &mut Session, id: &str) {
    s.send(Intent::on(id, Action::Activate)).unwrap();
}
fn put(s: &mut Session, id: &str, n: i32) {
    s.send(Intent::on(id, Action::Set(Value::Number(n))))
        .unwrap();
}
fn search(s: &mut Session, term: &str) {
    s.submit("query", Value::Text(term.into())).unwrap();
}
fn finish(s: &mut Session) {
    let token = s.task_token().unwrap();
    for _ in 0..60 {
        s.advance(token.ticket()).unwrap();
        if !token.is_current(s) {
            return;
        }
    }
    panic!("simulated job did not complete");
}
#[test]
fn first_screen_is_search_only_and_direct_matches_require_confirmation() {
    let mut s = application();
    assert_eq!(s.form().position(), (1, 2));
    let mut host = Surface::default();
    let home = host.render(&s, Metrics::pointer(166, 42), 0);
    assert_eq!(home.page, "home");
    for id in [
        "back",
        "find",
        "save",
        "field:pick-71001",
        "field:start-71003",
        "field:more-71003",
        "tasks",
        "status",
    ] {
        assert!(home.region(id).is_none(), "{id}");
    }
    assert_eq!(
        home.region("field:query").unwrap().label,
        "书名、作者、书号或链接"
    );
    for text in [
        " 海上旧书 ",
        "顾池",
        "71003",
        "https://example.invalid/page/71003?x=3",
        "分享?BOOK_ID=71003&source=1",
    ] {
        search(&mut s, text);
        assert_eq!(s.path().collect::<Vec<_>>(), ["home", "book-71003"]);
        assert_eq!(s.form().focus_id(), Some("start-71003"));
        assert!(!s.form().visible("from-71003"));
        assert!(s.progress().is_none());
        #[cfg(all(feature = "terminal", not(target_arch = "wasm32")))]
        {
            let output = cellweft::linear::describe(&s);
            assert!(output.contains("海上旧书店"), "{output}");
            assert!(!output.contains("海风从北岸来") && !output.contains("起始章"));
        }
        s.send(Intent::Back).unwrap();
        assert_eq!(s.form().focus_id(), Some("query"));
        assert_eq!(s.form().text("query"), Some(text));
    }
    assert!(!s.dirty() && !s.can_undo() && s.document().fields.is_empty());
}
#[test]
fn choose_a_result_and_return_to_the_same_item_and_book_specific_options() {
    let mut s = application();
    search(&mut s, "海");
    assert_eq!(s.form().position(), (1, 2));
    hit(&mut s, "pick-71003");
    hit(&mut s, "more-71003");
    put(&mut s, "from-71003", 5);
    put(&mut s, "to-71003", 5);
    set(&mut s, "format-71003", "TXT");
    let expected = "下载第 5 章 · TXT";
    assert_eq!(s.form().get("start-71003").unwrap().label, expected);
    s.send(Intent::Back).unwrap();
    assert_eq!(s.page_id(), "book-71003");
    assert_eq!(s.form().focus_id(), Some("more-71003"));
    assert!(!s.form().visible("format-71003"));
    s.send(Intent::Back).unwrap();
    assert_eq!(s.form().focus_id(), Some("pick-71003"));
    hit(&mut s, "pick-71001");
    assert_eq!(
        s.form().get("start-71001").unwrap().label,
        "下载全书 · EPUB"
    );
    s.send(Intent::Back).unwrap();
    hit(&mut s, "pick-71003");
    assert_eq!(s.form().get("start-71003").unwrap().label, expected);
    hit(&mut s, "start-71003");
    assert_eq!(s.progress().unwrap().name, "海上旧书店 · 第 5 章 · TXT");
    assert_eq!(s.form().focus_id(), Some("again-71003"));
    hit(&mut s, "again-71003");
    assert_eq!(s.form().focus_id(), Some("query"));
    search(&mut s, "月亮");
    hit(&mut s, "start-71004");
    assert_eq!(s.queued(), 1);
    assert_eq!(
        s.send(Intent::on("start-71004", Action::Activate)),
        Err(Reject::Blocked)
    );
    hit(&mut s, "again-71004");
    set(&mut s, "query", "新问题");
    finish(&mut s);
    assert_eq!(s.form().focus_id(), Some("query"));
    assert_eq!(s.progress().unwrap().name, "月亮邮局 · 全书 · EPUB");
    finish(&mut s);
    assert_eq!(s.form().text("query"), Some("新问题"));
    hit(&mut s, "history-home");
    let body = &s.dialog().unwrap().body;
    assert!(body.contains("第 5 章 · TXT") && body.contains("月亮邮局 · 全书 · EPUB"));
    assert_eq!(s.task_records().len(), 2);
    assert!(!s.dirty() && s.document().fields.is_empty());
}
#[test]
fn error_empty_results_and_invalid_ranges_are_recoverable_without_work() {
    let mut s = application();
    search(&mut s, " ");
    assert!(s.notice().error);
    assert_eq!(s.form().focus_id(), Some("query"));
    let mut host = Surface::default();
    let scene = host.render(&s, Metrics::touch(35, 18), 0);
    assert!(scene.region("status").is_some());
    search(&mut s, "不存在");
    assert_eq!(s.page_id(), "results");
    assert_eq!(s.form().focus_id(), Some("change"));
    assert!(!s.form().visible("pick-71003"));
    hit(&mut s, "change");
    search(&mut s, "71004");
    hit(&mut s, "more-71004");
    for n in [0, 43] {
        assert!(
            s.send(Intent::on("from-71004", Action::Set(Value::Number(n))))
                .is_err()
        );
    }
    put(&mut s, "from-71004", 7);
    put(&mut s, "to-71004", 2);
    hit(&mut s, "more-71004");
    assert!(!s.form().visible("from-71004"));
    hit(&mut s, "start-71004");
    assert_eq!(s.form().focus_id(), Some("from-71004"));
    assert!(s.errors().contains_key("from-71004"));
    assert!(s.notice().error && s.progress().is_none());
    put(&mut s, "to-71004", 7);
    assert!(s.errors().is_empty());
    hit(&mut s, "start-71004");
    assert_eq!(s.progress().unwrap().name, "月亮邮局 · 第 7 章 · EPUB");
}
#[test]
fn cancel_failure_late_reports_and_explicit_resubmit_are_isolated() {
    let mut s = application();
    search(&mut s, "71003");
    hit(&mut s, "start-71003");
    let first = s.task_token().unwrap();
    s.cancel(&first).unwrap();
    assert!(!s.pending("71003"));
    hit(&mut s, "start-71003");
    let failed = s.task_token().unwrap();
    assert_eq!(
        first.report(&mut s, Update::Done("late".into())),
        Err(Reject::Stale)
    );
    hit(&mut s, "again-71003");
    search(&mut s, "月亮");
    failed
        .report(&mut s, Update::Failed("离线".into()))
        .unwrap();
    assert!(s.task_records()[0].task.name.contains("海上旧书店"));
    assert_eq!(s.task_records()[0].outcome, Outcome::Failed);
    assert_eq!(s.task_records()[1].outcome, Outcome::Cancelled);
    assert!(!s.can_retry());
    assert!(s.send(Intent::Retry).is_err());
    assert!(s.progress().is_none());
    for n in 1..=10 {
        if !s.form().visible("to-71004") {
            hit(&mut s, "more-71004");
        }
        put(&mut s, "to-71004", n);
        hit(&mut s, "start-71004");
        finish(&mut s);
    }
    assert_eq!(s.task_records().len(), 8);
    assert!(s.task_records()[0].task.name.contains("第 1–10 章"));
    assert!(s.task_records()[7].task.name.contains("第 1–3 章"));
    assert!(!application().has_task_center());
}
#[test]
fn book_targets_survive_reflow_and_expire_on_page_change() {
    let mut s = application();
    search(&mut s, "海");
    let mut host = Surface::default();
    for cols in [24, 30, 39, 48, 68, 75, 80, 96, 119, 165, 230] {
        for rows in [6, 12, 24, 46] {
            for m in [Metrics::pointer(cols, rows), Metrics::touch(cols, rows)] {
                let window = host.render(&s, m, 0);
                let tty = Scene::terminal(&s, m, 0);
                for scene in [window, &tty] {
                    let items = scene
                        .nodes
                        .iter()
                        .filter(|r| r.id.starts_with("field:pick-"))
                        .collect::<Vec<_>>();
                    assert_eq!(items.len(), 2, "{m:?}");
                    for r in items {
                        assert!(
                            r.rect.w >= m.min_w
                                && r.rect.h >= usize::from(m.min_h)
                                && r.rect.right() <= cols
                        );
                        assert_eq!(r.checked, None);
                    }
                    assert!(scene.region("field:query").is_none());
                }
            }
        }
    }
    let v = host.scene().unwrap().version;
    host.dispatch(&mut s, Event::new(v, "field:pick-71003"))
        .unwrap();
    assert_eq!(s.page_id(), "book-71003");
    assert!(matches!(
        host.dispatch(&mut s, Event::new(v, "field:pick-71001")),
        Err(Reject::Stale)
    ));
    assert!(s.progress().is_none());
}

#[test]
fn editing_the_home_prompt_keeps_its_anchor_and_cancel_does_not_search() {
    let mut s = application();
    let mut host = Surface::default();
    for m in [
        Metrics::touch(33, 24),
        Metrics::pointer(145, 40),
        Metrics::touch(44, 35),
    ] {
        let home = host.render(&s, m, 0);
        let rect = home.region("field:query").unwrap().rect;
        let button = home.region("field:find").unwrap().rect;
        let start = Event::new(home.version, "field:query");
        host.dispatch(&mut s, start).unwrap();
        let editor = host.render(&s, m, 0);
        assert_eq!(editor.scope, "edit");
        assert_eq!(editor.region("edit").unwrap().rect, rect);
        assert_eq!(editor.region("commit").unwrap().rect, button);
        assert_eq!(editor.region("commit").unwrap().label, "查找");
        assert!(editor.region("field:find").is_none());
        let cancel = Event::new(editor.version, "key:back");
        host.dispatch(&mut s, cancel).unwrap();
        assert_eq!(s.page_id(), "home");
        assert_eq!(s.form().text("query"), Some(""));
    }
}

#[test]
fn an_accessibility_size_hint_and_example_id_fit_before_and_after_input() {
    for width in [14, 16, 17, 19, 21, 25, 31, 42] {
        let mut s = application();
        let m = Metrics {
            cols: width,
            rows: 16,
            min_w: 3,
            min_h: 1,
        };
        let mut host = Surface::default();
        let home = host.render(&s, m, 0);
        let area = home.region("field:query").unwrap().rect;
        let action = home.region("field:find").unwrap().rect;
        let ink = home
            .ink
            .iter()
            .filter(|run| area.contains(run.rect.x, run.rect.y))
            .map(|run| run.text.as_str())
            .collect::<String>();
        assert!(
            ink.contains("书名、作者、书号或链接"),
            "width={width}: {ink}"
        );
        let mut rows = std::collections::BTreeMap::<usize, String>::new();
        for run in &home.ink {
            if area.contains(run.rect.x, run.rect.y) {
                rows.entry(run.rect.y).or_default().push_str(&run.text);
            }
        }
        for term in ["书名", "作者", "书号", "链接"] {
            assert!(
                rows.values().any(|row| row.contains(term)),
                "{width} {rows:?}"
            );
        }
        assert!(
            home.ink.iter().any(|run| run.text.contains("71003")),
            "width={width}"
        );
        set(
            &mut s,
            "query",
            "https://example.invalid/page/71003?from=share",
        );
        let with_value = host.render(&s, m, 0);
        assert_eq!(with_value.region("field:query").unwrap().rect, area);
        assert_eq!(with_value.region("field:find").unwrap().rect, action);
    }
}

#[test]
fn detail_spacing_is_stable_under_focus_errors_and_resizing() {
    let mut s = application();
    let mut surface = Surface::default();
    search(&mut s, "71003");
    hit(&mut s, "more-71003");
    let ids = [
        "field:start-71003",
        "field:more-71003",
        "dec:from-71003",
        "field:from-71003",
        "inc:from-71003",
        "dec:to-71003",
        "field:to-71003",
        "inc:to-71003",
        "option:format-71003:0",
        "option:format-71003:1",
    ];
    let bounds =
        |scene: &Scene| ids.map(|id| scene.region(id).unwrap_or_else(|| panic!("{id}")).rect);
    for cols in [35, 39, 43, 47, 48, 49, 62, 63, 64, 65, 68, 69, 126, 217] {
        for m in [Metrics::touch(cols, 28), Metrics::pointer(cols, 34)] {
            put(&mut s, "from-71003", 1);
            put(&mut s, "to-71003", 64);
            let before = bounds(surface.render(&s, m, 0));
            let [go, more, dec, _, inc, dec2, _, inc2, first, last] = before;
            assert_eq!(go.x, (cols - cols.min(68)) / 2 + 2);
            assert_eq!(go.w, cols.min(68) - 4);
            assert_eq!((go.x, go.w), (more.x, more.w));
            assert_eq!((dec.x, dec2.x), (first.x, first.x));
            assert_eq!(
                (inc.right(), inc2.right(), last.right()),
                (go.right(), go.right(), go.right())
            );
            assert_eq!(more.y, go.end() + 1);
            assert_eq!(dec.y, more.end() + 1);
            assert_eq!(dec2.y, dec.end() + 1);
            assert_eq!(first.y, dec2.end() + 1);
            put(&mut s, "from-71003", 7);
            put(&mut s, "to-71003", 2);
            hit(&mut s, "start-71003");
            let error = surface.render(&s, m, 0);
            assert_eq!(before, bounds(error), "{m:?} moved when validation failed");
            assert_eq!(error.region("status").unwrap().rect.y, dec.end());
            let edge = |t: &str| {
                error
                    .ink
                    .iter()
                    .find(|run| more.contains(run.rect.x, run.rect.y) && run.text == t)
                    .unwrap()
                    .rect
            };
            assert_eq!(edge("[").x - more.x, 2);
            assert_eq!(more.right() - edge("]").right(), 2);
            put(&mut s, "to-71003", 8);
            assert_eq!(before, bounds(surface.render(&s, m, 0)));
        }
    }
}
