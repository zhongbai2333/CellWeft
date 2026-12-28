use cellweft_core::prelude::*;

fn validate(v: &Values) -> Errors {
    let mut errors = Errors::new();
    if matches!(&v["name"],Value::Text(name) if name.trim().is_empty()) {
        errors.insert("name".into(), "显示名称不能为空".into());
    }
    if matches!(&v["alias"],Value::Text(alias) if !(3..=20).contains(&alias.len()))
        || matches!(&v["alias"],Value::Text(a) if !a.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'))
    {
        errors.insert("alias".into(), "请输入 3 到 20 位字母、数字或下划线".into());
    }
    errors
}

pub fn profile() -> Session {
    let identity = section(
        "基本资料",
        [
            Field::text("name", "显示名称", "", 30).help("可以使用中文和表情。"),
            Field::text("alias", "用户名", "", 20).help("3 到 20 位英文字母、数字或下划线。"),
        ],
    );
    let preferences = section(
        "偏好",
        [
            Field::choice(
                "locale",
                "语言",
                "zh-Hans",
                [
                    ("zh-Hans", "简体中文"),
                    ("zh-Hant", "繁體中文"),
                    ("en", "English"),
                ],
            )
            .help("保存为资料偏好。示例界面保持简体中文。"),
            Field::switch("news", "接收简报", false).help("仅演示保存偏好，不发送任何消息。"),
        ],
    );
    let account = section(
        "账户",
        [
            Field::text("source", "存储范围", "本地", 12)
                .read_only()
                .help("资料仅保留在当前设备上。"),
            Field::button("sync", "云端同步")
                .disabled()
                .help("此离线示例不提供同步。"),
            Field::button("check", "检查用户名")
                .help("对照内置的保留名称列表。输入 guest 可体验失败和重试。"),
        ],
    );
    // A single reading column keeps labels close to their values. The
    // preview stays available from the toolbar, even on a phone.
    let form = stack([identity, preferences, account]);
    let style = Style::default()
        .gap(3, 1)
        .symbols(Symbols {
            section: "",
            ..Symbols::default()
        })
        .heading(Tone::Positive)
        .text_scale(110);
    Composition::form(form).build("profile", "个人资料")
    .expect("valid profile layout")
    .style(style)
    .responsive(|view, page| {
        if view.cols >= 82 && view.rows >= 34 && !view.touch_mode() {
            page.style.density = Density::Comfortable;
            page.style.row_gap = 1;
        }
    })
    .subtitle("离线创建一份个人资料。所有检查在本机完成。")
    .panel("资料摘要", |v| {
        let text = |key: &str| match &v[key] {
            Value::Text(value) if !value.trim().is_empty() => value.as_str(),
            _ => "未填写",
        };
        let opted_in = if v["news"] == Value::Flag(true) {
            "接收"
        } else {
            "不接收"
        };
        format!(
            "显示名称　{}\n用户名　　{}\n语言　　　{}\n简报　　　{}\n\n本地预览，不提交个人资料。",
            text("name"),
            text("alias"),
            text("locale"),
            opted_in
        )
    })
    .artwork(Art {
        frames: &[r"  .------.
 /  o   o \
|    __    |
 \________/"],
    })
    .validate_with(validate)
    .on_button(|_, values| {
        if let Some(message) = validate(values).get("alias") {
            return Response::Message(message.clone());
        }
        let Value::Text(alias) = &values["alias"] else {
            unreachable!()
        };
        let alias = alias.clone();
        let mut reserved = [
            "guest",
            "example",
            "nobody",
            "staff",
            "system",
            "local",
            "offline",
            "support",
            "help",
            "profile",
            "owner",
            "anonymous",
        ]
        .into_iter();
        let mut unavailable = false;
        Response::task("离线检查", move || {
            if let Some(name) = reserved.next() {
                unavailable |= name.eq_ignore_ascii_case(&alias);
                Update::Progress((12 - reserved.len() as u8) * 8)
            } else if unavailable {
                Update::Failed(format!("{alias} 是保留名称。请修改用户名后重试。"))
            } else {
                Update::Done(format!("{alias} 不在本地保留列表中。"))
            }
        })
    })
}
