//! An answer's Markdown as HTML for the page. Nothing the model wrote is taken as HTML:
//! its tags are shown as text, a link goes to the web or nowhere, and pictures are not
//! loaded (the page's policy would refuse them anyway).

use pulldown_cmark::{CodeBlockKind, CowStr, Event, Options, Parser, Tag, TagEnd, html};

pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

fn web(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// A file named by a link's address: a path on this machine, without a line number.
fn file(url: &str) -> Option<String> {
    let path = url.strip_prefix("file://").unwrap_or(url);
    let path = path.split('#').next().unwrap_or(path);
    let path = match path.rsplit_once(':') {
        Some((head, line)) if line.chars().all(|c| c.is_ascii_digit()) => head,
        _ => path,
    };
    (path.starts_with('/') || path.starts_with("~/")).then(|| path.to_owned())
}

const GLOBE: &str = "M10 3a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM3 10h14M10 3c-2 2-2.8 4.4-2.8 7s.8 5 2.8 7M10 3c2 2 2.8 4.4 2.8 7s-.8 5-2.8 7";
const FILE: &str =
    "M6 3h5l4 4v9.5a.5.5 0 0 1-.5.5h-8.5a.5.5 0 0 1-.5-.5v-13A.5.5 0 0 1 6 3zM11 3v4h4";

/// The start of a link: to the web with a globe before it, to a file with a page, and
/// to anything else nowhere. The click itself is the page's (`conversation::clicked`).
fn link(url: &str, title: &str) -> String {
    let title = escape(title);
    let mark = |path: &str| {
        format!(
            "<svg class=\"icon link-icon\" viewBox=\"0 0 20 20\" aria-hidden=\"true\"><path d=\"{path}\"/></svg>"
        )
    };
    if web(url) {
        format!(
            "<a class=\"link link-web\" href=\"{}\" title=\"{}\">{}",
            escape(url),
            if title.is_empty() { escape(url) } else { title },
            mark(GLOBE)
        )
    } else if let Some(path) = file(url) {
        format!(
            "<a class=\"link link-file\" href=\"\" data-file=\"{}\" title=\"{}\">{}",
            escape(&path),
            escape(&path),
            mark(FILE)
        )
    } else {
        format!("<a class=\"link\" href=\"\" title=\"{title}\">")
    }
}

pub fn render(text: &str) -> String {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let events = Parser::new_ext(text, options).map(|event| match event {
        Event::Html(raw) | Event::InlineHtml(raw) => Event::Text(raw),
        Event::Start(Tag::CodeBlock(kind)) => {
            let language = match &kind {
                CodeBlockKind::Fenced(name) => name.split_whitespace().next().unwrap_or(""),
                CodeBlockKind::Indented => "",
            };
            Event::Html(CowStr::from(format!(
                "<div class=\"code\"><div class=\"code-head\"><span>{}</span>\
                 <button type=\"button\" data-copy>Copy</button></div><pre><code>",
                escape(language)
            )))
        }
        Event::End(TagEnd::CodeBlock) => Event::Html(CowStr::from("</code></pre></div>")),
        Event::Start(Tag::Link {
            dest_url, title, ..
        }) => Event::Html(CowStr::from(link(&dest_url, &title))),
        Event::Start(Tag::Image { dest_url, .. }) => Event::Html(CowStr::from(format!(
            "<span class=\"picture-link\" title=\"{}\">",
            escape(&dest_url)
        ))),
        Event::End(TagEnd::Image) => Event::Html(CowStr::from("</span>")),
        other => other,
    });
    let mut out = String::with_capacity(text.len() * 3 / 2);
    html::push_html(&mut out, events);
    out
}

/// Markdown as one line of plain text, for a preview: the words without their marks
/// (`**`, `#`, backticks, links' addresses), at most `most` characters.
pub fn plain(text: &str, most: usize) -> String {
    let mut out = String::new();
    // The next number of each list the text is in; none for a list of bullets.
    let mut lists: Vec<Option<u64>> = Vec::new();
    for event in Parser::new_ext(text, Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES) {
        match event {
            Event::Start(Tag::List(start)) => lists.push(start),
            Event::End(TagEnd::List(_)) => drop(lists.pop()),
            Event::Start(Tag::Item) => {
                if let Some(Some(number)) = lists.last_mut() {
                    out.push_str(&format!("{number}. "));
                    *number += 1;
                }
            }
            Event::Text(words)
            | Event::Code(words)
            | Event::Html(words)
            | Event::InlineHtml(words) => out.push_str(&words),
            Event::SoftBreak
            | Event::HardBreak
            | Event::End(
                TagEnd::Paragraph
                | TagEnd::Heading(_)
                | TagEnd::Item
                | TagEnd::CodeBlock
                | TagEnd::BlockQuote(_)
                | TagEnd::TableCell
                | TagEnd::TableRow
                | TagEnd::TableHead,
            ) => out.push(' '),
            _ => {}
        }
        // Enough for the preview; the rest is not read.
        if out.len() > most * 4 + 64 {
            break;
        }
    }
    // A bold or a strike the text never closed stays as marks; they go too.
    let out = out.replace("**", "").replace("__", "").replace("~~", "");
    let mut line = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some((cut, _)) = line.char_indices().nth(most) {
        line.truncate(cut);
    }
    line
}
