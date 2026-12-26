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
