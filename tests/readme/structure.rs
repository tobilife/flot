//! What keeps the three READMEs one document, and agents' instructions
//! where an agent looks for them.

use super::{read, READMES};

/// The heading levels of `text`, and its fenced blocks: the language of
/// each, and its lines without a ` # ` comment, which a translation may
/// change. A mermaid block is its language alone: its labels are words.
fn structure(text: &str) -> (Vec<usize>, Vec<(String, Vec<String>)>) {
    let (mut headings, mut blocks) = (Vec::new(), Vec::new());
    let mut block: Option<(String, Vec<String>)> = None;
    for line in text.lines() {
        match (&mut block, line.strip_prefix("```")) {
            (None, Some(language)) => block = Some((language.to_string(), Vec::new())),
            (Some(_), Some(_)) => blocks.extend(block.take()),
            (Some((language, lines)), None) if language != "mermaid" => {
                let code = line.find(" # ").map_or(line, |at| &line[..at]);
                lines.push(code.trim_end().to_string());
            }
            (Some(_), None) => {}
            (None, None) => {
                let level = line.chars().take_while(|c| *c == '#').count();
                if level > 0 && line[level..].starts_with(' ') {
                    headings.push(level);
                }
            }
        }
    }
    (headings, blocks)
}

#[test]
fn a_change_to_one_readme_is_made_in_all_three() {
    let english = structure(&read(READMES[0]));
    assert!(english.0.len() > 10 && english.1.len() > 10, "{english:?}");
    for readme in &READMES[1..] {
        let translated = structure(&read(readme));
        assert_eq!(
            translated.0, english.0,
            "{readme}'s headings are not README.md's"
        );
        for (at, (theirs, ours)) in translated.1.iter().zip(&english.1).enumerate() {
            assert_eq!(
                theirs, ours,
                "{readme}'s code block {at} is not README.md's"
            );
        }
        assert_eq!(
            translated.1.len(),
            english.1.len(),
            "{readme}'s code blocks"
        );
    }
}

/// Coding agents load a file of these names as instructions, on a
/// case-insensitive file system whatever its case: the repository's root
/// `AGENTS.md` is the one there is.
#[test]
fn no_file_but_the_root_agents_md_is_named_as_agent_instructions() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let names = ["agents.md", "claude.md", "gemini.md", ".cursorrules"];
    let mut pending = vec![root.to_path_buf()];
    let mut found = Vec::new();
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().to_lowercase();
            if path.is_dir() && !["target", ".git", ".flot", ".flot-work"].contains(&name.as_str())
            {
                pending.push(path);
            } else if names.contains(&name.as_str()) && path != root.join("AGENTS.md") {
                found.push(path.strip_prefix(root).unwrap().display().to_string());
            }
        }
    }
    assert!(
        found.is_empty(),
        "rename {found:?}: an agent reads it as its instructions"
    );
}
