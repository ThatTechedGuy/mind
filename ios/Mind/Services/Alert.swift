//! What: This file is responsible for the alert about a call that failed.
//! Why: Mind never hides a failure, such as a full disk. A sheet or a picker can cover the page at that
//! time, and iOS drops an alert of the page below it.
//! How: UIKit shows the alert over the view that is on top. While a view comes or goes, and before the
//! first window, the alert waits.

import MindCore
import UIKit

enum Alert {
    static func show(_ error: Error, title: String) {
        let alert = UIAlertController(
            title: title, message: error.reason, preferredStyle: .alert)
        alert.addAction(UIAlertAction(title: "OK", style: .default))
        Task {
            while true {
                if let top {
                    top.present(alert, animated: true)
                    return
                }
                try? await Task.sleep(for: .milliseconds(100))
            }
        }
    }

    /// The view on top, or `nil` while one comes or goes.
    private static var top: UIViewController? {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        var top = scenes.first?.keyWindow?.rootViewController
        while let next = top?.presentedViewController { top = next }
        guard let top, !top.isBeingPresented, !top.isBeingDismissed else { return nil }
        return top
    }
}

extension Error {
    /// The reason of a failure, for the user.
    var reason: String {
        guard case .database(let message) = self as? MindError else { return localizedDescription }
        return message
    }
}
