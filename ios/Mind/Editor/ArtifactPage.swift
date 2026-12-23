//! What: This file is responsible for the live page of an HTML artifact, in a web view that cannot
//! reach the notes.
//! Why: the HTML can come from any place, such as an AI assistant. It must not read the notes, and it
//! goes on the internet only while the user lets it.
//! How: the rules are in `mind_editor::artifact`, and the Mac app uses the same ones. The web view
//! gets the HTML from the memory at the address of the core, with the policy header of the core. It
//! refuses each other address, and the core tells which of them open in the browser. The data store
//! is in the memory only, and the page has no message path to the app. No header stops WebRTC, thus a
//! private switch of WebKit turns it off, as on the Mac. Without that switch, no page shows.

import MindCore
import UIKit
import WebKit

final class ArtifactPage: UIView, WKNavigationDelegate, WKUIDelegate, WKURLSchemeHandler {
    private var html = ""
    private var internet = false
    private var web: WKWebView?
    private var lastLink: Date?

    /// Shows `html`, and loads it again only when it or the switch `internet` changed.
    func show(_ html: String, internet: Bool) {
        guard web == nil || self.html != html || self.internet != internet else { return }
        (self.html, self.internet) = (html, internet)
        let policy = artifactPolicy(internet: internet)
        web = web ?? makeWebView()
        guard let web, setWebRTC(policy.webrtc, in: web), let url = URL(string: policy.url) else {
            web?.removeFromSuperview()
            return
        }
        web.load(URLRequest(url: url))
    }

    private func makeWebView() -> WKWebView {
        let configuration = WKWebViewConfiguration()
        configuration.websiteDataStore = .nonPersistent()
        configuration.setURLSchemeHandler(self, forURLScheme: "mind-artifact")
        configuration.allowsInlineMediaPlayback = true
        configuration.userContentController.addUserScript(phoneWidth)
        let web = WKWebView(frame: bounds, configuration: configuration)
        web.navigationDelegate = self
        web.uiDelegate = self
        web.accessibilityIdentifier = "artifact-page"
        fill(with: web)
        return web
    }

    /// Without a viewport, WebKit draws a page as wide as on a desktop, and its text is too small.
    private let phoneWidth = WKUserScript(
        source: """
            if (!document.querySelector('meta[name=viewport]')) {
                const meta = document.createElement('meta')
                meta.name = 'viewport'
                meta.content = 'width=device-width'
                document.documentElement.append(meta)
            }
            """, injectionTime: .atDocumentEnd, forMainFrameOnly: true, in: .defaultClient)

    /// Turns WebRTC on or off for the next page. False when WebKit has no switch for it.
    private func setWebRTC(_ on: Bool, in web: WKWebView) -> Bool {
        let preferences = web.configuration.preferences
        let selector = NSSelectorFromString("_setPeerConnectionEnabled:")
        guard let method = preferences.method(for: selector), preferences.responds(to: selector)
        else { return false }
        typealias Setter = @convention(c) (NSObject, Selector, Bool) -> Void
        unsafeBitCast(method, to: Setter.self)(preferences, selector, on)
        return true
    }

    // MARK: WKURLSchemeHandler

    func webView(_ webView: WKWebView, start task: any WKURLSchemeTask) {
        guard let url = task.request.url, artifactMayGo(url: url.absoluteString) else {
            task.didFailWithError(URLError(.unsupportedURL))
            return
        }
        let headers = [
            "Content-Type": "text/html; charset=utf-8",
            "Content-Security-Policy": artifactPolicy(internet: internet).csp,
        ]
        let response = HTTPURLResponse(
            url: url, statusCode: 200, httpVersion: "HTTP/1.1", headerFields: headers)
        guard let response else { return }
        task.didReceive(response)
        task.didReceive(Data(html.utf8))
        task.didFinish()
    }

    func webView(_ webView: WKWebView, stop task: any WKURLSchemeTask) {}

    // MARK: Links

    func webView(
        _ webView: WKWebView, decidePolicyFor action: WKNavigationAction
    ) async -> WKNavigationActionPolicy {
        guard let url = action.request.url else { return .cancel }
        if artifactMayGo(url: url.absoluteString) { return .allow }
        open(url)
        return .cancel
    }

    /// The page asks for a new window, such as for a link with `target="_blank"`.
    func webView(
        _ webView: WKWebView, createWebViewWith configuration: WKWebViewConfiguration,
        for action: WKNavigationAction, windowFeatures: WKWindowFeatures
    ) -> WKWebView? {
        if let url = action.request.url { open(url) }
        return nil
    }

    private func open(_ url: URL) {
        let gap = lastLink.map { Date.now.timeIntervalSince($0) }
        guard UIApplication.shared.applicationState == .active,
            artifactOpens(url: url.absoluteString, internet: internet, sinceLast: gap)
        else { return }
        lastLink = .now
        UIApplication.shared.open(url)
    }
}

/// The bar above an artifact: the switch between the code and the page, the internet, and the full
/// view.
final class ArtifactBar: UIStackView {
    private let mode = UISegmentedControl(items: ["Code", "Page"])
    private let internet = UIButton(type: .system)
    private let full = UIButton(type: .system)
    private var actions: (page: (Bool) -> Void, internet: () -> Void, full: () -> Void)?

    override init(frame: CGRect) {
        super.init(frame: frame)
        alignment = .center
        spacing = 4
        mode.accessibilityLabel = "Artifact view"
        full.setImage(UIImage(systemName: "arrow.up.left.and.arrow.down.right"), for: .normal)
        full.tintColor = Palette.secondary
        full.accessibilityLabel = "Full view"
        internet.setImage(UIImage(systemName: "globe"), for: .normal)
        internet.accessibilityLabel = "Load from the internet"
        mode.addAction(
            UIAction { [weak self] _ in
                guard let self else { return }
                actions?.page(mode.selectedSegmentIndex == 1)
            }, for: .valueChanged)
        internet.addAction(
            UIAction { [weak self] _ in self?.actions?.internet() }, for: .touchUpInside)
        full.addAction(UIAction { [weak self] _ in self?.actions?.full() }, for: .touchUpInside)
        for view in [mode, UIView(), internet, full] { addArrangedSubview(view) }
        for button in [internet, full] {
            button.widthAnchor.constraint(equalToConstant: Metrics.touch).isActive = true
            button.heightAnchor.constraint(equalToConstant: Metrics.touch).isActive = true
        }
    }

    @available(*, unavailable) required init(coder: NSCoder) { fatalError() }

    func show(block: UUID, page: Bool, internet on: Bool, host: RowHost?) {
        mode.selectedSegmentIndex = page ? 1 : 0
        internet.tintColor = on ? Palette.accent : Palette.tertiary
        internet.accessibilityValue = on ? "On" : "Off"
        full.isHidden = !page
        actions = (
            { [weak host] page in
                host.map { $0.show($0.editor.showPage(block: block, page: page)) }
            },
            { [weak host] in host.map { $0.show($0.editor.setInternet(block: block, internet: !on)) } },
            { [weak host] in host?.openFullPage(of: block) }
        )
    }
}
