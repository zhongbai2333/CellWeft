use cellweft_mobile::{cellweft_exchange, cellweft_free};
use serde_json::{Value, json};
use std::ffi::{CStr, CString};

fn raw(text: &str) -> Value {
    let request = CString::new(text).unwrap();
    // SAFETY: the input is valid until the end of the call. Copy before returning ownership.
    unsafe {
        let out = cellweft_exchange(request.as_ptr());
        assert!(!out.is_null());
        let bytes = CStr::from_ptr(out).to_bytes().to_vec();
        cellweft_free(out);
        serde_json::from_slice(&bytes).unwrap()
    }
}
fn request(mut data: Value) -> Value {
    data["api"] = json!(1);
    raw(&data.to_string())
}
fn send(handle: &Value, intent: Value) -> Value {
    request(json!({"op":"send","handle":handle,"intent":intent}))
}
fn set(id: &str, value: Value) -> Value {
    json!({"op":"field","id":id,"action":{"type":"set","value":value}})
}

#[test]
fn saved_mobile_document_matches_other_hosts_and_reopens() {
    let expected: Value =
        serde_json::from_str(include_str!("../../../tests/reading.json")).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("工作区 🌊");
    let open = || request(json!({"op":"open","app":"settings","directory":folder}));
    let handle = open()["handle"].clone();
    assert!(handle.is_number());
    for (key, value) in [
        ("indent", json!(3)),
        ("bold", json!(false)),
        ("size", json!(19)),
        ("font", json!("kai")),
        ("name", json!("银河，e\u{301}👩‍👩‍👧‍👦")),
    ] {
        assert_eq!(send(&handle, set(key, value))["effect"], "updated");
    }
    let saved = send(&handle, json!({"op":"save"}));
    assert_eq!(saved["effect"], "updated");
    assert_eq!(saved["screen"]["dirty"], false);
    request(json!({"op":"close","handle":handle}));
    let bytes = std::fs::read(folder.join("settings.json")).unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&bytes).unwrap(), expected);
    let next = open();
    assert_eq!(
        next["screen"]["form"]["nodes"][5]["display"],
        expected["fields"]["name"]
    );
    request(json!({"op":"close","handle":next["handle"]}));
}

#[test]
fn c_abi_sessions_preserve_composition_history_and_modal_scope() {
    let new = || request(json!({"op":"open","app":"studio"}));
    let a = new();
    let b = new();
    let h = &a["handle"];
    assert_ne!(h, &b["handle"]);
    assert_eq!(a["screen"]["layout"]["children"][0]["columns"], 2);
    let msg = send(h, set("name", json!("春风 e\u{301} 👩‍👩‍👧‍👦")));
    assert_eq!(
        msg["screen"]["form"]["nodes"][6]["display"],
        "春风 e\u{301} 👩‍👩‍👧‍👦"
    );
    assert_eq!(
        send(&b["handle"], json!({"op":"save"}))["screen"]["dirty"],
        false
    );
    assert_eq!(send(h, set("size", json!(99)))["effect"], "rejected");
    assert_eq!(
        send(
            h,
            json!({"op":"field","id":"indent","action":{"type":"activate"}})
        )["effect"],
        "edit"
    );
    assert_eq!(
        send(h, json!({"op":"discard"}))["screen"]["dialog"]["kind"],
        "discard"
    );
    assert_eq!(send(h, json!({"op":"save"}))["effect"], "rejected");
    let msg = send(h, json!({"op":"back"}));
    assert_eq!(msg["screen"]["dirty"], true);
    assert_eq!(send(h, json!({"op":"undo"}))["screen"]["dirty"], false);
    for id in [h, &b["handle"]] {
        assert_eq!(
            request(json!({"op":"close","handle":id}))["effect"],
            "closed"
        );
        assert!(request(json!({"op":"read","handle":id}))["error"].is_string());
    }
}

#[test]
fn refuses_wrong_thread_invalid_input_and_unknown_app() {
    for bad in [
        "{",
        "null",
        r#"{"api":0,"op":"open","app":"studio"}"#,
        r#"{"api":1,"op":"open","app":"other"}"#,
    ] {
        assert!(raw(bad)["error"].is_string());
    }
    let a = request(json!({"op":"open","app":"profile"}));
    let handle = a["handle"].as_u64().unwrap();
    let r = std::thread::spawn(move || request(json!({"op":"read","handle":handle})))
        .join()
        .unwrap();
    assert!(r["error"].is_string());
    assert_eq!(
        request(json!({"op":"read","handle":handle}))["screen"]["id"],
        "profile"
    );
    assert_eq!(
        request(json!({"op":"close","handle":handle}))["effect"],
        "closed"
    );
}

