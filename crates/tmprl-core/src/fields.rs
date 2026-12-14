//! Two payloads compared field by field, with what differs in every run set apart.

use serde_json::Value;

use crate::payload::Payload;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub path: String,
    pub left: Option<String>,
    pub right: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Compared {
    pub changes: Vec<Change>,
    pub expected: Vec<String>,
    pub same: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Ids<'a> {
    pub left: [&'a str; 2],
    pub right: [&'a str; 2],
}

pub fn compare(left: &Payload, right: &Payload, ids: Ids) -> Option<Compared> {
    if left.needs_codec() || right.needs_codec() {
        return None;
    }
    let mut out = Compared::default();
    match (value(left), value(right)) {
        (Some(l), Some(r)) => walk("", &l, &r, ids, &mut out),
        _ if left == right => out.same = 1,
        _ => out.changes.push(Change {
            path: String::new(),
            left: Some(left.summary(SUMMARY)),
            right: Some(right.summary(SUMMARY)),
        }),
    }
    Some(out)
}

const SUMMARY: usize = 80;

fn value(p: &Payload) -> Option<Value> {
    if p.encoding == "binary/null" {
        return Some(Value::Null);
    }
    let text = std::str::from_utf8(p.pipeable()?).ok()?;
    if p.encoding == "text/plain" {
        return Some(Value::String(text.into()));
    }
    Some(serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.into())))
}

