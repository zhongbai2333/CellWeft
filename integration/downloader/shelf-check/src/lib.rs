//! Offline consumer of CellWeft's public API. All books are fictional.
//! No downloader, HTTP, file output, authentication or background service.
use cellweft_core::{Form, prelude::*};
pub mod rules;

#[derive(Clone, Copy)]
struct Book {
    id: &'static str,
    title: &'static str,
    author: &'static str,
    total: usize,
    description: &'static str,
}
const BOOKS: &[Book] = &[
    Book {
        id: "71001",
        title: "海风从北岸来",
        author: "林桥",
        total: 128,
        description: "修复一台旧收音机后，沈原每晚都能听见十年前的港口天气预报。",
    },
    Book {
        id: "71002",
        title: "零点十三分",
        author: "屿白",
        total: 86,
        description: "最后一班列车抵达空站。月台上多了一只署名明天的信封。",
    },
    Book {
        id: "71003",
        title: "海上旧书店",
        author: "顾池",
        total: 64,
        description: "每逢涨潮，一家只卖二手旅行手记的书店就会驶进小湾。",
    },
    Book {
        id: "71004",
        title: "月亮邮局",
        author: "林桥",
        total: 42,
        description: "一名见习邮差为搬离山城的人们投递迟到了四十年的明信片。",
    },
];
const COLORS: &[Theme] = &[
    Theme {
        name: "余晖",
        line: 0x536172,
        background: 0x10151b,
        surface: 0x1d2733,
        foreground: 0xf0eee8,
        muted: 0xa8b8c8,
        accent: 0xff907c,
        positive: 0x87debc,
        warning: 0xffcd76,
        error: 0xff9d9d,
    },
    THEMES[0],
    THEMES[2],
    THEMES[3],
];

fn matches(form: &Form) -> Vec<Book> {
    let input = form.text("query").unwrap_or_default().trim();
    if let Some(id) = rules::literal_id(input) {
        BOOKS.iter().copied().filter(|b| b.id == id).collect()
    } else {
        BOOKS
            .iter()
            .copied()
            .filter(|b| b.title.contains(input) || b.author.contains(input))
            .collect()
    }
}

// All tasks carry a confirmed snapshot. Neither the selected page nor the
// editor values are consulted by a running or queued plan.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Plan {
    book_id: &'static str,
    title: &'static str,
    chapters: (usize, usize),
    total: usize,
    format: String,
}
impl Plan {
    fn from(form: &Form, book: Book) -> Result<Self, &'static str> {
        let field = |prefix| format!("{prefix}-{}", book.id);
        let first = form.number(&field("from")).ok_or("缺少起始章")?;
        let last = form.number(&field("to")).ok_or("缺少结束章")?;
        let chapters = rules::range(&format!("{first}-{last}"), book.total)?.ok_or("请选择章节")?;
        Ok(Self {
            book_id: book.id,
            title: book.title,
            chapters,
            total: book.total,
            format: form.text(&field("format")).ok_or("请选择格式")?.to_owned(),
        })
    }
    fn scope(&self) -> String {
        let (first, last) = self.chapters;
        if (first, last) == (1, self.total) {
            "全书".into()
        } else if first == last {
            format!("第 {first} 章")
        } else {
            format!("第 {first}–{last} 章")
        }
    }
    fn simulate(self) -> Response {
        let label = format!("{} · {} · {}", self.title, self.scope(), self.format);
        let mut percent = 0;
        let id = self.book_id;
        Response::Background(
            Background::new(label, move || {
                percent += 2;
                if percent < 100 {
                    Update::Progress(percent)
                } else {
                    Update::Done(format!(
                        "模拟完成 · {} · {} · {}",
                        self.title,
                        self.scope(),
                        self.format
                    ))
                }
            })
            .key(id),
        )
    }
}