#[test]
fn validation_and_stale_work_use_the_same_session() {
    let open = request(json!({"op":"open","app":"studio"}));
    let h = &open["handle"];
    send(h, set("title_size", json!(16)));
    let failed = send(h, json!({"op":"save"}));
    assert_eq!(failed["screen"]["form"]["focus"], "title_size");
    assert!(failed["screen"]["errors"]["title_size"].is_string());
    let job = send(
        h,
        json!({"op":"field","id":"check","action":{"type":"activate"}}),
    );
    let ticket = &job["screen"]["task"]["ticket"];
    assert!(ticket.is_number());
    send(h, set("title_size", json!(26)));
    let expired = request(json!({"op":"tick","handle":h,"ticket":ticket}));
    assert_eq!(expired["effect"], "rejected");
    assert_eq!(expired["screen"]["can_retry"], true);
    let next = send(h, json!({"op":"retry"}));
    let t = &next["screen"]["task"]["ticket"];
    for _ in 0..16 {
        request(json!({"op":"tick","handle":h,"ticket":t}));
    }
    let done = request(json!({"op":"tick","handle":h,"ticket":t}));
    assert!(
        done["screen"]["notice"]["text"]
            .as_str()
            .unwrap()
            .contains("检查通过")
    );
    request(json!({"op":"close","handle":h}));
}

fn frame(h: &Value, cols: u16, event: Value) -> Value {
    request(json!({
        "op":"frame","handle":h,"metrics":{"cols":cols,"rows":32,"min_w":6,"min_h":2},
        "event":event
    }))
}

fn hit(page: &Value, id: &str, text: Option<&str>) -> Value {
    json!({"version":page["scene"]["version"],"id":id,"text":text})
}

fn node<'a>(page: &'a Value, id: &str) -> &'a Value {
    page["scene"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == id)
        .unwrap()
}

#[test]
fn frames_hold_one_scope_and_reject_stale_and_resized_touches() {
    let h = &request(json!({"op":"open","app":"studio"}))["handle"];
    let start = frame(h, 42, Value::Null);
    assert_eq!(start["scene"]["scope"], "main");
    assert_eq!(node(&start, "field:bold")["checked"], true);
    assert_eq!(node(&start, "field:indent")["value"], "2 em");
    assert!(start["screen"].is_null());
    assert!(start["scene"]["ink"].as_array().unwrap().len() > 20);
    for target in start["scene"]["nodes"].as_array().unwrap() {
        assert!(target.get("intent").is_none());
    }
    let press = hit(&start, "inc:indent", None);
    let wide = frame(h, 116, press.clone());
    assert_eq!(wide["effect"], "rejected");
    assert_eq!(node(&wide, "field:indent")["value"], "2 em");
    assert_eq!(frame(h, 116, press)["effect"], "rejected");
    let editor = frame(h, 116, hit(&wide, "field:size", None));
    assert_eq!(editor["effect"], "edit");
    assert_eq!(node(&editor, "edit")["role"], "number");
    assert!(
        editor["scene"]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|n| n["id"] != "save")
    );
    let bad = frame(h, 116, hit(&editor, "commit", Some("999")));
    assert_eq!(bad["effect"], "rejected");
    assert_eq!(node(&bad, "edit")["invalid"], true);
    let portrait = frame(h, 27, Value::Null);
    let saved = frame(h, 27, hit(&portrait, "commit", Some("22")));
    assert_eq!(node(&saved, "field:size")["value"], "22 px");
    let editor = frame(h, 27, hit(&saved, "field:name", None));
    let title = "初夏 e\u{301} 🌅";
    let main = frame(h, 27, hit(&editor, "key:enter", Some(title)));
    assert_eq!(node(&main, "field:name")["value"], title);
    request(json!({"op":"close","handle":h}));
}

