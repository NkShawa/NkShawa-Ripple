//! Convert the clock-time subset of TTML to the Studio timeline.
use roxmltree::Node;
fn time(raw: &str) -> Option<f64> {
    let s = raw.trim();
    let v = if let Some(ms) = s.strip_suffix("ms") {
        ms.parse::<f64>().ok()? / 1000.
    } else if let Some(s) = s.strip_suffix('s') {
        s.parse().ok()?
    } else {
        let mut fields = s.rsplit(':');
        let sec = fields.next()?.parse::<f64>().ok()?;
        let min = fields.next()?.parse::<u32>().ok()?;
        let h = fields.next().unwrap_or("0").parse::<u32>().ok()?;
        if fields.next().is_some() || sec >= 60. {
            return None;
        }
        h as f64 * 3600. + min as f64 * 60. + sec
    };
    (v.is_finite() && (0.0..86400.).contains(&v)).then_some(v)
}
fn at(n: Node, attr: &str) -> Option<f64> {
    let raw = n.attribute(attr)?;
    let t = time(raw)?;
    if raw.ends_with('s') {
        Some(
            t + n
                .ancestors()
                .skip(1)
                .find(|p| p.has_attribute("begin"))
                .and_then(|p| at(p, "begin"))
                .unwrap_or(0.),
        )
    } else {
        Some(t)
    }
}
fn stamp(t: f64) -> String {
    let ms = (t * 1000.).round() as u64;
    format!("{:02}:{:02}.{:03}", ms / 60000, ms / 1000 % 60, ms % 1000)
}
fn attr<'a>(n: Node<'a, '_>, name: &str) -> Option<&'a str> {
    n.attributes().find(|a| a.name() == name).map(|a| a.value())
}
pub fn convert(input: &str) -> Option<String> {
    if input.len() > 2_000_000 {
        return None;
    }
    let doc = roxmltree::Document::parse_with_options(
        input.trim_start_matches('\u{feff}'),
        roxmltree::ParsingOptions {
            nodes_limit: 65000,
            ..Default::default()
        },
    )
    .ok()?;
    if doc.root_element().tag_name().name() != "tt" {
        return None;
    }
    let mut lines = Vec::new();
    let mut lead = None;
    for p in doc.descendants().filter(|p| p.tag_name().name() == "p") {
        let start = at(p, "begin").or_else(|| p.descendants().find_map(|n| at(n, "begin")))?;
        let end = at(p, "end").or_else(|| p.attribute("dur").and_then(time).map(|d| start + d));
        let agent = attr(p, "agent");
        let second = agent.is_some_and(|id| id != *lead.get_or_insert(id));
        let mut body = String::new();
        let mut last = None;
        for node in p.descendants() {
            if node.tag_name().name() == "br" {
                body.push(' ');
                continue;
            }
            if !node.is_text() {
                continue;
            }
            let line = node.text()?.replace(['\n', '\r', '\t'], " ");
            let span = node
                .ancestors()
                .find(|a| a.tag_name().name() == "span" && a.has_attribute("begin"));
            if let Some(n) = span {
                if last != Some(n.id()) {
                    if let Some(t) = at(n, "begin") {
                        body.push_str(&format!("<{}>", stamp(t)));
                    }
                    last = Some(n.id());
                }
            }
            body.push_str(&line);
            if let Some(n) = span {
                if n.last_child() == Some(node) {
                    if let Some(e) = at(n, "end") {
                        body.push_str(&format!("<{}>", stamp(e)))
                    }
                }
            }
        }
        if body.trim().is_empty() {
            continue;
        }
        let role = if attr(p, "role").is_some_and(|s| s.contains("bg")) {
            "[bg]"
        } else if second {
            "[v2]"
        } else {
            ""
        };
        lines.push((
            start,
            end,
            format!("[{}]{}{}", stamp(start), role, body.trim()),
        ));
    }
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = String::new();
    for (i, (_, end, line)) in lines.iter().enumerate() {
        out.push_str(line);
        out.push('\n');
        if let (Some(e), Some(next)) = (end, lines.get(i + 1)) {
            if next.0 - e >= 3.0 {
                out.push_str(&format!("[{}]\n", stamp(*e)));
            }
        }
    }
    (!out.is_empty()).then_some(out)
}
pub fn role(line: &str) -> (i32, &str) {
    if let Some(t) = line.strip_prefix("[v2]") {
        (1, t.trim_start())
    } else if let Some(t) = line.strip_prefix("[bg]") {
        (2, t.trim_start())
    } else {
        (0, line)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn import() {
        let x=convert(r#"<tt xmlns:m="urn:test"><body><p m:agent="a" begin="00:00:01.500" end="3s"><span begin="0ms" end="200ms">A</span><span begin="200ms">B</span></p><p m:agent="b" begin="8s">C &amp; D</p></body></tt>"#).unwrap();
        assert!(x.contains("<00:01.500>A<00:01.700>"));
        assert!(x.contains("[00:03.000]\n"));
        assert!(x.contains("[v2]C & D"));
    }
    #[test]
    fn invalid() {
        for s in ["", "<html/>", "<tt><p begin='NaNs'>a</p></tt>"] {
            assert!(convert(s).is_none())
        }
    }
}
