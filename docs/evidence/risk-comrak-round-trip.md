# Risk check: comrak round trip and source positions

| Item | Value |
|---|---|
| Date | 2026-12-06 |
| Crate | `comrak` 1.3.0, `default-features = false` (the line in tech plan section 1) |
| Rust | cargo 1.100.1 |
| Probe | Scratch project `.amp/in/orb-backup/comrak-probe/` in the main checkout. It is not in this repository. |
| Calls | `parse_document`, then `format_commonmark` with the same `Options` |

Options of the probe. These are the options of tech plan section 1, "`comrak` options", and footnotes and alerts.

| Field of `options.extension` | Value |
|---|---|
| `table`, `tasklist`, `strikethrough`, `footnotes`, `highlight` | `true` |
| `ofm_block_ids`, `ofm_callouts` | `true` |
| `wikilinks_title_after_pipe` | `true` |
| `alerts` | `true` |
| `front_matter_delimiter` | `Some("---")` |
| All other fields | Default |

## Summary

| Question | Result |
|---|---|
| 1. Does the formatter change a table delimiter row? | Yes. `\|---\|:--:\|` becomes `\| --- \| :-: \|`. |
| 2. Does a parse and format round trip change other bytes? | Yes. 31 of 67 corpus cases change. The formatter also deletes an unused footnote and each link reference definition. |
| 3. Do source positions give exact byte ranges for blocks? | Yes, for each block node. No failure in nested lists, quotes, tables, code, CRLF, tabs, or multibyte text. Two limits are below. |
| 4. Is `> [!toggle]-` an alert? | No. With `ofm_callouts` it is a `Callout` node. With `alerts` only it is a plain `BlockQuote`. |

## 1. Table delimiter row

| Input | Output | Changed |
|---|---|---|
| `"\|a\|b\|\n\|---\|:--:\|\n\|1\|2\|\n"` | `"\| a \| b \|\n\| --- \| :-: \|\n\| 1 \| 2 \|\n"` | yes |
| `"\| a \| b \|\n\| --- \| :-: \|\n\| 1 \| 2 \|\n"` | `"\| a \| b \|\n\| --- \| :-: \|\n\| 1 \| 2 \|\n"` | no |
| `"a \| b\n--- \| ---\n1 \| 2\n"` | `"\| a \| b \|\n\| --- \| --- \|\n\| 1 \| 2 \|\n"` | yes |

The formatter writes one table form: outer pipes, one space of padding in each cell, and `---`, `:-:`, `:--`, `--:` in the delimiter row. It does not keep the column widths of the input.

## 2. Round trip of each construct

The strings are Rust `{:?}` output. `\\` is one backslash in the file. "Changed" compares the output bytes with the input bytes.