#[test]
fn frame_ticks_do_not_steal_input_or_double_apply_an_action() {
    let h = &request(json!({"op":"open","app":"studio"}))["handle"];
    let metrics = json!({"cols":42,"rows":32,"min_w":6,"min_h":2});
    let first = frame(h, 42, Value::Null);
    let running = frame(h, 42, hit(&first, "field:check", None));
    let ticket = &running["scene"]["task"]["ticket"];
    assert!(ticket.is_number());
    let cancel = hit(&running, "stop", None);
    let bad =
        request(json!({"op":"frame","handle":h,"metrics":metrics,"ticket":ticket,"event":cancel}));
    assert!(bad["error"].is_string());
    let tick = request(json!({"op":"frame","handle":h,"metrics":metrics,"ticket":ticket}));
    assert_eq!(running["scene"]["version"], tick["scene"]["version"]);
    let stopped = frame(h, 42, cancel);
    assert!(stopped["scene"]["task"].is_null());
    assert_eq!(stopped["effect"], "updated");
    let inc = hit(&stopped, "inc:indent", None);
    assert_eq!(frame(h, 42, inc.clone())["effect"], "updated");
    let repeated = frame(h, 42, inc);
    assert_eq!(repeated["effect"], "rejected");
    assert_eq!(node(&repeated, "field:indent")["value"], "3 em");
    request(json!({"op":"close","handle":h}));
}

#[test]
fn wide_tablets_keep_full_coordinates_and_live_content_over_the_abi() {
    let opened = request(json!({"op":"open","app":"studio"}));
    assert_eq!(opened["screen"]["page_layout"]["kind"], "workspace");
    assert_eq!(opened["screen"]["style"]["text_scale"], 100);
    let h = &opened["handle"];
    let wide = frame(h, 265, Value::Null);
    assert_eq!(wide["scene"]["cols"], 265);
    assert!(node(&wide, "preview:open")["x"].as_u64().unwrap() > 230);
    let selected = frame(h, 265, hit(&wide, "nav:title_size", None));
    assert_eq!(selected["effect"], "updated");
    assert_eq!(selected["scene"]["focus"], "field:title_size");
    let edited = frame(h, 265, hit(&selected, "inc:size", None));
    assert!(
        node(&edited, "preview:body")["label"]
            .as_str()
            .unwrap()
            .contains("19 px")
    );
    let narrow = frame(h, 40, hit(&edited, "preview:open", None));
    assert_eq!(narrow["effect"], "rejected");
    assert!(narrow["scene"]["panes"]["preview"].is_null());
    assert_eq!(node(&narrow, "field:size")["value"], "19 px");
    let modal = frame(h, 40, hit(&narrow, "preview", None));
    assert!(
        node(&modal, "description")["label"]
            .as_str()
            .unwrap()
            .contains("19 px")
    );
    request(json!({"op":"close","handle":h}));
}

#[test]
fn visual_refresh_does_not_resend_the_ui_or_accept_stale_frames() {
    let opened = request(json!({"op":"open","app":"gallery"}));
    let h = &opened["handle"];
    let size = json!({"cols":44,"rows":32,"min_w":6,"min_h":2});
    let render = |ms: u64, reduced: bool, event: Value| {
        request(json!({
            "op":"frame","handle":h,"metrics":size,"now_ms":ms,"reduced":reduced,"event":event
        }))
    };
    let initial = render(100, false, Value::Null);
    let v = &initial["scene"]["version"];
    assert!(v.is_number());
    assert_eq!(initial["scene"]["next_ms"], 120);
    let refresh = |ms: u64| {
        request(json!({"op":"animate","handle":h,"metrics":size,
        "version":v, "now_ms":ms}))
    };
    let idle = refresh(210);
    assert_eq!(idle["damage"]["layers"], json!([]));
    assert_eq!(idle["damage"]["next_ms"], 10);
    let patch = refresh(220);
    assert_eq!(patch["damage"]["version"], *v);
    assert_eq!(patch["damage"]["layers"].as_array().unwrap().len(), 1);
    assert!(patch.get("scene").is_none() && patch.get("screen").is_none());
    assert!(patch.to_string().len() * 4 < initial.to_string().len());
    let off = render(230, false, hit(&initial, "field:sweep", None));
    assert_eq!(node(&off, "field:sweep")["checked"], false);
    assert!(off["scene"]["next_ms"].is_null());
    assert!(refresh(250)["damage"].is_null());
    let reduced = render(300, true, hit(&off, "field:sweep", None));
    assert!(reduced["scene"]["next_ms"].is_null());
    let main = render(350, false, hit(&reduced, "widget:view:log", None));
    assert!(main["scene"]["next_ms"].is_null());
    assert!(!main["scene"]["dirty"].as_bool().unwrap());
    let editor = render(400, false, hit(&main, "field:notes", None));
    assert_eq!(node(&editor, "edit")["role"], "textarea");
    let text = "港口 🌙\n\n  第二行";
    let saved = render(
        500,
        false,
        json!({"version":editor["scene"]["version"],"id":"commit","text":text}),
    );
    assert_eq!(saved["scene"]["scope"], "main");
    assert!(saved["scene"]["dirty"].as_bool().unwrap());
    assert_eq!(
        render(510, false, hit(&saved, "field:notes", None))["scene"]["scope"],
        "edit"
    );
    let reopened = render(520, false, Value::Null);
    assert_eq!(node(&reopened, "edit")["value"], text);
    request(json!({"op":"close","handle":h}));
}

