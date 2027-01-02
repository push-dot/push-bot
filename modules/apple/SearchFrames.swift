// What is seen while UIKit opens or closes a search: the list held in place, the large title found and animations
// ended.
#if os(iOS)
import UIKit

/// Keeps a page's list at its final place while UIKit moves it there. The model goes its own way; what is seen stands.
final class ListHold {
    private static let key = "search-place"
    private weak var scroll: UIScrollView?
    private let place: CGFloat
    private var seen: NSKeyValueObservation?

    init?(_ scroll: UIScrollView) {
        guard let window = scroll.window else { return nil }
        self.scroll = scroll
        place = max(scroll.contentOffset.y, -window.safeAreaInsets.top)
        keep()
        seen = scroll.layer.observe(\.bounds) { [weak self] _, _ in self?.keep() }
    }

    func keep() {
        guard let layer = scroll?.layer else { return }
        clear(layer)
        let left = place - layer.bounds.origin.y
        guard abs(left) > 0.5 else { return }
        let still = CABasicAnimation(keyPath: "bounds.origin.y")
        still.isAdditive = true
        still.fromValue = left
        still.toValue = left
        still.duration = 0.8
        layer.add(still, forKey: Self.key)
    }

    func end() {
        seen = nil
        if let layer = scroll?.layer { clear(layer) }
    }

    private func clear(_ layer: CALayer) {
        for key in layer.animationKeys() ?? [] where key == Self.key || key.hasPrefix("bounds") { layer.removeAnimation(forKey: key) }
    }
}

/// iOS 26 draws the large title inside the page's scroll view, above its content.
func largeTitleView(in scroll: UIScrollView, of controller: UIViewController) -> UIView? {
    guard let title = controller.navigationItem.title, !title.isEmpty else { return nil }
    return scroll.subviews.first { view in
        view.frame.minY < 0 && view.subviews.contains { ($0 as? UILabel)?.text == title }
    }
}

/// iOS 26 holds the glass behind a bar button with animations that last without end; those and the bar stay.
func settle(_ layer: CALayer, sparing bar: CALayer?) {
    if layer === bar { return }
    for key in layer.animationKeys() ?? [] where (layer.animation(forKey: key)?.duration ?? 0) <= 5 {
        layer.removeAnimation(forKey: key)
    }
    layer.sublayers?.forEach { settle($0, sparing: bar) }
}
#endif
