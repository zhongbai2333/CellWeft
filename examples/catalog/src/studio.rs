//! One composable page for all renderers. Breakpoints use available character cells.
use cellweft_core::prelude::*;

fn body() -> Block {
    section(
        "正文段落",
        [
            Field::slider("size", "正文字号", 18, 12, 32, "px").help("调整阅读时的文字大小。"),
            Field::stepper("indent", "首行缩进", 2, 0, 4, "em").help("每个自然段第一行的留白。"),
            Field::choice(
                "font",
                "正文字体",
                "serif",
                [("serif", "宋体"), ("sans", "黑体"), ("kai", "楷体")],
            ),
        ],
    )
}

fn heading() -> Block {
    section(
        "章节标题",
        [
            Field::stepper("title_size", "标题字号", 26, 16, 48, "px")
                .help("标题字号不能小于正文字号。"),
            Field::segmented(
                "align",
                "标题对齐",
                "center",
                [("left", "居左"), ("center", "居中"), ("right", "居右")],
            ),
            Field::switch("bold", "标题加粗", true),
        ],
    )
}

fn scheme() -> Block {
    section(
        "方案管理",
        [
            Field::text("name", "方案名称", "海边来信", 32).help("为这套排版起个名字。"),
            Field::switch("toc", "生成正文目录", true)
                .switch_style(SwitchStyle::labels("< 收录 >", "< 跳过 >")),
            Field::button("check", "检查版式")
                .tone(Tone::Positive)
                .help("检查字号及方案名称，支持取消和重试。"),
        ],
    )
}

pub fn studio() -> Session {
    let page = stack([grid(2, 36, [body(), heading()]), scheme()]);
    Composition::workbench(page)
        .build("studio", "排版工作台")
        .expect("valid studio page")
        .brand("Folio")
        .hierarchy(Hierarchy {
            section: Some(TextStyle {
                tone: Tone::Foreground,
                marker: "##",
                bold: true,
                ..TextStyle::default()
            }),
            ..Hierarchy::quiet()
        })
        .cues(Cues {
            action: Tone::Foreground,
            ..Cues::default()
        })
        .field_cues("size", Cues::default())
        .toolbar(Toolbar::Full)
        .with_layout(workspace().navigation(24).preview(38, 42))
        .responsive(|view, page| {
            if view.cols < 48 {
                // Keep the first character for the title on very narrow screens.
                page.hierarchy.section = Some(TextStyle {
                    bold: true,
                    rule: true,
                    ..TextStyle::default()
                });
            }
            if view.cols >= 120 && view.rows >= 32 {
                page.style.density = Density::Comfortable;
                page.style.row_gap = u16::from(view.rows >= 36);
                page.style.column_gap = 3;
            }
            if view.cols >= 200 {
                page.style.margin = Some(5);
                page.style.column_gap = 4;
            }
        })
        .subtitle("编辑正文和章节标题，预览并保存本地方案。")
        .artwork(Art {
            frames: &[r"    .       .        *
  .----.___.----.
 /  ~~~  |  ~~~  \
'--------^--------'"],
        })
        .rich_panel("样式预览", preview)
        .validate_with(validate)
        .on_button(|_, values| {
            let errors = validate(values);
            let mut lines = SAMPLE.iter().flat_map(|s| s.split('，')).cycle().take(16);
            let mut preview_width = 0;
            let mut checked = 0;
            Response::task("检查版式", move || {
                if let Some(line) = lines.next() {
                    checked += 1;
                    preview_width = preview_width.max(line.chars().count());
                    return Update::Progress(checked * 6);
                }
                if let Some(reason) = errors.values().next() {
                    Update::Failed(reason.clone())
                } else {
                    Update::Done(format!("检查通过，最长样句为 {preview_width} 字。"))
                }
            })
        })
}

fn validate(v: &Values) -> Errors {
    let mut errors = Errors::new();
    if let (Value::Number(body), Value::Number(title)) = (&v["size"], &v["title_size"])
        && title < body
    {
        errors.insert("title_size".into(), "标题字号不能小于正文字号".into());
    }
    if matches!(&v["name"], Value::Text(t) if t.trim().is_empty()) {
        errors.insert("name".into(), "请填写方案名称".into());
    }
    errors
}

const SAMPLE: &[&str] = &[
    "渡船刚靠岸，远处的灯塔便亮了。",
    "风把海盐吹进信封，也把雨声带到窗前。",
];

fn preview(v: &Values) -> Vec<Paragraph> {
    let (
        Value::Number(indent),
        Value::Number(body),
        Value::Number(title),
        Value::Text(font),
        Value::Text(align),
        Value::Text(name),
    ) = (
        &v["indent"],
        &v["size"],
        &v["title_size"],
        &v["font"],
        &v["align"],
        &v["name"],
    )
    else {
        unreachable!()
    };
    let space = "　".repeat(*indent as usize);
    let alignment = match align.as_str() {
        "left" => Align::Start,
        "right" => Align::End,
        _ => Align::Center,
    };
    let font = match font.as_str() {
        "kai" => "楷体",
        "sans" => "黑体",
        _ => "宋体",
    };
    let weight = if v["bold"] == Value::Flag(true) {
        "加粗"
    } else {
        "常规"
    };
    let toc = if v["toc"] == Value::Flag(true) {
        "有目录"
    } else {
        "无目录"
    };
    let heading = paragraph("第一章　潮汐").align(alignment).measure(68);
    let heading = if v["bold"] == Value::Flag(true) {
        heading.bold()
    } else {
        heading
    };
    vec![
        lead(format!("{name}  /  {toc}")).tone(Tone::Positive),
        paragraph(format!("{font} {body} px   标题 {title} px {weight}")).tone(Tone::Muted),
        paragraph(""),
        heading,
        paragraph(""),
        paragraph(format!("{space}{}", SAMPLE[0])).measure(68),
        paragraph(""),
        paragraph(format!("{space}{}", SAMPLE[1])).measure(68),
        paragraph(""),
        paragraph(format!("{space}船上的人向岸边挥了挥手。他看见邮局的窗子还亮着，那封迟到了两年的信，终于能在天黑前送到。")).measure(68),
        paragraph(""),
        note("字体和字号以参数标注。"),
    ]
}