#[test]
fn heading_levels_and_readings_survive_reflow_across_the_mobile_abi() {
    for name in ["monitor", "adjust"] {
        let h = &request(json!({"op":"open","app":name}))["handle"];
        let mut previous = None;
        for cols in [36, 188, 18, 76, 36] {
            let view = frame(h, cols, Value::Null);
            let nodes = view["scene"]["nodes"].as_array().unwrap();
            let headings: Vec<_> = nodes
                .iter()
                .filter(|n| n["role"] == "heading")
                .map(|n| (n["id"].clone(), n["label"].clone(), n["level"].clone()))
                .collect();
            assert_eq!(headings[0].2, 1);
            if name == "monitor" {
                assert_eq!(node(&view, "section:1")["label"], "信号设置");
                assert_eq!(node(&view, "section:1")["level"], 3);
            }
            if let Some(old) = &previous {
                assert_eq!(&headings, old);
            }
            previous = Some(headings);
            assert_eq!(view["scene"]["focus"], "field:power");
            assert_eq!(
                nodes.iter().position(|n| n["role"] == "read").unwrap()
                    < nodes.iter().position(|n| n["id"] == "inc:power").unwrap(),
                name == "monitor"
            );
            assert!(
                nodes
                    .iter()
                    .all(|n| n["role"] == "heading" || n.get("level").is_none())
            );
        }
        let view = frame(h, 36, Value::Null);
        let updated = frame(h, 36, hit(&view, "inc:power", None));
        assert_eq!(node(&updated, "field:power")["value"], "77 %");
        request(json!({"op":"close","handle":h}));
    }
}

#[test]
fn mobile_overlay_lifecycle_uses_independent_clocks_and_the_current_route_only() {
    let h = &request(json!({"op":"open","app":"layers"}))["handle"];
    let timed = |now: u64, event: Value| {
        request(json!({
            "op":"frame","handle":h,"metrics":{"cols":40,"rows":31,"min_w":6,"min_h":2},
            "now_ms":now,"reduced":true,"scroll_row":0,"event":event
        }))
    };
    let intro = timed(40, Value::Null);
    assert_eq!(intro["scene"]["scope"], "splash");
    assert!(intro["scene"]["next_ms"].is_null());
    assert!(node(&intro, "back")["h"].as_u64().unwrap() >= 2);
    let main = timed(50, hit(&intro, "back", None));
    assert!(main["scene"]["task"]["ticket"].is_number());
    let panel = timed(60, hit(&main, "field:review", None));
    assert_eq!(panel["scene"]["overlay"]["placement"], "bottom");
    assert_eq!(panel["scene"]["scope"], "popup");
    assert!(
        panel["scene"]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|n| !n["id"].as_str().unwrap().starts_with("field:"))
    );
    assert_eq!(
        timed(70, hit(&main, "field:ping", None))["effect"],
        "rejected"
    );
    let bar = timed(80, hit(&panel, "pick:0", None));
    assert_eq!(bar["scene"]["focus"], "field:review");
    assert_eq!(bar["scene"]["flash"]["remaining_ms"], 3000);
    assert_eq!(bar["scene"]["notice"]["text"], "交接单已确认");
    assert_eq!(
        timed(2900, Value::Null)["scene"]["flash"]["remaining_ms"],
        180
    );
    assert!(timed(3080, Value::Null)["scene"]["flash"].is_null());
    request(json!({"op":"close","handle":h}));
}

