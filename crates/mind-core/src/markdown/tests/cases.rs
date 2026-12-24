//! What: This file is responsible for the tests with Markdown that a person wrote by hand.
//! Why: an AI assistant does not write the same form as Mind: it cuts long lines, uses other
//! indents and signs, and forgets blank lines. Each form must give the blocks that it means.
//! How: `show` gives one line for each block: its depth, its kind, and its text. A styled part of
//! the text is `{styles|text}`. The expected lines are in the test.

use mind_editor::{Block, BlockKind, Colour};

use super::super::{read, write};

/// One line for each block, such as "1 BulletItem: a {bold|b}".
fn show(blocks: &[Block]) -> String {
    let mut lines = Vec::new();
    for block in blocks {
        let kind = match block.kind() {
            BlockKind::Table(table) => format!("Table {}", table.header_row),
            BlockKind::TableCell { .. } => "Cell".to_owned(),
            BlockKind::Image(picture) => {
                let asset = picture.asset.map(|asset| asset.uuid().to_string());
                format!("Image {}", asset.unwrap_or_default())
            }
            BlockKind::Artifact(_) => "Artifact".to_owned(),
            kind => format!("{kind:?}"),
        };
        let mut text = String::new();
        let mut end = 0;
        for span in block.spans().iter() {
            let style = &span.style;
            let mut names: Vec<String> = style.marks.iter().map(|it| it.name().into()).collect();
            if style.colour != Colour::Default {
                names.push(style.colour.name().into());
            }
            if style.highlight != Colour::Default {
                names.push(format!("on {}", style.highlight.name()));
            }
            names.extend(style.link.as_ref().map(|link| format!("-> {link}")));
            text.push_str(&block.text()[end..span.range.start]);
            let part = &block.text()[span.range.clone()];
            text.push_str(&format!("{{{}|{part}}}", names.join(" ")));
            end = span.range.end;
        }
        text.push_str(&block.text()[end..]);
        lines.push(format!(
            "{} {kind}: {}",
            block.depth(),
            text.replace('\n', "⏎")
        ));
    }
    lines.join("\n")
}