/// Optional ink. Short screens keep their space for the search field.
/// The Chinese section heading supplies the name in every reading mode.
struct Wordmark;
const MARK: [&str; 5] = [
    r"  ______ ____  __  ______  __________",
    r" /_  __// __ \/  |/  /   |/_  __/ __ \",
    r"  / /  / / / / /|_/ / /| | / / / / / /",
    r" / /  / /_/ / /  / / ___ |/ / / /_/ /",
    r"/_/   \____/_/  /_/_/  |_/_/  \____/",
];
impl Wordmark {
    fn rows(c: &Context<'_>) -> usize {
        if !c.session.preferences().art || c.remaining_rows < 14 {
            0
        } else if c.width >= 40 && c.remaining_rows >= 19 {
            5
        } else {
            1
        }
    }
}
impl Widget for Wordmark {
    fn measure(&self, c: &Context<'_>) -> usize {
        let rows = Self::rows(c);
        let space = c
            .remaining_rows
            .saturating_sub(rows + 8 + c.row_height() * 2);
        rows + space / 2
    }
    fn draw(&self, c: &Context<'_>, p: &mut Painter<'_>) {
        let rows = Self::rows(c);
        if rows == 0 {
            return;
        }
        let mark: &[&str] = if rows == 5 { &MARK } else { &["T O M A T O"] };
        let x = if rows == 5 {
            p.width().saturating_sub(38) / 2
        } else {
            p.width().saturating_sub(11) / 2
        };
        for (i, line) in mark.iter().enumerate() {
            let row = Cells::new(x, p.height() - rows + i, p.width() - x, 1);
            p.write(row, line, p.theme().accent, true, Align::Start);
        }
    }
}

// Text at the same level shares the page edge. Indents are reserved
// for controls and their focus, error and disclosure markers.
fn caption(text: impl Into<String>) -> Paragraph {
    note(text).indent(0)
}
fn headline(text: impl Into<String>) -> Paragraph {
    lead(text).marker("")
}

// While work is pending, the built-in task bar follows the user across pages.
// When idle, provide one entry to the whole bounded history, only if nonempty.
fn recent(page: &str) -> Block {
    show_if(
        |s| s.progress().is_none() && !s.task_records().is_empty(),
        flow(
            0,
            blocks![
                live_text(|s| {
                    let Some(row) = s.task_records().front() else {
                        return note("");
                    };
                    let (status, tone) = match row.outcome {
                        Outcome::Completed => ("模拟完成", Tone::Positive),
                        Outcome::Cancelled => ("已取消", Tone::Muted),
                        Outcome::Failed => ("失败", Tone::Error),
                    };
                    caption(format!("{status} · {}", row.task.name)).tone(tone)
                }),
                command(&format!("history-{page}"), "任务记录", Intent::Tasks)
            ],
        ),
    )
}

fn home() -> Page {
    let search = split(
        prompt("query", "书名、作者、书号或链接", "", 256).transient(),
        primary("find", "查找"),
    )
    .minimums(29, 12)
    .ratio(4, 1);
    let heading = Section::new(
        "番茄小说下载器",
        [frame(stack(blocks![
            search,
            flow(
                0,
                [
                    caption("搜「海」或 71003").align(Align::Center),
                    caption("离线，不写文件").align(Align::Center),
                ]
            ),
            recent("home")
        ]))
        .border(Border::None)
        .padding(0, 1)],
    )
    .as_title()
    .style(TextStyle {
        alignment: Align::Center,
        bold: true,
        tone: Tone::Foreground,
        ..TextStyle::default()
    });
    Page::new(
        "home",
        "书目检索",
        stack(blocks![widget(Wordmark), heading]),
    )
    .chrome(Chrome {
        header: false,
        ..Chrome::minimal()
    })
    .focus("query")
    .return_focus("query")
    .layout(centered(68))
}

fn results() -> Page {
    let mut body = vec![live_text(|s| {
        let count = matches(s.form()).len();
        if count == 0 {
            headline("没有找到匹配的书").tone(Tone::Warning)
        } else {
            headline(format!("找到 {count} 本，选择一本查看详情"))
        }
    })];
    for b in BOOKS.iter().copied() {
        let label = format!("{}  {} · {}章", b.title, b.author, b.total);
        body.push(show_if(
            move |s| matches(s.form()).iter().any(|book| book.id == b.id),
            link(&format!("pick-{}", b.id), &label, &format!("book-{}", b.id)),
        ));
    }
    body.push(show_if(
        |s| matches(s.form()).is_empty(),
        stack(blocks![
            caption("这份离线样板只有四本虚构书。试试搜「林桥」或 71003。"),
            command("change", "换个关键词", Intent::Back)
        ]),
    ));
    body.push(recent("results"));
    Page::new("results", "搜索结果", stack(body)).layout(centered(68))
}

