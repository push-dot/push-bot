// A large title stands about 8 points under the header buttons. UIKit lays the title at the bottom of an area
// made for 34 points, so a smaller title is raised by its baseline and the page follows by the safe area.
#if os(iOS)
import UIKit
#endif

/// 12 points at a 26 point title, 4 at 34.
func largeTitleLift(fontSize: Double) -> Double { max(0, 12 - (fontSize - 26)) }

#if os(iOS)
final class LargeTitle {
    private typealias Path = ReferenceWritableKeyPath<UINavigationItem, UINavigationBarAppearance?>
    private static let appearances: [Path] = [
        \.standardAppearance, \.compactAppearance, \.scrollEdgeAppearance, \.compactScrollEdgeAppearance
    ]
    /// What this hatch took off each controller's top safe area. Exact keeps its own part of the inset.
    private let raised = NSMapTable<UIViewController, NSNumber>.weakToStrongObjects()

    private final class Watch {
        let seen: [NSKeyValueObservation]
        init(_ seen: [NSKeyValueObservation]) { self.seen = seen }
    }
    private let watched = NSMapTable<UIViewController, Watch>.weakToStrongObjects()
    private var applying = false

    func route(_ route: ExactRoute) {
        apply(route.controller)
        watch(route.controller)
        if route.controller.navigationItem.largeTitleDisplayMode == .always { TitleReturn.watch(route.controller) }
    }

    /// Exact paints again after the hatch and after a transition. The lift goes back in the same turn, before a
    /// frame is drawn.
    private func watch(_ controller: UIViewController) {
        guard raised.object(forKey: controller) != nil, watched.object(forKey: controller) == nil else { return }
        let item = controller.navigationItem
        let seen = Self.appearances.map { path in
            item.observe(path) { [weak self, weak controller] _, _ in
                if let controller { self?.apply(controller) }
            }
        }
        watched.setObject(Watch(seen), forKey: controller)
    }

    private func apply(_ controller: UIViewController) {
        guard !applying else { return }
        let item = controller.navigationItem
        let large = item.largeTitleDisplayMode == .always
        let before = raised.object(forKey: controller)?.doubleValue
        guard large || before != nil else { return }
        applying = true
        defer { applying = false }
        var top = 0.0
        for (index, path) in Self.appearances.enumerated() {
            guard let appearance = item[keyPath: path] else { continue }
            let font = appearance.largeTitleTextAttributes[.font] as? UIFont
            let lift = large ? largeTitleLift(fontSize: Double(font?.pointSize ?? 34)) : 0
            top = max(top, lift)
            let now = (appearance.largeTitleTextAttributes[.baselineOffset] as? NSNumber)?.doubleValue ?? 0
            // Exact drops an edit that equals what the slot would inherit, so each slot gets its own value, a
            // thousandth of a point apart.
            let wanted = lift == 0 ? 0 : lift + Double(index) * 0.001
            guard now != wanted else { continue }
            let copy = appearance.copy()
            copy.largeTitleTextAttributes[.baselineOffset] = wanted == 0 ? nil : NSNumber(value: wanted)
            item[keyPath: path] = copy
        }
        let was = before ?? 0
        if top != was { controller.additionalSafeAreaInsets.top += CGFloat(was - top) }
        if large { raised.setObject(NSNumber(value: top), forKey: controller) } else { raised.removeObject(forKey: controller) }
    }
}
#endif
