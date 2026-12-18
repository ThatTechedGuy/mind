//! What: This file is responsible for testing picture blocks. The test checks that a paste of a
//! picture makes a picture block with its height at once, that a drag of its edge sets its width,
//! that Backspace removes it, that ⌘Z takes back each change, that a file over the limit makes no
//! block, and that the database keeps the picture and removes its file when no block uses it.
//! Why: the picture is in the kind of the block, and its file is in the database. Thus the list,
//! undo, the save, and the removal at the start must all obey them. A page that jumps when a
//! picture loads, or a file that stays for ever, is a bug that the user sees.
//! How: it puts a PNG on the test clipboard and pastes it, as the user does. It reads the size
//! of the frame from its bounds, and drags its edge. Then it closes the window, reads the
//! database, and opens the app again.

use std::{thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, ClipboardItem, Image, ImageFormat, Pixels,
    TestAppContext, point, px, test::TestWindowExt as _,
};
use mind_core::{Database, PageId, PagesService};
use mind_editor::{BlockKind, Picture};
use rusqlite::Connection;

use crate::support::{TempFolder, click, keys, open_app, wait_until};

/// The CRC-32 of `bytes`, which each chunk of a PNG ends with.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

/// A grey PNG of `w` by `h` pixels. Its data is in stored deflate blocks, thus the test needs
/// no encoder.
fn png(w: u32, h: u32) -> Vec<u8> {
    let row = 1 + w as usize * 4;
    let raw: Vec<u8> = (0..h as usize * row)
        .map(|at| if at % row == 0 { 0 } else { 128 })
        .collect();
    let mut zlib = vec![0x78, 0x01];
    let blocks: Vec<_> = raw.chunks(65_535).collect();
    for (index, block) in blocks.iter().enumerate() {
        let len = block.len() as u16;
        zlib.push(u8::from(index + 1 == blocks.len()));
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(block);
    }
    let (a, b) = raw.iter().fold((1u32, 0u32), |(a, b), &byte| {
        let a = (a + u32::from(byte)) % 65_521;
        (a, (b + a) % 65_521)
    });
    zlib.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut file = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |name: &[u8], data: &[u8]| {
        file.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let start = file.len();
        file.extend_from_slice(name);
        file.extend_from_slice(data);
        let crc = crc32(&file[start..]);
        file.extend_from_slice(&crc.to_be_bytes());
    };
    let mut header = w.to_be_bytes().to_vec();
    header.extend_from_slice(&h.to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(b"IHDR", &header);
    chunk(b"IDAT", &zlib);
    chunk(b"IEND", &[]);
    file
}

/// Puts `bytes` on the clipboard as a PNG, and pastes it in block `block`.
fn paste(bytes: Vec<u8>, block: u32, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.write_to_clipboard(ClipboardItem::from(Image::from_bytes(
        ImageFormat::Png,
        bytes,
    )));
    click(("block", block), window, cx);
    keys(&["cmd-v"], window, cx);
}

/// The bounds of the frame of picture block 1, or `None` when it does not show.
fn frame(window: AnyWindowHandle, cx: &mut TestAppContext) -> Option<Bounds<Pixels>> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.try_find(("image", 1u32)).map(|frame| frame.bounds())
    })
    .unwrap()
}

/// The size of the frame of picture block 1, rounded to whole pixels.
fn size(window: AnyWindowHandle, cx: &mut TestAppContext) -> Option<(f32, f32)> {
    let bounds = frame(window, cx)?;
    let round = |length: Pixels| f32::from(length).round();
    Some((round(bounds.size.width), round(bounds.size.height)))
}

/// The number of files in the database.
fn files(database: &std::path::Path) -> i64 {
    Connection::open(database)
        .unwrap()
        .query_row("SELECT count(*) FROM asset", [], |row| row.get(0))
        .unwrap()
}