#[test]
fn mobile_navigation_sends_the_old_viewport_once_then_only_samples_alpha() {
    let h = &request(json!({"op":"open","app":"flow"}))["handle"];
    let m = json!({"cols":39,"rows":24,"min_w":6,"min_h":2});
    let timed = |now: u64, event: Value, reduced: bool| {
        request(json!({
            "op":"frame","handle":h,"metrics":m,"now_ms":now,"reduced":reduced,
            "scroll_row":0,"event":event
        }))
    };
    let home = timed(100, Value::Null, false);
    assert!(home.get("fade").is_none());
    let page = timed(120, hit(&home, "field:open", None), false);
    assert_eq!(page["scene"]["page"], "report");
    assert_eq!(page["scene"]["focus"], "field:advanced");
    assert_eq!(page["scene"]["next_ms"], 17);
    assert_eq!(page["fade"]["frame"]["outgoing"], true);
    assert!(
        page["fade"]["ink"]
            .as_array()
            .unwrap()
            .iter()
            .all(|run| { run["y"].as_u64().unwrap() + run["h"].as_u64().unwrap() <= 24 })
    );
    assert!(!page["fade"]["ink"].as_array().unwrap().is_empty());
    assert!(page["fade"].get("nodes").is_none());
    assert!(page["scene"].get("fade").is_none());
    let tick = |ms: u64| {
        request(json!({
            "op":"animate","handle":h,"metrics":m,"now_ms":ms,"version":page["scene"]["version"]
        }))
    };
    let quarter = tick(188);
    assert_eq!(quarter["damage"]["fade"]["progress"], 0.125);
    assert!((quarter["damage"]["fade"]["shade"].as_f64().unwrap() - 0.225).abs() < 1e-6);
    let middle = tick(256);
    assert_eq!(middle["damage"]["fade"]["outgoing"], false);
    assert!(middle["damage"]["fade"]["shade"].as_f64().unwrap() >= 0.89);
    assert!(middle["damage"]["fade"].get("ink").is_none());
    assert_eq!(middle["damage"]["layers"], json!([]));
    assert!(middle.to_string().len() < 240);
    let returning = tick(324);
    assert_eq!(returning["damage"]["fade"]["progress"], 0.875);
    assert_eq!(
        returning["damage"]["fade"]["shade"],
        quarter["damage"]["fade"]["shade"]
    );
    let end = tick(392);
    assert!(end["damage"].get("fade").is_none());
    assert!(end["damage"]["next_ms"].is_null());
    let back = timed(400, hit(&page, "back", None), true);
    assert_eq!(back["scene"]["page"], "dock");
    assert!(back.get("fade").is_none());
    assert!(back["scene"].get("transition").is_none());
    request(json!({"op":"close","handle":h}));
}

#[test]
fn mobile_popup_uses_a_fixed_cutout_and_a_live_foreground() {
    let h = &request(json!({"op":"open","app":"layers"}))["handle"];
    let frame = |now: u64, event: Value| {
        request(json!({
            "op":"frame","handle":h,"metrics":{"cols":40,"rows":31,"min_w":6,"min_h":2},
            "now_ms":now,"event":event
        }))
    };
    let intro = frame(20, Value::Null);
    let home = frame(30, hit(&intro, "back", None));
    assert!(home.get("fade").is_none());
    let menu = frame(40, hit(&home, "field:review", None));
    assert_eq!(menu["scene"]["transition"]["kind"], "open");
    assert_eq!(menu["fade"]["frame"]["outgoing"], false);
    let cut = &menu["fade"]["panel"];
    for key in ["x", "y", "w", "h"] {
        assert_eq!(cut[key], menu["scene"]["overlay"][key]);
    }
    let back = frame(60, hit(&menu, "back", None));
    assert_eq!(back["scene"]["focus"], "field:review");
    assert_eq!(back["scene"]["transition"]["kind"], "close");
    assert_eq!(back["fade"]["panel"], *cut);
    assert!(frame(145, Value::Null).get("fade").is_none());
    request(json!({"op":"close","handle":h}));
}