| Construct | Input | Output | Changed |
|---|---|---|---|
| Emphasis `_` | `"_em_ and __strong__\n"` | `"*em* and **strong**\n"` | yes |
| Emphasis `*` | `"*em* and **strong**\n"` | `"*em* and **strong**\n"` | no |
| Strikethrough, one `~` | `"~one~ and ~~two~~\n"` | `"~~one~~ and ~~two~~\n"` | yes |
| Highlight | `"==mark==\n"` | `"==mark==\n"` | no |
| Bullet `*` | `"* a\n* b\n"` | `"- a\n- b\n"` | yes |
| Bullet `+` | `"+ a\n+ b\n"` | `"- a\n- b\n"` | yes |
| Bullet `-` | `"- a\n- b\n"` | `"- a\n- b\n"` | no |
| Ordered, all `1.` | `"1. a\n1. b\n1. c\n"` | `"1. a\n2. b\n3. c\n"` | yes |
| Ordered `3)` | `"3) a\n4) b\n"` | `"3) a\n4) b\n"` | no |
| Loose list | `"- a\n\n- b\n"` | `"- a\n\n- b\n"` | no |
| List, 4-column content indent | `"-   a\n-   b\n"` | `"- a\n- b\n"` | yes |
| Nested list | `"- a\n  - b\n"` | `"- a\n  - b\n"` | no |
| Task list | `"- [ ] todo\n- [x] done\n- [X] Done\n"` | same | no |
| Setext H1 | `"Title\n=====\n"` | `"# Title\n"` | yes |
| Setext H2 | `"Sub\n---\n"` | `"## Sub\n"` | yes |
| Closed ATX heading | `"# Title #\n"` | `"# Title\n"` | yes |
| Heading 5 | `"##### Five\n"` | same | no |
| Fence `~~~` | `"~~~rust\nfn x() {}\n~~~\n"` | `` "```rust\nfn x() {}\n```\n" `` | yes |
| Fence of four backticks, no info | `` "````\ncode\n````\n" `` | `"    code\n"` (indented code) | yes |
| Fence with info string | `` "```rust title=\"a\"\nx\n```\n" `` | same | no |
| Indented code, alone | `"    code\n"` | same | no |
| Indented code, in a page | `"    indented ü\n"` | `` "```\nindented ü\n```\n" `` | yes |
| Escapes present | `"a \\* b \\_ c\n"` | same | no |
| Characters that need no escape | `"a * b _ c [ d\n"` | `"a \\* b \\_ c \\[ d\n"` | yes |
| Entities | `"&copy; &amp; &#35;\n"` | `"© & \\#\n"` | yes |
| Trailing spaces | `"line   \n"` | `"line\n"` | yes |
| Hard break, two spaces | `"a  \nb\n"` | `"a\\\nb\n"` | yes |
| Hard break, backslash | `"a\\\nb\n"` | same | no |
| Soft break | `"a\nb\n"` | same | no |
| Two blank lines | `"a\n\n\nb\n"` | `"a\n\nb\n"` | yes |
| No final newline | `"a"` | `"a\n"` | yes |
| Leading blank line | `"\na\n"` | `"a\n"` | yes |
| CRLF line endings | `"a\r\nb\r\n\r\nc\r\n"` | `"a\nb\n\nc\n"` | yes |
| Thematic break `***` | `"***\n"` | `"-----\n"` | yes |
| Thematic break `___` | `"___\n"` | `"-----\n"` | yes |
| HTML block | `"<div>\n  <b>x</b>\n</div>\n"` | same | no |
| Text colour span | `"a <span data-color=\"red\">text</span> b\n"` | same | no |
| Highlight colour mark | `"<mark data-color=\"yellow\">text</mark>\n"` | same | no |
| Underline | `"<u>text</u>\n"` | same | no |
| Link, title in `""` | `"[a](http://x.com \"T\")\n"` | same | no |
| Link, title in `''` | `"[a](http://x.com 'T')\n"` | `"[a](http://x.com \"T\")\n"` | yes |
| Link, title in `()` | `"[a](http://x.com (T))\n"` | `"[a](http://x.com \"T\")\n"` | yes |
| Link, `<dest>` with space | `"[a](<a b.md>)\n"` | `"[a](a%20b.md)\n"` | yes |
| Reference link | `"[a][r]\n\n[r]: http://x.com\n"` | `"[a](http://x.com)\n"` | yes |
| Autolink | `"<http://x.com>\n"` | same | no |
| Image with caption | `"![caption](_assets/abc.png)\n"` | same | no |
| `^id` on a paragraph | `"Some text ^abc123\n"` | same | no |
| `^id` on a list item | `"- item ^id-1\n"` | same | no |
| `^id` on a heading | `"# Head ^h1\n"` | same | no |
| `^id` on its own line | `"Para\n\n^para-id\n"` | same | no |
| Wiki link | `"See [[Page]] here\n"` | same | no |
| Wiki link with alias | `"See [[Page\|alias]] here\n"` | same | no |
| Wiki link to a heading | `"See [[Page#Head]] here\n"` | same | no |
| Wiki embed | `"![[img.png]]\n"` | same | no |
| Front matter with a comment | `"---\ntitle: A\ntags: [x, y]  # c\n---\n\nBody\n"` | same | no |
| Front matter, no blank line | `"---\ntitle: A\n---\nBody\n"` | same | no |
| Toggle `-` | `"> [!toggle]- Title\n> child\n"` | same | no |
| Toggle `+` | `"> [!toggle]+ Title\n> child\n"` | same | no |
| Toggle heading 2 | `"> [!toggle-h2]- Title\n> child\n"` | same | no |
| Alert `[!NOTE]` | `"> [!NOTE]\n> text\n"` | `"> [!note]\n> text\n"` | yes |
| Blockquote, lazy line | `"> a\nb\n"` | `"> a\n> b\n"` | yes |
| Blockquote, no space | `">a\n"` | `"> a\n"` | yes |
| Blank line in a quote | `"> quote ü\n> > inner 日本\n"` | `"> quote ü\n> \n> > inner 日本\n"` (trailing space added) | yes |
| Footnote | `"a[^1]\n\n[^1]: note\n"` | `"a[^1]\n\n[^1]:\n    note\n"` | yes |
| Unused footnote | `"Text\n\n[^1]: unused foot\n"` | `"Text\n"` (definition deleted) | yes |
| Multibyte text | `"Grüße 日本 😀\n"` | same | no |
| Long line (120 bytes) | 24 words on one line | same (`width` is 0) | no |