/// Waits until the database has the kinds `want` for the blocks of note `id`.
fn wait_for_kinds(service: &PagesService, id: PageId, want: impl Fn(&[BlockKind]) -> bool) {
    for _ in 0..1000 {
        let (_, document) = block_on(service.open(id)).unwrap();
        let kinds: Vec<_> = document.blocks().iter().map(|block| block.kind()).collect();
        if want(&kinds) {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("the database does not have the expected kinds");
}

/// Opens the app and the first note, and waits for block `block`.
fn open_note(paths: &mind_mac::app::Paths, block: u32, cx: &mut TestAppContext) -> AnyWindowHandle {
    let (window, _) = open_app(paths.clone(), cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", block)).is_some()
    });
    window
}

#[gpui_kit::test]
fn a_pasted_picture_has_its_size_at_once_and_its_file_goes_with_its_last_block(
    cx: &mut TestAppContext,
) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let id = block_on(service.add("Pictures", vec!["Intro".into(), String::new()])).unwrap();
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let window = open_note(&paths, 1, cx);

    // A file over the limit of 20 MB shows an alert and makes no block.
    let mut large = png(1, 1);
    large.resize(21 * 1024 * 1024, 0);
    paste(large, 1, window, cx);
    for _ in 0..500 {
        cx.run_until_parked();
        if cx.has_pending_prompt() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        cx.pending_prompt().unwrap().0,
        "Mind could not add the picture"
    );
    cx.simulate_prompt_answer("OK");
    assert_eq!(size(window, cx), None);
    assert_eq!(files(&paths.database), 0);

    // A paste of a picture of 200 × 100 fills the empty paragraph. The row has the height of
    // the picture at once, also before the bytes load.
    paste(png(200, 100), 1, window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("image", 1u32)).is_some()
    });
    assert_eq!(size(window, cx), Some((200., 100.)));

    // A drag of the right edge to 100 pixels from the left edge makes it narrow, with the same
    // shape.
    let (edge, left) = cx
        .update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let edge = window.find(("image-edge", 1u32)).bounds().center();
            (edge, window.find(("image", 1u32)).bounds().left())
        })
        .unwrap();
    cx.update_window(window, |_, window, cx| {
        window.drag(edge, point(left + px(100.), edge.y), cx);
    })
    .unwrap();
    assert_eq!(size(window, cx), Some((100., 50.)));
    // ⌘Z gives the old width in one step.
    keys(&["cmd-z"], window, cx);
    assert_eq!(size(window, cx), Some((200., 100.)));

    // A click selects the picture, and Backspace removes it. ⌘Z gives it back.
    click(("block", 1u32), window, cx);
    keys(&["backspace"], window, cx);
    assert_eq!(size(window, cx), None);
    keys(&["cmd-z"], window, cx);
    assert_eq!(size(window, cx), Some((200., 100.)));

    // The database keeps the picture with its file and its size.
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    wait_for_kinds(&service, id, |kinds| {
        matches!(
            kinds,
            [
                BlockKind::Paragraph,
                BlockKind::Image(Picture {
                    asset: Some(_),
                    width: 0,
                    size: (200, 100)
                })
            ]
        )
    });
    assert_eq!(files(&paths.database), 1);

    // After a restart, the picture shows.
    let window = open_note(&paths, 1, cx);
    wait_until(window, cx, |window| {
        window
            .try_find(("image", 1u32))
            .is_some_and(|frame| frame.value() == Some("loaded"))
    });
    assert_eq!(size(window, cx), Some((200., 100.)));

    // The test removes the block. The file stays until the next start, thus ⌘Z can give the
    // block back. After the start, the database has no file.
    click(("block", 1u32), window, cx);
    keys(&["backspace"], window, cx);
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    wait_for_kinds(&service, id, |kinds| kinds == [BlockKind::Paragraph]);
    assert_eq!(files(&paths.database), 1);
    let _window = open_note(&paths, 0, cx);
    for _ in 0..1000 {
        if files(&paths.database) == 0 {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(files(&paths.database), 0);
}
