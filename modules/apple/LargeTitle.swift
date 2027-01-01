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

    func route(_ route: ExactRoute) {
        apply(route.controller)
        // Exact paints a new route's title after the hatch.
        DispatchQueue.main.async { [weak self, weak controller = route.controller] in
            if let controller { self?.apply(controller) }
        }
    }

    private func apply(_ controller: UIViewController) {
        let item = controller.navigationItem
        let large = item.largeTitleDisplayMode == .always
        let before = raised.object(forKey: controller)?.doubleValue
        guard large || before != nil else { return }
        var top = 0.0
        for path in Self.appearances {
            guard let appearance = item[keyPath: path] else { continue }
            let font = appearance.largeTitleTextAttributes[.font] as? UIFont
            let lift = large ? largeTitleLift(fontSize: Double(font?.pointSize ?? 34)) : 0
            top = max(top, lift)
            let now = (appearance.largeTitleTextAttributes[.baselineOffset] as? NSNumber)?.doubleValue ?? 0
            guard now != lift else { continue }
            let copy = appearance.copy()
            copy.largeTitleTextAttributes[.baselineOffset] = lift == 0 ? nil : NSNumber(value: lift)
            item[keyPath: path] = copy
        }
        let was = before ?? 0
        if top != was { controller.additionalSafeAreaInsets.top += CGFloat(was - top) }
        if large { raised.setObject(NSNumber(value: top), forKey: controller) } else { raised.removeObject(forKey: controller) }
    }
}
#endif