Other results:

| Check | Result |
|---|---|
| Output is a fixed point: format(format(x)) = format(x) for all 67 corpus cases | Yes, 0 differences |
| With `alerts` only, `> [!toggle]- Title` | Output is `"> \\[\\!toggle\\]- Title\n> child\n"`. The formatter adds escapes. |

## 3. Source positions

Method: for each node, start byte = start of line `start.line` + `start.column` − 1. End byte (exclusive) = start of line `end.line` + `end.column`. Columns count UTF-8 bytes (the default, `sourcepos_chars = false`). The probe prints the slice of the input for each block node. Test file: front matter, headings with `^id`, a two-line paragraph with an emoji, a list three levels deep with a task item, nested quotes with a list, a table with CJK text and an emoji, fenced code, indented code, an HTML block, a toggle with children, a thematic break. Extra files test setext headings, tabs, lazy lines, trailing spaces, an unclosed fence, CRLF, and a loose ordered list.

| Node | Sourcepos | Slice of the input | Exact |
|---|---|---|---|
| Heading with `^id` | 5:1-5:25 | `"# Überschrift 日本 ^h1"` | yes |
| `BlockId` | 5:23-5:25 | `"^h1"` | yes |
| Two-line paragraph with emoji | 7:1-8:15 | `"Para one 😀 line\nsecond line ^p1"` | yes |
| Outer list | 10:1-13:15 | `"- item α\n  - nested β ^n1\n    1. deep γ\n  - [ ] task δ"` | yes |
| Nested item | 11:3-12:14 | `"- nested β ^n1\n    1. deep γ"` | yes |
| Third-level item | 12:5-12:14 | `"1. deep γ"` | yes |
| Task item | 13:3-13:15 | `"- [ ] task δ"` | yes |
| Blockquote | 15:1-17:17 | `"> quote ü\n> > inner 日本\n> - list in quote"` | yes |
| Inner blockquote | 16:3-16:16 | `"> inner 日本"` | yes |
| Table | 19:1-21:13 | `"\| a \| 日本 \|\n\|---\|:--:\|\n\| ü \| 😀 \|"` | yes |
| Table cell | 21:7-21:12 | `" 😀 "` | yes |
| Fenced code | 23:1-25:3 | `` "```rust\nlet s = \"日本\";\n```" `` | yes |
| Indented code | 27:5-27:15 | `"indented ü"` | yes (starts after the 4 spaces) |
| HTML block | 29:1-31:6 | `"<div>\né\n</div>"` | yes |
| Toggle `Callout` | 33:1-35:7 | `"> [!toggle]- Tögle\n> child ü\n> - kid"` | yes |
| `CalloutTitle` | 33:14-33:19 | `"Tögle"` | yes |
| Setext heading | 1:1-2:3 | `"Title ü\n==="` | yes |
| Item after a tab | 9:2-9:5 | `"code"` | yes |
| Lazy quote | 11:1-12:9 | `"> lazy\ncontinued"` | yes |
| Paragraph with trailing spaces | 14:1-15:8 | `"hard  \nbreak   "` | yes |
| Unclosed fence | 17:1-18:8 | `` "```\nunclosed" `` | yes |
| CRLF list | 3:1-4:5 | `"- x\r\n  - y"` | yes |
| Front matter | 1:1-3:3 | `"---\ntitle: A\n---"` | yes. Its `literal` also holds the blank line after it. |

