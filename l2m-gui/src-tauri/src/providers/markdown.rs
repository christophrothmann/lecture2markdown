use regex::{Captures, Regex};

/// Applies deterministic structural post-processing to LLM-generated slide Markdown
/// so rendering in Preview, Obsidian, Notion, and Anki remains consistent.
pub fn postprocess_markdown(input: &str) -> String {
    if input.trim().is_empty() {
        return String::new();
    }

    let with_closed_fences = close_unclosed_code_fences(input);
    let with_fixed_mermaid = fix_mermaid_blocks(&with_closed_fences);
    let with_normalized_latex = normalize_latex_outside_code(&with_fixed_mermaid);
    let with_normalized_headings = normalize_slide_headings(&with_normalized_latex);
    ensure_block_spacing(&with_normalized_headings)
}

/// Closes an unclosed fenced code block at EOF so subsequent slides are not swallowed.
fn close_unclosed_code_fences(input: &str) -> String {
    let mut lines: Vec<&str> = input.lines().collect();
    let mut open_fence: Option<String> = None;

    for line in &lines {
        let trimmed = line.trim_start();
        if let Some(fence) = parse_fence_marker(trimmed) {
            match &open_fence {
                None => open_fence = Some(fence),
                Some(active) if trimmed.starts_with(active.as_str()) && trimmed[active.len()..].trim().is_empty() => {
                    open_fence = None;
                }
                _ => {}
            }
        }
    }

    if let Some(fence) = open_fence {
        lines.push(&fence);
        return lines.join("\n");
    }

    input.to_string()
}

fn parse_fence_marker(trimmed_line: &str) -> Option<String> {
    let first = trimmed_line.chars().next()?;
    if first != '`' && first != '~' {
        return None;
    }
    let count = trimmed_line.chars().take_while(|&c| c == first).count();
    if count >= 3 {
        Some(std::iter::repeat_n(first, count).collect())
    } else {
        None
    }
}

/// Quotes unquoted Mermaid node labels containing parentheses, e.g. `A[f(x)]` -> `A["f(x)"]`.
fn fix_mermaid_blocks(input: &str) -> String {
    let Ok(label_re) = Regex::new(r#"(\b[A-Za-z0-9_-]+)\[([^\]"\n]*\([^\]"\n]*\)[^\]"\n]*)\]"#) else {
        return input.to_string();
    };

    let mut out = Vec::new();
    let mut in_mermaid = false;
    let mut active_fence: Option<String> = None;

    for line in input.lines() {
        let trimmed = line.trim_start();
        if let Some(fence) = parse_fence_marker(trimmed) {
            if active_fence.is_none() {
                let lang = trimmed[fence.len()..].trim().to_ascii_lowercase();
                in_mermaid = lang == "mermaid";
                active_fence = Some(fence);
                out.push(line.to_string());
                continue;
            } else if let Some(active) = &active_fence {
                if trimmed.starts_with(active.as_str()) && trimmed[active.len()..].trim().is_empty() {
                    active_fence = None;
                    in_mermaid = false;
                    out.push(line.to_string());
                    continue;
                }
            }
        }

        if in_mermaid {
            let fixed = label_re.replace_all(line, |caps: &Captures| {
                format!(r#"{}["{}"]"#, &caps[1], &caps[2])
            });
            out.push(fixed.into_owned());
        } else {
            out.push(line.to_string());
        }
    }

    out.join("\n")
}

/// Normalizes `\(...\)` and `\[...\]` LaTeX delimiters to `$...$` and `$$...$$` outside code blocks.
fn normalize_latex_outside_code(input: &str) -> String {
    let Ok(block_re) = Regex::new(r"\\\[((?s:.*?))\\\]") else {
        return input.to_string();
    };
    let Ok(inline_re) = Regex::new(r"\\\(([^\n]*?)\\\)") else {
        return input.to_string();
    };

    let mut result = String::with_capacity(input.len());
    let mut non_code_buf = String::new();
    let mut active_fence: Option<String> = None;

    for line in input.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if let Some(fence) = parse_fence_marker(trimmed) {
            if active_fence.is_none() {
                if !non_code_buf.is_empty() {
                    result.push_str(&replace_latex_in_prose(&non_code_buf, &block_re, &inline_re));
                    non_code_buf.clear();
                }
                active_fence = Some(fence);
                result.push_str(line);
                continue;
            } else if let Some(active) = &active_fence {
                if trimmed.starts_with(active.as_str()) && trimmed[active.len()..].trim().is_empty() {
                    active_fence = None;
                    result.push_str(line);
                    continue;
                }
            }
        }

        if active_fence.is_some() {
            result.push_str(line);
        } else {
            non_code_buf.push_str(line);
        }
    }

    if !non_code_buf.is_empty() {
        result.push_str(&replace_latex_in_prose(&non_code_buf, &block_re, &inline_re));
    }

    result
}

fn replace_latex_in_prose(text: &str, block_re: &Regex, inline_re: &Regex) -> String {
    let after_block = block_re.replace_all(text, |caps: &Captures| {
        let inner = caps[1].trim();
        format!("$$\n{}\n$$", inner)
    });
    inline_re
        .replace_all(&after_block, |caps: &Captures| {
            format!("${}$", caps[1].trim())
        })
        .into_owned()
}

