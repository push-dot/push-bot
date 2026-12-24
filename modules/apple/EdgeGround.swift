#if os(iOS)
import UIKit

/// iOS 26 keeps a bar's old look over a hard scroll edge until a finger scrolls,
/// unless the scroll view has a background of its own. Exact paints a node's
/// `background-color` on its layer only, so the scroll view is coloured here.
/// The scroll view is there at `element(_:)`: Exact makes it while the batch
/// applies, and a page's scroll or list never waits for one.
@MainActor
enum EdgeGround {
    private static var said = false

    static func element(_ element: ExactElement, context: ExactModuleContext) {
        guard element.hatch == .edgeGround else { return }
        guard let scroll = element.platform as? UIScrollView, let view = element.view else {
            #if DEBUG
            if !said {
                said = true
                context.diagnostics.log("edge-ground: #\(element.id) has no scroll view")
            }
            #endif
            return
        }
        let ground = element.data[.ground] == "push.bg2" ? "push.bg2" : "push.bg"
        scroll.backgroundColor = ExactForma(view).color(ExactFormaToken(ground), fallback: .systemBackground)
        element.reusable = true
    }

    static func elementEnded(_ element: ExactElement) {
        guard element.hatch == .edgeGround else { return }
        (element.platform as? UIScrollView)?.backgroundColor = .clear
    }
}
#endif
