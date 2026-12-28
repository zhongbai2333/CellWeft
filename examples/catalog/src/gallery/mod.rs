//! Four interactive panels using only public APIs. No platform branches.
mod sky;

use cellweft_core::prelude::*;

const NIGHT: Theme = Theme {
    name: "雾港",
    background: 0x0c1521,
    surface: 0x162737,
    foreground: 0xeaf1ef,
    muted: 0x9fb4c5,
    line: 0x48677c,
    accent: 0x70d5e9,
    positive: 0x99e1b1,
    warning: 0xffc176,
    error: 0xff929e,
};

pub(super) const PALETTES: &[Theme] = &[NIGHT, THEMES[0], THEMES[2], THEMES[3]];

pub fn gallery() -> Session {
    let panes = tab_view(
        "view",
        "视图",
        "home",
        [
            ("home", "观测", home()),
            ("stations", "站点", stations()),
            ("log", "航记", logbook()),
            ("lab", "工坊", workshop()),
        ],
    );
    Session::page("gallery", "潮汐观测站", panes)
        .expect("gallery controls must have stable keys")
        .brand("Tideline")
        .hierarchy(Hierarchy::quiet())
        .with_layout(fluid())
        .themes(PALETTES)
        .style(Style {
            border: Border::Rounded,
            column_gap: 3,
            ..Style::default()
        })
        .responsive(|m, page| {
            // Four eight-cell tabs fit before the automatic side margins.
            if m.touch_mode() && (32..34).contains(&m.cols) {
                page.style.margin = Some(0);
            }
            // On short touch screens the view selector may wrap. Give
            // the two border rows to the light controls before falling
            // back to the compact page header. Never shrink the targets.
            if m.touch_mode() && m.cols < 80 && m.rows < 30 {
                page.style.border = Border::None;
                if m.rows < 25 && m.min_h > 1 {
                    page.layout = fullscreen();
                }
            }
            if m.cols >= 150 {
                page.style.column_gap = 5;
            }
            if (!m.touch_mode() && m.rows >= 38) || (m.cols >= 78 && m.rows >= 48) {
                page.style.row_gap = 1;
                page.style.density = Density::Comfortable;
            }
        })
}

pub(super) fn beam() -> Field {
    Field::slider("power", "光束强度", 76, 0, 100, "%")
}
pub(super) fn signal() -> Field {
    Field::segmented(
        "tint",
        "信号色",
        "amber",
        [("amber", "琥珀"), ("ice", "冰蓝"), ("jade", "青绿")],
    )
}
pub(super) fn power(s: &Session) -> i32 {
    s.form().number("power").unwrap_or(0)
}
pub(super) fn load(s: &Session) -> u8 {
    (power(s) * 4 / 5 + 12) as u8
}
pub(super) fn radius(s: &Session) -> i32 {
    power(s) * 14
}
pub(super) fn tide(tone: Tone) -> Block {
    section(
        "潮位曲线",
        [
            line_chart(
                "水位  /  cm",
                [
                    32, 38, 66, 126, 148, 145, 112, 86, 84, 93, 124, 180, 196, 171, 127, 92, 84, 96,
                ],
                ChartHeight::fit(4, 14).reserve(3),
                tone,
            ),
            grid(
                2,
                12,
                [
                    paragraph("06:00 低潮").tone(Tone::Muted),
                    paragraph("14:20 高潮").tone(Tone::Warning).bold(),
                ],
            ),
        ],
    )
}
fn home() -> Block {
    // Keep instructions with their target even when the two panes stack.
    let lamp = flow(
        0,
        blocks![
            frame(sky::beacon()).padding(1, 0),
            live_text(|s| {
                let verb = if s.form().flag("sweep") == Some(true) {
                    "暂停"
                } else {
                    "恢复"
                };
                note(format!("点按灯塔或按回车{verb}扫光。"))
            }),
        ],
    );
    let panel = Section::new(
        "灯塔控制",
        blocks![
            beam(),
            signal(),
            flow(
                0,
                blocks![
                    progress_with("蓄电池负载", load)
                        .tone(Tone::Muted)
                        .animate(Tween::new(360).ease(Ease::InOut)),
                    animated_number("照明半径  /  m", radius, Tween::new(380)),
                ]
            ),
        ],
    )
    .style(TextStyle {
        marker: "##",
        bold: true,
        ..TextStyle::default()
    });
    let view = Composition::monitor(lamp, panel)
        .minimums(36, 34)
        .into_block();
    let chart = tide(Tone::Muted);
    let weather = section(
        "气象浮标",
        [table(
            "buoy",
            "浮标数据",
            "north",
            ["地点", "风速", "水温"],
            [
                Row::new("north", ["北堤", "4 m/s", "16°C"]),
                Row::new("estuary", ["河口", "2 m/s", "18°C"]),
                Row::new("bay", ["月湾", "7 m/s", "15°C"]),
            ],
        )
        .transient()],
    );
    stack(blocks![
        view,
        split(chart, weather).ratio(3, 2).minimums(36, 34),
    ])
}

