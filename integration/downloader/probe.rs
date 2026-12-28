#[cfg(all(test, feature = "preview-ui"))]
mod cellweft_probe {
    use shelf_check::rules::{literal_id, range};
    #[test]
    fn original_range_semantics() {
        let mut cases = vec![
            "".to_owned(),
            " ".to_owned(),
            " - ".to_owned(),
            "1-1".to_owned(),
            "5".to_owned(),
            "5-5".to_owned(),
            "003-6".to_owned(),
            "12--13".to_owned(),
            "中".to_owned(),
            "1.5".to_owned(),
            "0".to_owned(),
            "1-0".to_owned(),
            "3-2".to_owned(),
            "4-".to_owned(),
            "-2".to_owned(),
            "300000000000000000000".to_owned(),
        ];
        for i in [0, 1, 2, 5, 7, 42, 64, 86, 128, 129, 9999] {
            for j in [0, 1, 2, 5, 42, 64, 86, 128, 129, 9999] {
                cases.push(format!(" {i} - {j} "));
            }
        }
        let mut count = 0;
        for n in [0, 1, 7, 42, 64, 86, 128, 90000] {
            for text in &cases {
                let old = super::parse_range_input(text, n)
                    .map(|s| s.map(|r| (r.start, r.end)))
                    .map_err(|_| ());
                assert_eq!(old, range(text, n).map_err(|_| ()), "{n} {text}");
                count += 1;
            }
        }
        println!("matched {count} chapter cases")
    }
    #[test]
    fn original_book_ids() {
        let ids = [
            "",
            "71001",
            " 71002 ",
            "海风从北岸来",
            "https://example.test/page/71003#x",
            "https://example.test/show?book_id=71004",
            "https://example.test/x?bookId=71003&t=1",
            "分享 https://example.test/page/71001 ",
            "https://example.test/?BOOK_ID=71001",
            "https://example.test/page/not-a-number",
            "００１",
            "-4",
            "https://example.test/page/71001?bookId=71002",
            "介绍 book_id=71001  https://example.test/page/71002 ",
            "附注 https://example.test/page/71003 https://example.test/page/71001?book_id=71002",
            "https://example.test/?BOOKID=71002&book_id=71003",
            "http://example.test/?book_id=&BOOK_ID=71004",
            "/PAGE/71004",
            "/page/x/page/71002",
            "bookId=701 中文",
            "https://example.test/page/71001?Book_Id=71004",
            "https://example.test/?bookid=71001&BOOKID=71002",
            "https://example.test/?book_id=123%20",
            "分享https://example.test/page/71001加油",
            "https://example.test/book_id=12a",
            "https://example.test/t/abc_123/",
            "https://example.test/book_id=abc&page=17",
            "https://example.test/page/0011#简介",
        ];
        for text in ids {
            let old = crate::base_system::book_id::parse_book_id(text);
            assert_eq!(old.as_deref(), literal_id(text), "{text}");
        }
        println!("matched {} literal ID cases", ids.len());
    }
    #[test]
    fn render_without_loading_configuration() {
        use cellweft::{
            Action, Intent, Value,
            surface::{Metrics, Scene},
        };

        let mut app = shelf_check::application();
        let initial = Scene::terminal(&app, Metrics::pointer(120, 34), 0);
        assert_eq!(initial.page, "home");
        assert_eq!(app.form().text("query"), Some(""));
        assert_eq!(app.form().position(), (1, 2));
        assert!(initial.region("field:query").is_some());
        assert!(initial.region("field:find").is_some());
        assert!(initial.region("field:pick-71001").is_none());
        assert!(initial.region("field:start-71001").is_none());
        assert!(app.document().fields.is_empty());

        // A title fragment opens the list. Only an explicit selection
        // opens a book and neither operation submits a download.
        app.submit("query", Value::Text("海".into())).unwrap();
        assert_eq!(app.page_id(), "results");
        assert!(app.form().visible("pick-71001"));
        assert!(app.form().visible("pick-71003"));
        app.send(Intent::on("pick-71003", Action::Activate))
            .unwrap();
        assert_eq!(app.page_id(), "book-71003");
        assert!(app.form().visible("start-71003"));
        assert!(!app.form().visible("from-71003"));
        assert!(app.progress().is_none());
        app.send(Intent::Back).unwrap();
        assert_eq!(app.form().focus_id(), Some("pick-71003"));
        app.send(Intent::Back).unwrap();
        assert_eq!(app.page_id(), "home");
        assert_eq!(app.form().focus_id(), Some("query"));
        assert_eq!(app.form().text("query"), Some("海"));

        // The downloader's own parser resolves the ID on a direct link.
        let link = "https://example.invalid/page/71003";
        let id = crate::base_system::book_id::parse_book_id(link).unwrap();
        app.submit("query", Value::Text(link.into())).unwrap();
        assert_eq!(app.page_id(), format!("book-{id}"));
        assert!(app.progress().is_none());
        assert!(app.document().fields.is_empty());
        println!("verified search, explicit selection, return and direct ID");
    }
}
