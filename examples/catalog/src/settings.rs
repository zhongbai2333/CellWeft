use cellweft_core::prelude::*;

pub fn settings() -> Session {
    Session::new(
        "settings",
        "阅读样式",
        vec![
            Field::stepper("indent", "首行缩进", 2, 0, 4, "em")
                .group("段落")
                .help("每个自然段首行留出的字宽。"),
            Field::switch("bold", "标题加粗", true)
                .group("标题")
                .help("用更醒目的字重区分章节标题。"),
            Field::switch("toc", "正文目录", true)
                .group("结构")
                .help("在正文前保留一页可见的目录。"),
            Field::choice(
                "font",
                "正文字体",
                "serif",
                [("serif", "宋体"), ("sans", "黑体"), ("kai", "楷体")],
            )
            .group("段落")
            .help("为样式选择首选字族。"),
            Field::stepper("size", "文字大小", 18, 12, 36, "px")
                .group("段落")
                .help("设置阅读字号。"),
            Field::text("name", "方案名称", "晚风", 32)
                .group("方案")
                .help("请填写 1 到 32 个字符，不能全为空格。"),
            Field::button("proof", "检查样式")
                .group("方案")
                .help("分步检查当前样式，可在完成前取消。"),
        ],
    )
    .unwrap()
    .with_layout(workspace().navigation(0).main_min(48).preview(36, 45))
    .responsive(|view, page| {
        if view.rows >= 33 && !view.touch_mode() {
            page.style.density = Density::Comfortable;
            page.style.row_gap = u16::from(view.rows >= 40);
        }
    })
    .subtitle("调整字号、缩进和目录，再保存为本地偏好。")
    .panel("样式预览", |values| {
        let (Value::Number(indent), Value::Number(px), Value::Text(font)) =
            (&values["indent"], &values["size"], &values["font"])
        else { unreachable!() };
        let font = match font.as_str() { "kai" => "楷体", "sans" => "黑体", _ => "宋体" };
        let title = if values["bold"] == Value::Flag(true) { "加粗" } else { "常规" };
        let toc = if values["toc"] == Value::Flag(true) { "有目录" } else { "无目录" };
        let pad = "　".repeat(*indent as usize);
        format!(
            "{font} · {px} px · 标题{title} · {toc}\n\n第一章　潮声\n\n{pad}海风翻过堤岸。远处的渔船回到港口，灯光连成一线。\n\n{pad}凌晨四点，第一封信落在窗边。\n\n纯文本示意，缩进按全角字宽显示。"
        )
    })
    .artwork(Art {
        frames: &[
            r"     .      *     .
   .-------. .-------.
  / .----.  |  .----. \
 /  .---.   |   .---.  \
'--------.__|__.--------'",
            r"     *      .      .
   .-------. .-------.
  / .----.  |  .----. \
 /  .---.   |   .---.  \
'--------.__|__.--------'",
        ],
    })
    .validate_with(|v| {
        let mut errors = Errors::new();
        if matches!(&v["name"],Value::Text(name) if name.trim().is_empty()) {
            errors.insert("name".into(), "请填写方案名称".into());
        }
        errors
    })
    .on_button(|_, values| {
        let valid = matches!(&values["name"],Value::Text(t) if !t.trim().is_empty());
        let size = values["size"].clone();
        let indent = values["indent"].clone();
        let mut lines = 0;
        let mut longest = 0;
        let mut sample = [
            "海风翻过堤岸。",
            "远处的渔船回到港口，灯光连成一线。",
            "凌晨四点，第一封信落在窗边。",
        ]
        .into_iter()
        .cycle()
        .take(24);
        Response::task("样式检查", move || {
            if let Some(line) = sample.next() {
                lines += 1;
                longest = longest.max(line.chars().count() as i32);
                return Update::Progress(lines * 4);
            }
            if !valid {
                return Update::Failed("方案名称为空。请填写后重试。".into());
            }
            let (Value::Number(px), Value::Number(em)) = (&size, &indent) else {
                unreachable!()
            };
            Update::Done(format!(
                "样式检查完成。按全角字宽估算，最长样句约占 {} px。",
                (longest + em) * px
            ))
        })
    })
}