/// Demotes `# ` and `## ` headings inside a slide to `### ` so they nest cleanly under `## [Folie X]`.
fn normalize_slide_headings(input: &str) -> String {
    let mut out = Vec::new();
    let mut active_fence: Option<String> = None;

    for line in input.lines() {
        let trimmed = line.trim_start();
        if let Some(fence) = parse_fence_marker(trimmed) {
            if active_fence.is_none() {
                active_fence = Some(fence);
                out.push(line.to_string());
                continue;
            } else if let Some(active) = &active_fence {
                if trimmed.starts_with(active.as_str()) && trimmed[active.len()..].trim().is_empty() {
                    active_fence = None;
                    out.push(line.to_string());
                    continue;
                }
            }
        }

        if active_fence.is_some() {
            out.push(line.to_string());
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("# ") {
            out.push(format!("### {}", rest.trim_start()));
        } else if let Some(rest) = trimmed.strip_prefix("## ") {
            out.push(format!("### {}", rest.trim_start()));
        } else {
            out.push(line.to_string());
        }
    }

    out.join("\n")
}

fn is_table_line(trimmed: &str) -> bool {
    trimmed.starts_with('|') && trimmed.matches('|').count() >= 2
}

/// Ensures blank lines around code fences, `$$` math blocks, and Markdown tables.
fn ensure_block_spacing(input: &str) -> String {
    let lines: Vec<&str> = input.lines().collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len() + 8);
    let mut active_fence: Option<String> = None;
    let mut in_display_math = false;

    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        let prev_is_non_empty = out.last().is_some_and(|l| !l.trim().is_empty());

        if let Some(fence) = parse_fence_marker(line.trim_start()) {
            if active_fence.is_none() {
                if prev_is_non_empty {
                    out.push(String::new());
                }
                active_fence = Some(fence);
                out.push((*line).to_string());
                continue;
            } else if let Some(active) = &active_fence {
                if line.trim_start().starts_with(active.as_str())
                    && line.trim_start()[active.len()..].trim().is_empty()
                {
                    active_fence = None;
                    out.push((*line).to_string());
                    if lines.get(idx + 1).is_some_and(|next| !next.trim().is_empty()) {
                        out.push(String::new());
                    }
                    continue;
                }
            }
        }

        if active_fence.is_some() {
            out.push((*line).to_string());
            continue;
        }

        if trimmed == "$$" {
            if !in_display_math {
                if prev_is_non_empty {
                    out.push(String::new());
                }
                in_display_math = true;
                out.push((*line).to_string());
            } else {
                in_display_math = false;
                out.push((*line).to_string());
                if lines.get(idx + 1).is_some_and(|next| !next.trim().is_empty()) {
                    out.push(String::new());
                }
            }
            continue;
        }

        if in_display_math {
            out.push((*line).to_string());
            continue;
        }

        if is_table_line(trimmed) {
            let prev_was_table = out.last().is_some_and(|l| is_table_line(l.trim()));
            if prev_is_non_empty && !prev_was_table {
                out.push(String::new());
            }
            out.push((*line).to_string());
            let next_is_table_or_empty = lines
                .get(idx + 1)
                .is_none_or(|next| next.trim().is_empty() || is_table_line(next.trim()));
            if !next_is_table_or_empty {
                out.push(String::new());
            }
            continue;
        }

        // Collapse multiple consecutive blank lines to a single blank line
        if trimmed.is_empty() && out.last().is_some_and(|l| l.trim().is_empty()) {
            continue;
        }

        out.push((*line).to_string());
    }

    out.join("\n").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::postprocess_markdown;

    #[test]
    fn closes_unbalanced_code_fence() {
        let input = "### Intro\n```python\nprint('hi')";
        let result = postprocess_markdown(input);
        assert!(result.ends_with("```"));
    }

    #[test]
    fn quotes_mermaid_labels_with_parentheses() {
        let input = "```mermaid\ngraph TD\nA[Funktion f(x)] --> B[\"Bereits (ok)\"]\n```";
        let result = postprocess_markdown(input);
        assert!(result.contains(r#"A["Funktion f(x)"] --> B["Bereits (ok)"]"#));
    }

    #[test]
    fn normalizes_latex_delimiters_outside_code_blocks() {
        let input = "Formel \\(a + b = c\\) und Block:\n\\[E = mc^2\\]\n```tex\n\\(keep_in_code\\)\n```";
        let result = postprocess_markdown(input);
        assert!(result.contains("Formel $a + b = c$ und Block:"));
        assert!(result.contains("$$\nE = mc^2\n$$"));
        assert!(result.contains("\\(keep_in_code\\)"));
    }

    #[test]
    fn demotes_h1_and_h2_headings_under_slide_anchor() {
        let input = "# Haupttitel\n## Untertitel\n### Detail\n```bash\n# comment in code\n```";
        let result = postprocess_markdown(input);
        assert!(result.contains("### Haupttitel"));
        assert!(result.contains("### Untertitel"));
        assert!(result.contains("### Detail"));
        assert!(result.contains("# comment in code"));
    }

    #[test]
    fn ensures_blank_lines_around_tables_and_fences() {
        let input = "- Punkt 1\n| A | B |\n|---|---|\n| 1 | 2 |\nNachsatz";
        let result = postprocess_markdown(input);
        assert_eq!(
            result,
            "- Punkt 1\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\nNachsatz"
        );
    }
}
