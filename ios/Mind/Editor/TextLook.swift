//! What: This file is responsible for the look of the text of a block: its font, its size, its line
//! height, and the styles in it.
//! Why: each view of text draws the same kind in the same way, and typed text must look like the text
//! around it.
//! How: `TextLook` has the values of the design standard for a kind. It makes the attributes of plain
//! text, and `styled` adds the styles and the code colours that the core gives. All the sizes follow
//! the text size of iOS.

import MindCore
import UIKit

extension NSAttributedString.Key {
    /// The address of a link. The key of UIKit would add its own colours and gestures.
    static let mindLink = Self("mindLink")
}

struct TextLook: Equatable {
    var size: CGFloat = 16
    var line: CGFloat = 24
    var weight: UIFont.Weight = .regular
    var mono = false
    /// The grey and struck through text of a done to-do.
    var done = false
    /// The space above and below the block.
    var top: CGFloat = 0
    var bottom: CGFloat = 0

    static let title = TextLook(size: 40, line: 48, weight: .bold)

    init(
        size: CGFloat = 16, line: CGFloat = 24, weight: UIFont.Weight = .regular, mono: Bool = false,
        done: Bool = false, top: CGFloat = 0, bottom: CGFloat = 0
    ) {
        (self.size, self.line, self.weight, self.mono) = (size, line, weight, mono)
        (self.done, self.top, self.bottom) = (done, top, bottom)
    }

    init(_ kind: RowKind) {
        switch kind {
        case .heading(let level, _):
            self =
                switch level {
                case 1: TextLook(size: 30, line: 39, weight: .semibold, top: 32, bottom: 4)
                case 2: TextLook(size: 24, line: 31.2, weight: .semibold, top: 22, bottom: 1)
                case 3: TextLook(size: 20, line: 26, weight: .semibold, top: 16, bottom: 1)
                default: TextLook(size: 18, line: 23.4, weight: .semibold, top: 16, bottom: 1)
                }
        case .code, .artifact:
            self.init(size: 14, line: 21, mono: true, top: 4, bottom: 4)
        case .callout, .image:
            self.init(top: 4, bottom: 4)
        case .todo(let checked):
            self.init(done: checked)
        case .paragraph, .bullet, .numbered, .toggle, .quote, .divider, .tabs, .table, .tableRow:
            self.init()
        }
    }

    /// The font of plain text.
    var font: UIFont { font(marks: []) }

    /// The height of one line.
    var lineHeight: CGFloat { Metrics.scaled(line) }

    private func font(marks: [TextMark]) -> UIFont {
        let bold = marks.contains(.bold)
        var font: UIFont
        if mono || marks.contains(.code) {
            // Code in a text is a little smaller than the text, because Menlo is wide.
            let size = Metrics.scaled(mono ? size : size * 0.875)
            font =
                UIFont(name: bold ? "Menlo-Bold" : "Menlo", size: size)
                ?? .monospacedSystemFont(ofSize: size, weight: bold ? .bold : .regular)
        } else {
            font = .systemFont(ofSize: Metrics.scaled(size), weight: bold ? .bold : weight)
        }
        if marks.contains(.italic),
            let italic = font.fontDescriptor.withSymbolicTraits(
                font.fontDescriptor.symbolicTraits.union(.traitItalic))
        {
            font = UIFont(descriptor: italic, size: 0)
        }
        return font
    }

    /// The attributes of plain text.
    var attributes: [NSAttributedString.Key: Any] {
        let paragraph = NSMutableParagraphStyle()
        paragraph.minimumLineHeight = lineHeight
        paragraph.maximumLineHeight = lineHeight
        var attributes: [NSAttributedString.Key: Any] = [
            .font: font,
            .foregroundColor: done ? Palette.tertiary : Palette.primary,
            .paragraphStyle: paragraph,
            // Puts the letters in the middle of a line that is higher than the font.
            .baselineOffset: (lineHeight - font.lineHeight) / 2,
        ]
        if done { attributes[.strikethroughStyle] = NSUnderlineStyle.single.rawValue }
        return attributes
    }

    /// The attributes of text with `style`.
    func attributes(_ style: TextStyle) -> [NSAttributedString.Key: Any] {
        var all = attributes
        all[.font] = font(marks: style.marks)
        if style.marks.contains(.underline) || style.link != nil {
            all[.underlineStyle] = NSUnderlineStyle.single.rawValue
        }
        if style.marks.contains(.strikethrough) {
            all[.strikethroughStyle] = NSUnderlineStyle.single.rawValue
        }
        if style.marks.contains(.code) {
            all[.foregroundColor] = Palette.red
            all[.backgroundColor] = Palette.fill(.gray)
        }
        if let link = style.link {
            all[.mindLink] = link
            all[.foregroundColor] = Palette.accent
        }
        if let colour = Palette.text(style.colour) { all[.foregroundColor] = colour }
        if let fill = Palette.fill(style.highlight) { all[.backgroundColor] = fill }
        return all
    }

    /// `text` with its styles and its code colours.
    func styled(_ text: RichText) -> NSAttributedString {
        let styled = NSMutableAttributedString(string: text.text, attributes: attributes)
        for run in text.styles {
            styled.setAttributes(attributes(run.style), range: NSRange(run.start..<run.end))
        }
        for run in text.code {
            styled.addAttribute(
                .foregroundColor, value: Palette.code(run.token),
                range: NSRange(run.start..<run.end))
        }
        return styled
    }
}

extension NSRange {
    /// The range of the core, in UTF-16.
    init(_ range: Range<UInt32>) {
        self.init(location: Int(range.lowerBound), length: range.count)
    }
}