Gap check: between two top-level blocks, the input must hold only blank lines.

| File | Top-level blocks | Gaps with text |
|---|---|---|
| Main test file | 11 | 1: `"\n\n[^1]: foot ü\n\n"` |
| Edge file | 5 | 0 |
| Front matter file | 2 | 0, but the tail holds `"[^1]: unused foot\n"` |

Limits:

| Limit | Effect on Mind |
|---|---|
| The parser removes an unused footnote definition and each link reference definition from the tree. They have no node and no sourcepos. | Their bytes are in the gaps. Mind must keep the gap bytes as they are. A block list made from the tree alone loses them. |
| A block in a container that spans more lines includes the container markers of the later lines, for example `"> - kid"` inside a quote or `"  - nested β"` inside an item. | Replace a nested block by line, and write the container prefix again on each new line. A top-level block has no prefix. |
| The end position stops at the last byte of the block. The line ending is not in the range. | The splice keeps the `\n` or `\r\n` after the block. |

## 4. Callout and alert syntax

| Options | Input | Node |
|---|---|---|
| `ofm_callouts` and `alerts` (tech plan set) | `> [!toggle]- Title\n> child` | `Callout(NodeCallout { callout_type: "toggle", metadata: None, fold: Collapsed })` with children `CalloutTitle` → `Paragraph "Title"`, then `Paragraph "child"` |
| `ofm_callouts` and `alerts` | `> [!toggle-h2]- Title\n> child` | `Callout(NodeCallout { callout_type: "toggle-h2", metadata: None, fold: Collapsed })` |
| `ofm_callouts` and `alerts` | `> [!NOTE]\n> text` | `Callout(NodeCallout { callout_type: "note", metadata: None, fold: None })`. The callout wins over the alert. |
| `alerts` only | `> [!toggle]- Title\n> child` | `BlockQuote` → `Paragraph "[!toggle]- Title\n> child"`. Not an alert. |
| `alerts` only | `> [!NOTE]\n> text` | `Alert(NodeAlert { alert_type: Note, title: None, multiline: false, … })` |

`AlertType` has only five values: Note, Tip, Important, Warning, Caution. A custom type is never an alert. Mind needs `ofm_callouts = true` to read a toggle. `+` gives `fold: Expanded`, and `-` gives `fold: Collapsed`.

## Conclusion

| Rule for `core/markdown.rs` | Reason |
|---|---|
| Do not write a page with `format_commonmark`. | 31 of 67 corpus cases change bytes, also when the user changes nothing. |
| Keep the source bytes of the page. Use comrak only to find blocks. | Each block node has an exact byte range. |
| On a save, replace only the byte range of each changed block. Keep all other bytes, also the gaps and the line endings. | Gaps hold blank lines, unused footnotes, and link reference definitions. Pages can use CRLF. |
| Make the bytes of a new or changed block with Mind's own writer, in the forms of tech plan section 2. | The formatter changes markers, fences, escapes, and table rows. |
| Replace a nested block by line and write the container prefix again. | A nested range includes the prefixes of later lines. |
| Set `ofm_callouts = true`. | Without it, a toggle is a plain quote and the formatter escapes `[!toggle]`. |

The risk "Round trip" of tech plan section 7 is real if Mind formats the whole page. With splicing by sourcepos, the risk is low, and the fuzzer of task 1.1 checks it.
