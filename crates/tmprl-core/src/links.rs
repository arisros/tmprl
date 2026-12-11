//! `gl`: reading a link resolver's answer, the workflows an event points to that Temporal does not record as a child or a parent.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub workflow_id: String,
    pub label: String,
}

pub fn links(output: &str) -> Vec<Link> {
    let mut found: Vec<Link> = Vec::new();
    for line in output.lines() {
        let mut fields = line.split('\t');
        let id: String = fields
            .next()
            .unwrap_or_default()
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .collect();
        if id.is_empty() || found.iter().any(|l| l.workflow_id == id) {
            continue;
        }
        let label = fields
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .filter(|c| !c.is_control())
            .collect::<String>()
            .trim()
            .to_string();
        found.push(Link {
            workflow_id: id,
            label,
        });
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_line_is_a_workflow_id_with_an_optional_label_after_a_tab() {
        let got = links("tm-42\ttask master\n  doc-7  \n");
        assert_eq!(
            got,
            vec![
                Link {
                    workflow_id: "tm-42".into(),
                    label: "task master".into()
                },
                Link {
                    workflow_id: "doc-7".into(),
                    label: String::new()
                },
            ]
        );
    }

    #[test]
    fn blank_lines_and_repeats_are_dropped() {
        let got = links("\n a \n\na\tagain\n");
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].workflow_id, "a");
    }

    #[test]
    fn control_characters_never_reach_the_screen() {
        let got = links("id\u{1b}[31m\tred\u{7}label\n");
        assert_eq!(got[0].workflow_id, "id[31m");
        assert_eq!(got[0].label, "redlabel");
    }

    #[test]
    fn printing_nothing_means_no_link() {
        assert!(links("").is_empty());
        assert!(links("\n  \n").is_empty());
    }
}