fn stations() -> Block {
    let coast = tree(
        "coast",
        "沿岸观测网",
        "cape",
        [
            Branch::new("near", "近岸").children([
                Branch::new("cape", "雾角灯塔"),
                Branch::new("pier", "西栈桥"),
                Branch::new("beach", "白沙滩"),
            ]),
            Branch::new("sea", "外海")
                .children([Branch::new("east", "东岛"), Branch::new("shoal", "青石礁")]),
        ],
    )
    .rows(7)
    .transient();
    let signals = list(
        "signal",
        "信号类型",
        "light",
        [
            ("light", "灯光"),
            ("sound", "雾笛"),
            ("code", "电码"),
            ("flag", "旗语"),
            ("wave", "无线电"),
            ("bell", "航标铃"),
        ],
    )
    .rows(4)
    .transient();
    let readings = virtual_list("record", "历史读数", 1, 1_000_000, |i| {
        let n = (i as u64 * 29 + 17) % 100;
        format!("No.{:07}     {:>3} cm", i + 1, 70 + n)
    })
    .rows(7)
    .transient()
    .help("再次选择当前行可以直接输入行号。");
    stack(blocks![
        Composition::browse(
            coast,
            section(
                "站点详情",
                blocks![
                    live_text(|s| {
                        let name = |key| {
                            s.form()
                                .get(key)
                                .map(|field| field.control.formatted())
                                .unwrap_or_default()
                        };
                        lead(format!("{}  /  {}", name("coast"), name("signal")))
                    }),
                    dashboard(31, [signals, readings]),
                ]
            ),
        )
        .minimums(26, 34)
        .into_block(),
        note("点按分支展开或折叠。历史读数按页生成，可直接跳到第 1000000 行。"),
        accordion(
            "filters",
            "筛选条件",
            false,
            checklist(
                "显示",
                [("online", "在线站点", true), ("offline", "离线站点", false)],
            ),
        ),
    ])
}

fn logbook() -> Block {
    let editor = section(
        "航海日志",
        blocks![
            Field::searchable(
                "location",
                "记录地点",
                "harbor",
                [
                    ("harbor", "雾角港"),
                    ("moon", "月湾"),
                    ("rock", "青石礁"),
                    ("beach", "白沙滩"),
                    ("east", "东岛"),
                    ("west", "西栈桥"),
                    ("tower", "雾角灯塔"),
                ],
            )
            .help("按名称筛选站点。"),
            Field::multiline(
                "notes",
                "正文",
                "风从北面来。\n灯亮时，最后一艘帆船回到了港里。",
                1000,
            )
            .help("保留空行和缩进，确认后可撤销。"),
            radio(
                "weather",
                "天气",
                "clear",
                [("clear", "晴朗"), ("fog", "有雾"), ("rain", "小雨")],
            ),
        ],
    );
    let preview = section(
        "誊写预览",
        [
            badge("本地草稿", Tone::Positive),
            caption(Tone::Foreground, |s| {
                s.form().text("notes").unwrap_or_default().into()
            }),
            tooltip("notes", "编辑期间可取消，保存只写入本应用。"),
        ],
    );
    Composition::editor(editor, preview).into_block()
}

fn workshop() -> Block {
    let ship = sprite(
        [
            r"   |\       ",
            r"    |\      ",
            r"     |\     ",
            r"      |\    ",
        ]
        .into_iter()
        .enumerate()
        .map(|(i, s)| format!("{s}\n{}\\___/", " ".repeat(i + 1))),
    )
    .playback(Playback::PingPong)
    .interval(180)
    .durations([540, 180, 180, 540])
    .play_when("play", Value::Flag(true));
    let artwork = section(
        "字符画",
        blocks![
            artwork()
                .wide(banner("TIDE").glyph('#').brush(Tone::Positive).canvas())
                .compact("TIDE")
                .alt("TIDE"),
            artwork()
                .variant(ship)
                .alt("一艘帆船")
                .tint("|", Tone::Warning),
            Field::switch("play", "帆船动画", true),
            spinner("接收信号")
                .frames([".  ", ".. ", "..."])
                .interval(300),
        ],
    );
    let reveal = transition(caption(Tone::Positive, |s| {
        match s.form().number("page") {
            Some(1) => "海上升起一轮月亮。",
            Some(2) => "帆影穿过了灯塔的光。",
            _ => "天亮以前，潮水又会回来。",
        }
        .into()
    }))
    .watch("page")
    .enter(Effect::Typewriter)
    .exit(Effect::Fade)
    .duration(640);
    let timeline = section(
        "翻页动效",
        blocks![
            pagination("page", "页码", 1, 3),
            frame(reveal).padding(1, 1),
            markdown("**切换页码** 试试逐字显示。\n- 关闭动画会直接显示全文。"),
            accordion(
                "show",
                "查看写法",
                false,
                code_block(
                    "transition(content)\n  .watch(\"page\")\n  .enter(Effect::Typewriter)\n  .duration(640)",
                ),
            ),
        ],
    );
    stack(blocks![
        Field::slider("ratio", "左栏占比", 45, 25, 75, "%").help("窗口足够宽时生效。"),
        split(artwork, timeline)
            .ratio_from("ratio")
            .minimums(28, 30),
    ])
}
