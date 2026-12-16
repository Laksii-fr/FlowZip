// The native half of FlowZip's extension in Safari, which starts no program for an extension: it
// hands its messages to this one, inside FlowZip.app. It does what `crates/flowzip-app/src/
// browser.rs` does for the other browsers, and the running app can't tell them apart: a download
// is left as a file in the inbox, and the app's answer is waited for. The sandbox Safari asks
// for is open for that folder alone (extension.entitlements).
import AppKit
import SafariServices

final class Handler: NSObject, NSExtensionRequestHandling {
    private static let patience: TimeInterval = 25
    private static let asleep: TimeInterval = 1.5

    func beginRequest(with context: NSExtensionContext) {
        let item = context.inputItems.first as? NSExtensionItem
        let message = item?.userInfo?[SFExtensionMessageKey] as? [String: Any] ?? [:]
        DispatchQueue.global(qos: .userInitiated).async {
            let response = NSExtensionItem()
            response.userInfo = [SFExtensionMessageKey: Self.reply(to: message)]
            context.completeRequest(returningItems: [response])
        }
    }

    /// FlowZip.app/Contents/PlugIns/….appex
    private static let app = Bundle.main.bundleURL
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()

    /// In the user's own home: the sandbox has another.
    private static var inbox: URL? {
        guard let user = getpwuid(getuid()) else { return nil }
        return URL(fileURLWithPath: String(cString: user.pointee.pw_dir))
            .appendingPathComponent("Library/Application Support/io.github.laksii-fr.flowzip/inbox")
    }

    static func reply(to message: [String: Any]) -> [String: Any] {
        // As `Request` in browser.rs has them.
        for (name, wakes) in [("download", true), ("show", true), ("links", true), ("pause", false), ("resume", false)] {
            guard let what = message[name] else { continue }
            do { return try handOver([name: what], wakes: wakes) } catch { return ["ok": false, "why": error.localizedDescription] }
        }
        if message["list"] as? Bool == true {
            do { return try handOver("list", wakes: false) } catch { return ["ok": false, "why": error.localizedDescription] }
        }
        if message["open"] as? Bool == true { openApp() }
        return ["ok": true, "version": Bundle.main.infoDictionary?["CFBundleShortVersionString"] ?? ""]
    }

    private static func openApp() {
        NSWorkspace.shared.openApplication(at: app, configuration: .init())
    }

    private static func handOver(_ request: Any, wakes: Bool) throws -> [String: Any] {
        guard let inbox else { throw CocoaError(.fileNoSuchFile) }
        let files = FileManager.default
        try files.createDirectory(at: inbox, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        let id = UUID().uuidString
        let part = inbox.appendingPathComponent("\(id).ask.part")
        let ask = inbox.appendingPathComponent("\(id).ask"), answer = inbox.appendingPathComponent("\(id).answer")
        let body = try JSONSerialization.data(withJSONObject: request, options: .fragmentsAllowed)
        guard files.createFile(atPath: part.path, contents: body, attributes: [.posixPermissions: 0o600]) else {
            throw CocoaError(.fileWriteUnknown)
        }
        try files.moveItem(at: part, to: ask)
        let began = Date()
        var started = false
        while Date().timeIntervalSince(began) < patience {
            if let data = try? Data(contentsOf: answer) {
                try? files.removeItem(at: answer)
                return try JSONSerialization.jsonObject(with: data) as? [String: Any] ?? [:]
            }
            if !started, Date().timeIntervalSince(began) > asleep, files.fileExists(atPath: ask.path) {
                if !wakes {
                    try? files.removeItem(at: ask)
                    return ["ok": false, "why": "asleep"]
                }
                started = true
                openApp()
            }
            Thread.sleep(forTimeInterval: 0.04)
        }
        try? files.removeItem(at: ask)
        return ["ok": false, "why": "FlowZip didn't answer"]
    }
}