// A stable page per fixture illustrates that every book has its own draft.
// A production catalogue can instead use a single route and an ID-keyed model.
fn detail(b: Book) -> Page {
    let key = |name| format!("{name}-{}", b.id);
    let total = b.total as i32;
    let summary = flow(
        0,
        blocks![
            headline(b.title),
            caption(format!("{}  /  {} 章  /  书号 {}", b.author, b.total, b.id)),
        ],
    );
    let options = disclosure(
        &key("more"),
        "调整范围与格式",
        stack(blocks![
            Field::stepper(&key("from"), "起始章", 1, 1, total, "").transient(),
            Field::stepper(&key("to"), "结束章", total, 1, total, "").transient(),
            Field::segmented(
                &key("format"),
                "格式",
                "EPUB",
                [("EPUB", "EPUB"), ("TXT", "TXT")]
            )
            .transient(),
        ]),
    );
    let start =
        live_label(
            primary(&key("start"), "下载").group(b.title),
            move |s| match Plan::from(s.form(), b) {
                Ok(plan) => format!("下载{} · {}", plan.scope(), plan.format),
                Err(_) => "请调整章节范围".into(),
            },
        );
    let controls = show_if(move |s| !s.pending(b.id), stack([start, options]));
    let submitted = show_if(
        move |s| s.pending(b.id),
        stack(blocks![
            live_text(move |s| {
                let running = s
                    .progress()
                    .is_some_and(|p| s.task_key(p.ticket) == Some(b.id));
                headline(if running {
                    "正在模拟下载"
                } else {
                    "已加入队列"
                })
                .tone(Tone::Positive)
            }),
            command(&key("again"), "再找一本", Intent::Home),
        ]),
    );
    Page::new(
        &key("book"),
        "书籍详情",
        stack(blocks![
            summary,
            paragraph(b.description),
            controls,
            submitted,
            caption("离线，不写文件"),
            recent(b.id)
        ]),
    )
    .focus(&key("start"))
    .layout(centered(68))
}

pub fn application() -> Session {
    let pages = [home(), results()]
        .into_iter()
        .chain(BOOKS.iter().copied().map(detail));
    Session::pages("shelf_check", pages)
        .expect("unique routes and controls")
        .submit_with("query", "find")
        .expect("search action")
        .task_limits(4, 8)
        .brand("TOMATO")
        .hierarchy(Hierarchy::quiet())
        .themes(COLORS)
        .chrome(Chrome::minimal())
        .style(
            Style::default()
                .margins(2, 1)
                .gap(2, 1)
                .control_padding(2)
                .value_width(20)
                .dialog_width(68)
                .border(Border::None),
        )
        .responsive(|m, page| {
            if m.rows >= 25 && !m.touch_mode() {
                page.style.density = Density::Comfortable
            }
        })
        .try_on_form_button(|id, form| {
            if id == "find" {
                if form.text("query").unwrap_or_default().trim().is_empty() {
                    return Ok(Response::invalid("query", "请输入书名、作者、书号或链接"));
                }
                return Ok(match matches(form).as_slice() {
                    [b] => Response::push(format!("book-{}", b.id)),
                    _ => Response::push("results"),
                });
            }
            let Some(book) = BOOKS
                .iter()
                .find(|b| id.strip_prefix("start-") == Some(b.id))
            else {
                return Err("找不到对应的书目".into());
            };
            Ok(match Plan::from(form, *book) {
                Ok(plan) => plan.simulate(),
                Err(reason) => Response::invalid(format!("from-{}", book.id), reason),
            })
        })
}

#[cfg(test)]
mod tests;
