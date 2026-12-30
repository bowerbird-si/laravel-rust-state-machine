//! Replay the pinned PHP scenarios and the extended differential corpus.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use laravel_rust_state_machine::*;
use serde_json::{Value as Json, json};
use std::io::{BufRead, BufReader};
use std::sync::{Arc as Shared, Mutex};
fn array(j: &Json) -> &[Json] {
    j.as_array().unwrap()
}
fn text(j: &Json) -> String {
    j.as_str().unwrap().into()
}
fn strings(j: &Json) -> Vec<String> {
    array(j).iter().map(text).collect()
}
fn meta(j: &Json) -> Metadata {
    array(j).iter().map(|p| (text(&p[0]), text(&p[1]))).collect()
}
fn arcs(j: &Json) -> Vec<Arc> {
    array(j)
        .iter()
        .map(|a| Arc::new(text(&a["place"]), a["weight"].as_i64().unwrap()).unwrap())
        .collect()
}
fn run(c: &Json, seed: usize) {
    let d = Definition {
        places: strings(&c["places"]),
        initial: strings(&c["initial"]),
        meta: meta(&c["wm"]),
        place_meta: c["pm"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(p, v)| (p.clone(), meta(v)))
            .collect(),
        transitions: array(&c["spec"])
            .iter()
            .map(|t| Transition {
                name: text(&t["name"]),
                from: arcs(&t["from"]),
                to: arcs(&t["to"]),
                meta: meta(&t["meta"]),
            })
            .collect(),
    };
    for i in 0..3 {
        assert_eq!(
            d.validate("net", i > 0, i == 2)
                .err()
                .map(|e| e.message)
                .unwrap_or_default(),
            c["validation"][i],
            "validation {seed}"
        )
    }
    let log = Shared::new(Mutex::new(Vec::new()));
    let deny = Shared::new(Mutex::new(String::new()));
    let records = log.clone();
    let blocked = deny.clone();
    let mut w = Workflow::new("net", d).unwrap().listen(move |name, e| {
        let tr = e.transition.map(|t| t.name.as_str());
        if name == "workflow.guard" && tr == Some(blocked.lock().unwrap().as_str()) {
            e.set_blocked(true, Some("denied"))
        }
        if name == "workflow.transition" {
            e.context.insert("via".into(), Value::Text("listener".into()));
        }
        let ctx: serde_json::Map<String, Json> = e
            .context
            .iter()
            .map(|(k, v)| {
                (
                    k.clone(),
                    match v {
                        Value::Bool(b) => json!(b),
                        Value::Int(i) => json!(i),
                        Value::Text(s) => json!(s),
                        _ => Json::Null,
                    },
                )
            })
            .collect();
        records
            .lock()
            .unwrap()
            .push(json!([name, tr, e.marking.places(), ctx]));
        Ok(())
    });
    if !c["events"].is_null() {
        w = w.events(strings(&c["events"])).unwrap()
    }
    let mut s: Box<dyn Store> = if c["single"] == true {
        Box::<State>::default()
    } else {
        Box::<Marking>::default()
    };
    let mut m = Marking::default();
    for step in array(&c["steps"]) {
        *deny.lock().unwrap() = text(&step["deny"]);
        let ctx = step["ctx"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| {
                (
                    k.clone(),
                    if let Some(b) = v.as_bool() {
                        Value::Bool(b)
                    } else {
                        Value::Int(v.as_i64().unwrap())
                    },
                )
            })
            .collect();
        let err = w.apply(&mut *s, &text(&step["name"]), ctx).err();
        assert_eq!(
            err.as_ref().map(|e| e.message.as_str()).unwrap_or_default(),
            step["error"],
            "error {seed}"
        );
        let codes: Vec<_> = err
            .iter()
            .flat_map(|e| e.blockers.iter().map(|b| &b.code))
            .collect();
        assert_eq!(json!(codes), step["codes"]);
        let enabled: Vec<_> = w
            .get_enabled_transitions(&mut *s)
            .unwrap()
            .iter()
            .map(|t| t.name.clone())
            .collect();
        assert_eq!(json!(enabled), step["enabled"]);
        m = w.get_marking(&mut *s, &Context::new()).unwrap();
        assert_eq!(json!(m.places()), step["marking"]);
        assert_eq!(
            json!(std::mem::take(&mut *log.lock().unwrap())),
            step["log"],
            "events {seed}"
        );
    }
    for (i, f) in [
        "graphviz",
        "stategraph",
        "mermaid",
        "mermaid",
        "plantuml",
        "plantuml",
    ]
    .iter()
    .enumerate()
    {
        if i < 2 && !cfg!(feature = "graphviz") {
            continue;
        }
        let o = DumpOptions {
            machine: i % 2 == 1,
            direction: text(&c["direction"]),
            label: "Flow".into(),
            title: "Demo".into(),
            with_metadata: true,
            ..Default::default()
        };
        assert_eq!(
            w.definition().dump(f, &m, &o).unwrap(),
            c["dumps"][i],
            "{seed} {f}"
        )
    }
}
#[test]
fn php_scenarios() {
    if let Ok(path) = std::env::var("NETS") {
        let mut count = 0;
        for line in BufReader::new(std::fs::File::open(path).unwrap()).lines() {
            count += 1;
            run(&serde_json::from_str(&line.unwrap()).unwrap(), count)
        }
        assert!(count >= 2000);
        return;
    }
    let j: Json = serde_json::from_str(include_str!("../../../conformance/fixtures/nets.json")).unwrap();
    assert!(!array(&j["cases"]).is_empty());
    for (i, c) in array(&j["cases"]).iter().enumerate() {
        run(&c["out"], i + 1)
    }
}
