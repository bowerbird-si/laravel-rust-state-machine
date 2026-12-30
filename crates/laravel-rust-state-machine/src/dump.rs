use super::{Definition, Error, Marking, Metadata, Result};
use std::collections::{BTreeMap, HashMap, HashSet};
/// Options for Symfony's diagram formats.
#[derive(Default, Clone)]
pub struct DumpOptions {
    /// Direct place-to-place arrows.
    pub machine: bool,
    /// Mermaid direction, default LR.
    pub direction: String,
    /// Graphviz label.
    pub label: String,
    /// Include Graphviz metadata.
    pub with_metadata: bool,
    /// PlantUML title.
    pub title: String,
    /// Additional PlantUML name.
    pub name: String,
    /// Graphviz graph attributes.
    pub graph: Metadata,
    /// Graphviz node attributes.
    pub node: Metadata,
    /// Graphviz edge attributes.
    pub edge: Metadata,
    /// PlantUML scalar skin parameters.
    pub skin: Metadata,
    /// PlantUML grouped skin parameters.
    pub groups: BTreeMap<String, Metadata>,
    /// Graphviz listener descriptions per transition index.
    pub listeners: BTreeMap<usize, Vec<String>>,
}
fn get<'a>(m: &'a Metadata, k: &str) -> Option<&'a str> {
    m.iter().find(|p| p.0 == k).map(|p| p.1.as_str())
}
fn pairs(p: &[(&str, &str)]) -> Metadata {
    p.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}
