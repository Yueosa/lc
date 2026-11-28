use std::io::{self, Write};
use std::process::Command;

use crate::domain::Annotation;

pub fn edit(initial: &Annotation) -> io::Result<Option<Annotation>> {
    let mut draft = tempfile::Builder::new().suffix(".txt").tempfile()?;
    write!(draft, "{}", template(initial))?;
    draft.flush()?;
    let editor = ["VISUAL", "EDITOR"]
        .into_iter()
        .filter_map(|key| std::env::var(key).ok())
        .find(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "vi".into());
    let words = shlex::split(&editor).ok_or_else(|| io::Error::other("invalid editor command"))?;
    let (program, args) = words
        .split_first()
        .ok_or_else(|| io::Error::other("empty editor command"))?;
    if !Command::new(program)
        .args(args)
        .arg(draft.path())
        .status()?
        .success()
    {
        return Ok(None);
    }
    match std::fs::read_to_string(draft.path()).and_then(|content| parse(&content, initial)) {
        Ok(annotation) => Ok(Some(annotation)),
        Err(error) => {
            let path = draft.into_temp_path().keep().map_err(|keep_error| {
                io::Error::other(format!("{error}; could not preserve draft: {keep_error}"))
            })?;
            Err(io::Error::other(format!(
                "{error}; draft saved at {}",
                path.display()
            )))
        }
    }
}

fn template(initial: &Annotation) -> String {
    format!(
        "Comment: {}\n---\nDescription\n{}\n---\n",
        initial.comment.as_deref().unwrap_or(""),
        initial.description.as_deref().unwrap_or(""),
    )
}

fn parse(content: &str, initial: &Annotation) -> io::Result<Annotation> {
    let content = content.replace("\r\n", "\n");
    let (comment, rest) = content.split_once('\n').ok_or_else(|| {
        io::Error::other("expected a Comment: line followed by the Description block")
    })?;
    let comment = comment
        .strip_prefix("Comment:")
        .ok_or_else(|| io::Error::other("expected a Comment: line"))?;
    let comment = comment.strip_prefix(' ').unwrap_or(comment);
    let block = rest
        .strip_prefix("---\nDescription\n")
        .ok_or_else(|| io::Error::other("expected the opening --- and Description lines"))?;
    let block = block.trim_end_matches('\n');
    let description = if block == "---" {
        ""
    } else {
        block
            .strip_suffix("\n---")
            .ok_or_else(|| io::Error::other("expected the closing --- line"))?
    };
    Ok(Annotation {
        kind: initial.kind,
        comment: (!comment.is_empty()).then(|| comment.to_owned()),
        description: (!description.is_empty()).then(|| description.to_owned()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Kind;

    #[test]
    fn template_round_trips_an_empty_or_multiline_description() {
        for description in [None, Some("第一行\n    第二行\n---\n最后一行\n")] {
            let initial = Annotation {
                kind: Kind::Directory,
                comment: Some("下载目录".into()),
                description: description.map(str::to_owned),
            };
            assert_eq!(parse(&template(&initial), &initial).unwrap(), initial);
        }
    }

    #[test]
    fn accepts_crlf_and_a_closing_marker_without_a_final_newline() {
        let initial = Annotation {
            kind: Kind::Directory,
            comment: None,
            description: None,
        };
        let draft =
            "Comment: 下载目录\r\n---\r\nDescription\r\n下载东西用的\r\n    介绍文本...\r\n---";
        let edited = parse(draft, &initial).unwrap();
        assert_eq!(edited.comment.as_deref(), Some("下载目录"));
        assert_eq!(
            edited.description.as_deref(),
            Some("下载东西用的\n    介绍文本...")
        );
        assert!(parse("Comment: 下载目录\n---\nDescription\n正文", &initial).is_err());
    }
}
