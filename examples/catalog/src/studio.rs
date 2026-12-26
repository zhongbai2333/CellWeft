//! One composable page for all renderers. No toolkit, device or screen-size checks.
use cellweft_core::{Art, Errors, Field, Response, Session, Update, Value, Values, layout::*};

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
            Field::switch("toc", "生成正文目录", true),
            Field::button("check", "检查版式").help("检查字号及方案名称，支持取消和重试。"),
        ],
    )
}

pub fn studio() -> Session {
    let page = stack([columns([body(), heading()]), scheme()]);
    Session::page("studio", "排版工作台", page)
        .expect("valid studio page")
        .subtitle("编辑正文和章节标题，预览并保存本地方案。")
        .artwork(Art {
            frames: &[r"    .       .        *
  .----.___.----.
 /  ~~~  |  ~~~  \
'--------^--------'"],
        })
        .panel("样式预览", preview)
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

fn preview(v: &Values) -> String {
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
    let offset = match align.as_str() {
        "left" => "",
        "right" => "　　　　　　　　",
        _ => "　　　　",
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
    format!(
        "{name} · {font} {body} px · 标题 {title} px {weight} · {toc}\n\n{offset}第一章　潮汐\n\n{space}{}\n\n{space}{}\n\n纯文本示意，留白按全角字宽估算。",
        SAMPLE[0], SAMPLE[1]
    )
}