/// Markdown as an AI assistant writes it gives the blocks that it means.
#[test]
fn markdown_of_an_assistant_gives_the_blocks_that_it_means() {
    let cases: &[(&str, &[&str])] = &[
        ("", &[]),
        ("\n \n", &[]),
        // Long lines that are cut, and hard breaks.
        (
            "one\ntwo\nthree\n\nfour",
            &["0 Paragraph: one two three", "0 Paragraph: four"],
        ),
        (
            "one  \ntwo\\\nthree<br>four",
            &["0 Paragraph: one⏎two⏎three⏎four"],
        ),
        ("a\r\nb\r\n\r\nc", &["0 Paragraph: a b", "0 Paragraph: c"]),
        (
            "a\n\n<br>\n\n<br/>\nb",
            &[
                "0 Paragraph: a",
                "0 Paragraph: ",
                "0 Paragraph: ",
                "0 Paragraph: b",
            ],
        ),
        // Headings.
        (
            "# A #\n## B\n###### C\nD\n===\nE\n---\n",
            &[
                "0 Heading1: A",
                "0 Heading2: B",
                "0 Heading4: C",
                "0 Heading1: D",
                "0 Heading2: E",
            ],
        ),
        (
            "#tag\n\n***\n\n#",
            &["0 Paragraph: #tag", "0 Divider: ", "0 Heading1: "],
        ),
        // Lists with 2, 3, and 4 spaces, with other signs, and with blank lines.
        (
            "- a\n  - b\n    - c\n- d",
            &[
                "0 BulletItem: a",
                "1 BulletItem: b",
                "2 BulletItem: c",
                "0 BulletItem: d",
            ],
        ),
        (
            "1. a\n   - b\n2. c\n\n   text\n\n3) d",
            &[
                "0 NumberedItem: a",
                "1 BulletItem: b",
                "0 NumberedItem: c",
                "1 Paragraph: text",
                "0 NumberedItem: d",
            ],
        ),
        (
            "* a\n    * b\n        + c\n\n* d\n\n    long\n    line",
            &[
                "0 BulletItem: a",
                "1 BulletItem: b",
                "2 BulletItem: c",
                "0 BulletItem: d",
                "1 Paragraph: long line",
            ],
        ),
        (
            "- [ ] a\n  - [x] b\n- [X] **c**\n- [ ]\n- [link](u)",
            &[
                "0 Todo { checked: false }: a",
                "1 Todo { checked: true }: b",
                "0 Todo { checked: true }: {bold|c}",
                "0 Todo { checked: false }: ",
                "0 BulletItem: {-> u|link}",
            ],
        ),
        (
            "text\n- a\n-\n- ```\n  code\n  ```",
            &[
                "0 Paragraph: text",
                "0 BulletItem: a",
                "0 BulletItem: ",
                "0 BulletItem: ",
                "1 Code { language: None }: code",
            ],
        ),
        // Quotes.
        (
            "> a\nlazy\n>\n> b\n> - c\n\n> d",
            &[
                "0 Quote: a lazy",
                "1 Paragraph: b",
                "1 BulletItem: c",
                "0 Quote: d",
            ],
        ),
        // Code.
        (
            "```py\nif a:\n\n  b\n```\n~~~js {1,3}\n```\n~~~\n\n    indented\n\n```mermaid\nx",
            &[
                "0 Code { language: Some(Python) }: if a:⏎⏎  b",
                "0 Code { language: Some(JavaScript) }: ```",
                "0 Code { language: None }: indented",
                "0 Code { language: None }: x",
            ],
        ),
        (
            "```C++\n```\n\n```html artifact\n<b>\n\n</b>\n```\n\n```html\n<b>\n```",
            &[
                "0 Code { language: Some(Cpp) }: ",
                "0 Artifact: <b>⏎⏎</b>",
                "0 Code { language: Some(Html) }: <b>",
            ],
        ),
        // Tables: a short row, a long row, a pipe in a cell, and a break.
        (
            "a|b\n-|-\n1\n2|3|4 `x`\n\\||`p\\|q`<br>**r**",
            &[
                "0 Table true: ",
                "1 TableRow: ",
                "2 Cell: a",
                "2 Cell: b",
                "1 TableRow: ",
                "2 Cell: 1",
                "2 Cell: ",
                "1 TableRow: ",
                "2 Cell: 2",
                "2 Cell: 3 4 `x`",
                "1 TableRow: ",
                "2 Cell: |",
                "2 Cell: {code|p|q}⏎{bold|r}",
            ],
        ),
        // Tags with no blank lines around them, and tags on one line with a text.
        (
            "Text\n<callout colour=\"blue\">\n**Note**\n- a\n</callout>\nafter",
            &[
                "0 Paragraph: Text",
                "0 Callout { colour: Blue }: {bold|Note}",
                "1 BulletItem: a",
                "0 Paragraph: after",
            ],
        ),
        (
            "<callout color='red'>One line</callout>\n<callout>Two",
            &[
                "0 Callout { colour: Red }: One line",
                "0 Callout { colour: Gray }: Two",
            ],
        ),
        (
            "Use <callout>\nor <tab>",
            &["0 Paragraph: Use <callout> or <tab>"],
        ),
        (
            "- a\n  <toggle>\n  ## b\n  > c\n  </toggle>\n- d",
            &[
                "0 BulletItem: a",
                "1 ToggleHeading2 { open: true }: b",
                "2 Quote: c",
                "0 BulletItem: d",
            ],
        ),
        (
            "<toggle>\n\nname\n\n# b\n\n</toggle>",
            &["0 Toggle { open: true }: name", "1 Heading1: b"],
        ),
        (
            "> <callout>\n> a\n> </callout>\n> b",
            &[
                "0 Quote: ",
                "1 Callout { colour: Gray }: a",
                "1 Paragraph: b",
            ],
        ),
        (
            "<tabs>\n<tab>\nOne\n\ntext\n</tab>\n<tab>\nTwo\n</tab>\n</tabs>\nend",
            &[
                "0 Tabs { active: 0 }: ",
                "1 Tab: One",
                "2 Paragraph: text",
                "1 Tab: Two",
                "0 Paragraph: end",
            ],
        ),
        (
            "<tab>A</tab>\n<tab>B</tab>\nc",
            &[
                "0 Tabs { active: 0 }: ",
                "1 Tab: A",
                "1 Tab: B",
                "0 Paragraph: c",
            ],
        ),
        (
            "a\n\n<inside>\n\nb\n\n<inside>\n\nc\n\n</inside>\n\n</inside>\n\nd",
            &[
                "0 Paragraph: a",
                "1 Paragraph: b",
                "2 Paragraph: c",
                "0 Paragraph: d",
            ],
        ),
        (
            "a\n</callout>\n```\n<tab>\nx\n```\n<details>\nx **y**\n</details>",
            &[
                "0 Paragraph: a",
                "0 Paragraph: </callout>",
                "0 Code { language: None }: <tab>⏎x",
                "0 Paragraph: <details>⏎x **y**⏎</details>",
            ],
        ),
        // Pictures.
        (
            "![](mind://file/018f0000-0000-7000-8000-000000000001)\n\n![]()",
            &[
                "0 Image 018f0000-0000-7000-8000-000000000001: ",
                "0 Image : ",
            ],
        ),
        (
            "**a ![](mind://file/018f0000-0000-7000-8000-000000000001) b**",
            &[
                "0 Paragraph: {bold|a}",
                "0 Image 018f0000-0000-7000-8000-000000000001: ",
                "0 Paragraph: {bold|b}",
            ],
        ),
        (
            "![A cat](https://a.b/c.png)",
            &["0 Paragraph: {-> https://a.b/c.png|A cat}"],
        ),
        (
            "![Words](mind://file/018f0000-0000-7000-8000-000000000001)",
            &[
                "0 Image 018f0000-0000-7000-8000-000000000001: ",
                "0 Paragraph: Words",
            ],
        ),
        // Links.
        (
            "[a **b**](u) <https://c.d> [e][1] [](f) <g@h.i>\n\n[1]: v\n[2]: unused",
            &[
                "0 Paragraph: {-> u|a }{bold -> u|b} {-> https://c.d|https://c.d} {-> v|e} {-> f|f} \
             {-> mailto:g@h.i|g@h.i}",
                "0 Paragraph: [2]: unused",
            ],
        ),
        (
            "[a](u \"title\") [![b](v)](w)",
            &["0 Paragraph: {-> u|a} (title) {-> v|b}{-> w|w}"],
        ),
        // Styles, and tags that are only text.
        (
            "***a*** __b__ _c_ ~~d~~ `e` <u>f</u> snake_case 2 * 3",
            &[
                "0 Paragraph: {bold italic|a} {bold|b} {italic|c} {strikethrough|d} {code|e} \
             {underline|f} snake_case 2 * 3",
            ],
        ),
        (
            "<span color=\"red\">a <mark color='blue'>b</span> c</mark> <mark>d</mark>",
            &["0 Paragraph: {red|a }{red on blue|b}{on blue| c} {on yellow|d}"],
        ),
        (
            "<strong>a</strong><em>b</em><del>c</del><code>d *e*</code>",
            &["0 Paragraph: {bold|a}{italic|b}{strikethrough|c}{code|d }{italic code|e}"],
        ),
        (
            "a <u> b </i> <kbd>c</kbd> <span class=\"x\">d</span> 1 < 2 &copy; &x;",
            &["0 Paragraph: a <u> b </i> <kbd>c</kbd> <span class=\"x\">d</span> 1 < 2 © &x;"],
        ),
    ];
    for (markdown, expected) in cases {
        assert_eq!(show(&read(markdown)), expected.join("\n"), "of\n{markdown}");
    }
}

/// The Markdown of Mind is easy to read: it has an escape or a tag only where one is necessary.
#[test]
fn the_markdown_of_a_note_is_easy_to_read() {
    let markdown = "\
# Plan for snake_case & co.

Costs ~5 [EUR], 2 * 3 < 7! See C:\\Users (or #1).

- One **bold** and *italic* word
  1. A [link](https://a.b/c_d), `code`, and ~~old~~
  2. B

     More about B

- [ ] To do
- [x] Done

> A quote
>
> - An item

<callout colour=\"blue\">

A note

- An item

</callout>

<toggle>

## More

```rust
let a = 1;
```

</toggle>

| Name | Text |
| --- | --- |
| a | b |

<br>

---
";
    assert_eq!(write(&read(markdown)), markdown);
}