fn walk(path: &str, l: &Value, r: &Value, ids: Ids, out: &mut Compared) {
    if l == r {
        out.same += leaves(l);
        return;
    }
    match (l, r) {
        (Value::Object(a), Value::Object(b)) => {
            let mut keys: Vec<&String> = a.keys().chain(b.keys()).collect();
            keys.sort_unstable();
            keys.dedup();
            for key in keys {
                let at = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                either(at, a.get(key), b.get(key), ids, out);
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            let head = a.iter().zip(b).take_while(|(l, r)| l == r).count();
            let tail = a[head..]
                .iter()
                .rev()
                .zip(b[head..].iter().rev())
                .take_while(|(l, r)| l == r)
                .count();
            out.same += a[..head]
                .iter()
                .chain(&a[a.len() - tail..])
                .map(leaves)
                .sum::<usize>();
            let (a, b) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
            for i in 0..a.len().max(b.len()) {
                let at = format!("{path}[{}]", head + i);
                either(at, a.get(i), b.get(i), ids, out);
            }
        }
        _ if expected(l, r, ids) => out.expected.push(path.to_string()),
        _ => out.changes.push(Change {
            path: path.to_string(),
            left: Some(l.to_string()),
            right: Some(r.to_string()),
        }),
    }
}

fn either(path: String, l: Option<&Value>, r: Option<&Value>, ids: Ids, out: &mut Compared) {
    match (l, r) {
        (Some(l), Some(r)) => walk(&path, l, r, ids, out),
        _ => out.changes.push(Change {
            path,
            left: l.map(Value::to_string),
            right: r.map(Value::to_string),
        }),
    }
}

fn leaves(v: &Value) -> usize {
    match v {
        Value::Object(m) if !m.is_empty() => m.values().map(leaves).sum(),
        Value::Array(a) if !a.is_empty() => a.iter().map(leaves).sum(),
        _ => 1,
    }
}

fn expected(l: &Value, r: &Value, ids: Ids) -> bool {
    let (Some(l), Some(r)) = (l.as_str(), r.as_str()) else {
        return false;
    };
    (is_uuid(l) && is_uuid(r))
        || (is_time(l) && is_time(r))
        || without(l, ids.left) == without(r, ids.right)
}

fn without(text: &str, ids: [&str; 2]) -> String {
    ids.iter()
        .filter(|id| !id.is_empty())
        .fold(text.to_string(), |text, id| text.replace(id, "\u{0}"))
}

fn is_uuid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

fn is_time(s: &str) -> bool {
    let shape = b"dddd-dd-ddTdd:dd";
    s.len() >= shape.len()
        && s.bytes().zip(shape).all(|(b, want)| match want {
            b'd' => b.is_ascii_digit(),
            b'T' => b == b'T' || b == b' ',
            other => b == *other,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDS: Ids = Ids {
        left: ["order-1", "run-a"],
        right: ["order-2", "run-b"],
    };

    fn json(body: &str) -> Payload {
        Payload::new("json/plain", body.as_bytes().to_vec())
    }

    fn compared(l: &str, r: &str) -> Compared {
        compare(&json(l), &json(r), IDS).unwrap()
    }

    fn shown(c: &Compared) -> Vec<String> {
        c.changes
            .iter()
            .map(|c| {
                format!(
                    "{} {} {}",
                    c.path,
                    c.left.as_deref().unwrap_or("-"),
                    c.right.as_deref().unwrap_or("-")
                )
            })
            .collect()
    }

    #[test]
    fn only_the_fields_that_differ_are_listed_by_path() {
        let c = compared(
            r#"{"lane":"BE-ES","goods":{"code":"8471","kg":2},"old":1}"#,
            r#"{"goods":{"kg":2,"code":null},"lane":"BE-ES","new":[1,2]}"#,
        );
        assert_eq!(
            shown(&c),
            [r#"goods.code "8471" null"#, "new - [1,2]", "old 1 -"]
        );
        assert_eq!(c.same, 2, "lane and goods.kg, whatever the key order");
    }

    #[test]
    fn null_and_the_word_null_are_different() {
        let c = compared(r#"{"a":null}"#, r#"{"a":"null"}"#);
        assert_eq!(shown(&c), [r#"a null "null""#]);
    }

    #[test]
    fn an_item_added_to_a_list_is_one_change() {
        let c = compared(r#"{"i":["a","b","c"]}"#, r#"{"i":["a","x","b","c"]}"#);
        assert_eq!(shown(&c), [r#"i[1] - "x""#]);
        assert_eq!(c.same, 3);
    }

    #[test]
    fn ids_and_times_differ_in_every_run() {
        let c = compared(
            r#"{"id":"order-1","ref":"DEC-order-1","at":"2026-12-14T09:52:18Z",
                "req":"01a27277-1ec7-7e92-b1dd-6594fd7cb22d","run":"run-a","n":1}"#,
            r#"{"id":"order-2","ref":"DEC-order-2","at":"2026-12-15T10:00:00Z",
                "req":"01a27277-1d9f-7831-8de2-9509895e23ce","run":"run-b","n":2}"#,
        );
        assert_eq!(shown(&c), ["n 1 2"]);
        assert_eq!(c.expected, ["at", "id", "ref", "req", "run"]);
    }

    #[test]
    fn the_wrong_id_on_one_side_is_a_change() {
        let c = compared(r#"{"id":"order-1"}"#, r#"{"id":"order-1"}"#);
        assert_eq!(c.same, 1);
        let c = compared(r#"{"id":"order-1"}"#, r#"{"id":"order-9"}"#);
        assert_eq!(shown(&c), [r#"id "order-1" "order-9""#]);
    }

    #[test]
    fn a_payload_that_is_not_an_object_has_no_path() {
        assert_eq!(shown(&compared("100", "90")), [" 100 90"]);
        assert_eq!(compared("100", "100").same, 1);
        let null = Payload::new("binary/null", Vec::new());
        let c = compare(&null, &json("3"), IDS).unwrap();
        assert_eq!(shown(&c), [" null 3"]);
    }

    #[test]
    fn bytes_are_compared_and_not_shown() {
        let bytes = |b: u8| Payload::new("binary/plain", vec![0xff, b]);
        let c = compare(&bytes(1), &bytes(1), IDS).unwrap();
        assert_eq!((c.same, c.changes.len()), (1, 0));
        let c = compare(&bytes(1), &bytes(2), IDS).unwrap();
        assert_eq!(c.changes.len(), 1);
    }

    #[test]
    fn ciphertext_is_not_compared() {
        let locked = Payload::new("binary/encrypted", vec![1]);
        assert_eq!(compare(&locked, &json("1"), IDS), None);
    }
}
