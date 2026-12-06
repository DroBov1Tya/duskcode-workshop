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
            link_type,
            dest_url,
            title,
            id,
        }) => Event::Start(Tag::Link {
            link_type,
            dest_url: if web(&dest_url) {
                dest_url
            } else {
                CowStr::from("")
            },
            title,
            id,
        }),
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
