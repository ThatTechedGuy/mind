//! What: This file is responsible for the tests of the save, and of the database that does not work.
//! Why: Mind must never lose text, and must tell the user when it cannot save.
//! How: a restart reads the note from the database again. A trigger makes each write fail, as a full
//! disk does. A version number that is too high makes the database of a newer Mind.

import XCTest

final class SaveTests: MindTest {
    /// The text is in the database 1 second after the last key.
    func testSaveWhileTyping() {
        makeNote("Trips")
        type("\nTickets")
        Thread.sleep(forTimeInterval: 1)
        restart()
        openNote("Trips")
        expect([("Text", "Tickets")])
    }

    /// The app saves when the user leaves it. The save before it failed, and the next one is 5 seconds
    /// later, thus only the save of the background can put the text in the database.
    func testSaveInTheBackground() {
        makeNote("Trips")
        type("\nTickets")
        Thread.sleep(forTimeInterval: 1)
        failSaves()
        type("!")
        app.alerts["Mind could not save the note"].buttons["OK"].tap()
        letSavesWork()
        XCUIDevice.shared.press(.home)
        XCTAssert(app.wait(for: .runningBackground, timeout: 5))
        // The state changes before the Home animation ends, and iOS tells the app after it.
        Thread.sleep(forTimeInterval: 1)
        restart()
        openNote("Trips")
        expect([("Text", "Tickets!")])
    }

    /// With a full disk, the user sees one alert and keeps the text. The save works later.
    func testFullDisk() {
        makeNote("Trips")
        type("\nTickets")
        Thread.sleep(forTimeInterval: 1)
        failSaves()
        // One letter, because the alert takes the keyboard.
        type("!")
        let alert = app.alerts["Mind could not save the note"]
        let full = NSPredicate(format: "label CONTAINS 'disk is full'")
        XCTAssert(alert.waitForExistence(timeout: 5))
        XCTAssert(alert.staticTexts.matching(full).firstMatch.exists)
        alert.buttons["OK"].tap()
        expect([("Text", "Tickets!")])
        letSavesWork()
        // The note tries again each 5 seconds.
        Thread.sleep(forTimeInterval: 6)
        restart()
        openNote("Trips")
        expect([("Text", "Tickets!")])
    }

    private func failSaves() {
        for event in ["INSERT", "UPDATE"] {
            run(
                sql: """
                    CREATE TRIGGER full_\(event) BEFORE \(event) ON block
                    BEGIN SELECT RAISE(ABORT, 'disk is full'); END;
                    """)
        }
    }

    private func letSavesWork() {
        run(sql: "DROP TRIGGER full_INSERT; DROP TRIGGER full_UPDATE;")
    }

    /// A database of a newer Mind stays as it is.
    func testNewerDatabase() {
        makeNote("Trips")
        Thread.sleep(forTimeInterval: 1)
        app.terminate()
        run(sql: "PRAGMA user_version = 999;")
        app.launch()
        XCTAssert(app.staticTexts["Update Mind to open your notes"].waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["New page"].exists)
    }
}