fn merge(mut m: Metadata, extra: &Metadata) -> Metadata {
    let mut pos: HashMap<_, _> = m.iter().enumerate().map(|(i, p)| (p.0.clone(), i)).collect();
    for (k, v) in extra {
        if let Some(&i) = pos.get(k) {
            m[i].1.clone_from(v)
        } else {
            pos.insert(k.clone(), m.len());
            m.push((k.clone(), v.clone()))
        }
    }
    m
}
fn mer(v: &str) -> String {
    format!("\"{}\"", v.replace('#', "#35;").replace('"', "#quot;"))
}
fn uml(v: &str) -> String {
    format!("\"{}\"", v.replace('"', ""))
}
impl Definition {
    /// Render graphviz, stategraph, mermaid or plantuml source.
    pub fn dump(&self, format: &str, m: &Marking, o: &DumpOptions) -> Result<String> {
        let d = self.clone().build()?;
        match format {
            "mermaid" => d.mermaid(m, o),
            "plantuml" => Ok(d.plant(m, o)),
            #[cfg(feature = "graphviz")]
            "graphviz" | "stategraph" => Ok(d.dot(m, o, format == "stategraph")),
            _ => Err(Error::new(format!("unknown or disabled diagram format {format}"))),
        }
    }
    fn mermaid(&self, m: &Marking, o: &DumpOptions) -> Result<String> {
        let direction = if o.direction.is_empty() {
            "LR"
        } else {
            &o.direction
        };
        if !matches!(direction, "TB" | "TD" | "BT" | "RL" | "LR") {
            return Err(Error::new(format!(
                "Direction \"{direction}\" is not valid, valid directions are: \"TB, TD, BT, RL, LR\"."
            )));
        }
        let mut out = vec![format!("graph {direction}")];
        let mut ids = HashMap::new();
        let empty = vec![];
        let style = |out: &mut Vec<String>, id: &str, meta: &Metadata, marked: bool| {
            let mut styles = vec![];
            if let Some(bg) = get(meta, "bg_color") {
                styles.push(format!("fill:{bg}"))
            }
            if marked {
                styles.push("stroke-width:4px".into())
            }
            if !styles.is_empty() {
                out.push(format!("style {id} {}", styles.join(",")))
            }
        };
        for (i, p) in self.places.iter().enumerate() {
            let id = format!("place{i}");
            let meta = self.place_meta.get(p).unwrap_or(&empty);
            let mut s = get(meta, "label").unwrap_or(p).to_string();
            let n = m.count(p);
            if n > 1 {
                s.push_str(&format!(" ({n})"))
            }
            let s = mer(&s);
            out.push(if self.initial.contains(p) {
                format!("{id}([{s}])")
            } else {
                format!("{id}(({s}))")
            });
            style(&mut out, &id, meta, n > 0);
            ids.insert(p, id);
        }
        let mut seen = HashSet::new();
        let mut n = 0;
        for (i, t) in self.transitions.iter().enumerate() {
            if t.from.is_empty() || t.to.is_empty() {
                continue;
            }
            let id = format!("transition{i}");
            let s = mer(get(&t.meta, "label").unwrap_or(&t.name));
            if !o.machine {
                out.push(format!("{id}[{s}]"));
                style(&mut out, &id, &t.meta, false)
            }
            let mut link = |src: &str, dst: &str, weight: i64| {
                let mid = if o.machine {
                    format!("|{}|", s.replace('\n', " "))
                } else if weight > 1 {
                    format!("|{weight}|")
                } else {
                    String::new()
                };
                let line = format!("{src}-->{mid}{dst}");
                if seen.insert(line.clone()) {
                    out.push(line);
                    if let Some(color) = get(&t.meta, "color") {
                        out.push(format!("linkStyle {n} stroke:{color}"))
                    }
                    n += 1;
                }
            };
            for f in &t.from {
                for to in &t.to {
                    if o.machine {
                        link(&ids[&f.place], &ids[&to.place], 1)
                    } else {
                        link(&ids[&f.place], &id, f.weight);
                        link(&id, &ids[&to.place], to.weight)
                    }
                }
            }
        }
        Ok(out.join("\n"))
    }
    fn plant(&self, m: &Marking, o: &DumpOptions) -> String {
        let mut out = vec![String::from("@startuml"), String::from("allow_mixing")];
        for title in [&o.title, &o.name] {
            if !title.is_empty() {
                out.push(format!("title {title}"))
            }
        }
        let empty = vec![];
        let state = merge(
            pairs(&[
                ("BackgroundColor<<initial>>", "#87b741"),
                ("BackgroundColor<<marked>>", "#3887C6"),
                ("BorderColor", "#3887C6"),
                ("BorderColor<<marked>>", "Black"),
                ("FontColor<<marked>>", "White"),
            ]),
            o.groups.get("state").unwrap_or(&empty),
        );
        let colors = self
            .places
            .iter()
            .filter_map(|p| get(self.place_meta.get(p)?, "bg_color"))
            .map(|c| {
                (
                    format!("BackgroundColor<<{}>>", c.trim_start_matches('#')),
                    c.to_string(),
                )
            })
            .collect();
        let state = merge(state, &colors);
        let skin = merge(
            pairs(&[
                ("titleBorderRoundCorner", "15"),
                ("titleBorderThickness", "2"),
                ("state", ""),
                ("agent", ""),
            ]),
            &o.skin,
        );
        for (k, v) in skin {
            let group = match k.as_str() {
                "state" => state.clone(),
                "agent" if o.machine => continue,
                "agent" => merge(
                    pairs(&[("BackgroundColor", "#ffffff"), ("BorderColor", "#3887C6")]),
                    o.groups.get(&k).unwrap_or(&empty),
                ),
                _ => {
                    if let Some(g) = o.groups.get(&k) {
                        g.clone()
                    } else {
                        out.push(format!("skinparam {k} {v}"));
                        continue;
                    }
                }
            };
            out.push(format!("skinparam {k} {{"));
            for (key, value) in group {
                out.push(format!("    {key} {value}"))
            }
            out.push("}".into());
        }
        for p in &self.places {
            let meta = self.place_meta.get(p).unwrap_or(&empty);
            let id = uml(p).replace('\n', " ");
            let mut s = format!("state {id}");
            if self.initial.contains(p) {
                s.push_str(" <<initial>>")
            }
            if m.has(p) {
                s.push_str(" <<marked>>")
            }
            if let Some(c) = get(meta, "bg_color") {
                s.push_str(&format!(" <<{}>>", c.trim_start_matches('#')))
            }
            out.push(s);
            for line in get(meta, "description").unwrap_or_default().split('\n') {
                if !line.is_empty() && line != "0" {
                    out.push(format!("{id} : {line}"))
                }
            }
        }
        if !o.machine {
            for t in &self.transitions {
                out.push(format!("agent {}", uml(&t.name)))
            }
        }
        let mut seen = HashSet::new();
        for t in &self.transitions {
            let id = uml(&t.name);
            let mut s = get(&t.meta, "label").unwrap_or(&id).replace('\n', "\\n");
            if let Some(color) = get(&t.meta, "color") {
                let font = format!("<font color={color}>");
                s = format!("{font}{}</font>", s.replace("\\n", &format!("</font>\\n{font}")))
            }
            let s = uml(&s);
            let arrow = if let Some(c) = get(&t.meta, "arrow_color") {
                let hash = if c.starts_with('#') { "" } else { "#" };
                format!(" -[{hash}{c}]-> ")
            } else {
                " --> ".into()
            };
            let suffix = if id == s { String::new() } else { format!(": {s}") };
            for f in &t.from {
                for to in &t.to {
                    let src = uml(&f.place);
                    let dst = uml(&to.place);
                    if o.machine {
                        out.push(format!("{src}{arrow}{dst}: {s}"));
                        continue;
                    }
                    for line in [
                        format!("{src}{arrow}{id}{suffix}"),
                        format!("{id}{arrow}{dst}{suffix}"),
                    ] {
                        if seen.insert(line.clone()) {
                            out.push(line)
                        }
                    }
                }
            }
        }
        out.push("@enduml".into());
        out.join("\n")
    }
}
#[cfg(feature = "graphviz")]
mod graphviz {
    use super::*;
    use sha1::{Digest, Sha1};
    fn hash(v: &str) -> String {
        Sha1::digest(v.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }
    fn slash(v: &str) -> String {
        v.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\'', "\\'")
            .replace('\0', "\\0")
    }
    fn xml(v: &str) -> String {
        v.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('\'', "&apos;")
            .replace('"', "&quot;")
            .replace('\\', "\\\\")
    }
    fn attrs(m: &Metadata, escape: bool) -> String {
        m.iter()
            .map(|(k, v)| format!(" {k}=\"{}\"", if escape { slash(v) } else { v.clone() }))
            .collect()
    }
    fn label(s: &str, m: &Metadata, workflow: bool, with: bool) -> String {
        if workflow && !with {
            return if s.is_empty() {
                String::new()
            } else {
                format!("\"{}\"", slash(s))
            };
        }
        let mut lines = vec![];
        if !workflow || !s.is_empty() {
            lines.push(format!("<B>{}</B>", xml(s)))
        }
        if with {
            for (k, v) in m {
                if k == "description" || k == "bg_color" || (!workflow && k == "label") {
                    continue;
                }
                lines.push(format!("{}: {}", xml(k), xml(v)))
            }
            if let Some(desc) = get(m, "description") {
                lines.push(format!("<I>{}</I>", xml(desc)))
            }
        }
        if lines.is_empty() {
            String::new()
        } else {
            format!("<{}>", lines.join("<BR/>"))
        }
    }
    impl Definition {
        pub(super) fn dot(&self, m: &Marking, o: &DumpOptions, machine: bool) -> String {
            let graph = merge(pairs(&[("ratio", "compress"), ("rankdir", "LR")]), &o.graph);
            let base = pairs(&[("fontsize", "9"), ("fontname", "Arial"), ("color", "#333333")]);
            let node = merge(
                merge(
                    base.clone(),
                    &pairs(&[("fillcolor", "lightblue"), ("fixedsize", "false"), ("width", "1")]),
                ),
                &o.node,
            );
            let edge = merge(
                merge(base, &pairs(&[("arrowhead", "normal"), ("arrowsize", "0.5")])),
                &o.edge,
            );
            let mut l = label(&o.label, &self.meta, true, o.with_metadata);
            if !l.is_empty() {
                l = format!(" label={l}")
            }
            let mut out = format!(
                "digraph workflow {{\n {}{l}\n  node [{}];\n  edge [{}];\n\n",
                attrs(&graph, false),
                attrs(&node, false).trim_start(),
                attrs(&edge, false).trim_start()
            );
            let mut ids = HashMap::new();
            let empty = vec![];
            for p in &self.places {
                let id = format!("place_{}", hash(p));
                let meta = self.place_meta.get(p).unwrap_or(&empty);
                let mut a = vec![];
                if self.initial.contains(p) {
                    a.push(("style".into(), "filled".into()))
                }
                if m.has(p) {
                    a.extend(pairs(&[("color", "#FF0000"), ("shape", "doublecircle")]))
                }
                if let Some(bg) = get(meta, "bg_color") {
                    a = merge(a, &pairs(&[("style", "filled"), ("fillcolor", bg)]))
                }
                out.push_str(&format!(
                    "  {id} [label={}, shape=circle{}];\n",
                    label(get(meta, "label").unwrap_or(p), meta, false, o.with_metadata),
                    attrs(&a, true)
                ));
                ids.insert(p, id);
            }
            let mut order = vec![];
            let mut groups: HashMap<&String, String> = HashMap::new();
            let mut edges = String::new();
            for (i, t) in self.transitions.iter().enumerate() {
                let name = get(&t.meta, "label").unwrap_or(&t.name);
                if machine {
                    let mut a = vec![];
                    for (k, v) in [("color", "fontcolor"), ("arrow_color", "color")] {
                        if let Some(c) = get(&t.meta, k) {
                            a.push((v.into(), c.into()))
                        }
                    }
                    for f in &t.from {
                        for to in &t.to {
                            if !groups.contains_key(&f.place) {
                                order.push(&f.place)
                            }
                            groups.entry(&f.place).or_default().push_str(&format!(
                                "  {} -> {} [label=\"{}\" style=\"solid\"{}];\n",
                                ids[&f.place],
                                ids[&to.place],
                                slash(name),
                                attrs(&a, true)
                            ))
                        }
                    }
                    continue;
                }
                let id = format!("transition_{}", hash(&i.to_string()));
                let mut a = pairs(&[("shape", "box"), ("regular", "1")]);
                if let Some(bg) = get(&t.meta, "bg_color") {
                    a.extend(pairs(&[("style", "filled"), ("fillcolor", bg)]))
                }
                let mut meta = if o.with_metadata { t.meta.clone() } else { vec![] };
                if let Some(list) = o.listeners.get(&i) {
                    for (j, v) in list.iter().enumerate() {
                        meta.push((format!("Listener #{j}"), v.clone()))
                    }
                }
                out.push_str(&format!(
                    "  {id} [label={},{}];\n",
                    label(name, &meta, false, true),
                    attrs(&a, true)
                ));
                for (side, arcs) in [&t.from, &t.to].into_iter().enumerate() {
                    for a in arcs {
                        let place = &ids[&a.place];
                        let (src, dst) = if side == 0 { (place, &id) } else { (&id, place) };
                        let w = if a.weight > 1 {
                            format!(",label=\"{}\"", a.weight)
                        } else {
                            String::new()
                        };
                        edges.push_str(&format!("  {src} -> {dst} [style=\"solid\"{w}];\n"))
                    }
                }
            }
            for p in order {
                out.push_str(&groups[p])
            }
            out.push_str(&edges);
            out.push_str("}\n");
            out
        }
    }
}
