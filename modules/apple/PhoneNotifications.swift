// The framework registers once per start and keeps the token it got, so after a sign-out in the same start
// nothing would ask iOS again. This asks for no notifications at sign-out and registers at the next sign-in.
#if os(iOS)
import UIKit
#endif

enum PhoneNotifications {
    #if os(iOS)
    @MainActor private static var stopped = false
    #endif

    static func took(_ request: [String: Any], reply: ExactReply) -> Bool {
        guard request["op"] as? String == "notifications" else { return false }
        set(on: request["on"] as? Bool ?? false)
        reply.send(["ok": true])
        return true
    }

    private static func set(on: Bool) {
        #if os(iOS)
        DispatchQueue.main.async {
            if !on {
                UIApplication.shared.unregisterForRemoteNotifications()
                stopped = true
            } else if stopped {
                stopped = false
                UIApplication.shared.registerForRemoteNotifications()
            }
        }
        #endif
    }
}
