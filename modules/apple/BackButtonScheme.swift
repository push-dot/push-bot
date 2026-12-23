#if os(iOS)
import UIKit

/// UIKit keeps the back item it made for the old colour scheme. When the
/// window's scheme changes, hide and restore the top route's back button so
/// UIKit builds it again with the new traits. The page, its stack and its
/// title stay as they are.
@MainActor
final class BackButtonScheme {
    private let context: ExactModuleContext
    private var navigations = NSHashTable<UINavigationController>.weakObjects()
    private weak var hostWindow: UIWindow?
    private weak var registeredWindow: UIWindow?
    private var traitToken: (any UITraitChangeRegistration)?
    private var generation = 0

    init(context: ExactModuleContext) {
        self.context = context
    }

    func window(_ window: ExactWindow) {
        hostWindow = window.window
        attachWindow()
    }

    func element() {
        attachWindow()
    }

    func navigation(_ navigation: ExactNavigation) {
        navigations.add(navigation.controller)
        attachWindow()
    }

    func route(_ route: ExactRoute) {
        if let navigation = route.navigation?.controller ?? route.controller.navigationController {
            navigations.add(navigation)
        }
        attachWindow()
    }

    func tabs(_ tabs: ExactTabs) {
        for case let navigation as UINavigationController in tabs.controller.viewControllers ?? [] {
            navigations.add(navigation)
        }
        attachWindow()
    }

    private func attachWindow() {
        let found = hostWindow ?? (context.sessionView as? UIView)?.window
        guard let found, found !== registeredWindow || traitToken == nil else { return }
        if let traitToken {
            registeredWindow?.unregisterForTraitChanges(traitToken)
            self.traitToken = nil
        }
        hostWindow = found
        registeredWindow = found
        traitToken = found.registerForTraitChanges([UITraitUserInterfaceStyle.self]) { [weak self] (window: UIWindow, previous: UITraitCollection) in
            guard let self, previous.userInterfaceStyle != window.traitCollection.userInterfaceStyle else { return }
            self.generation += 1
            let generation = self.generation
            DispatchQueue.main.async {
                guard self.generation == generation else { return }
                self.rebuildBackButtons()
            }
        }
    }

    private func rebuildBackButtons() {
        var seen = Set(navigations.allObjects)
        func walk(_ controller: UIViewController?) {
            guard let controller else { return }
            if let navigation = controller as? UINavigationController { seen.insert(navigation) }
            for child in controller.children { walk(child) }
            walk(controller.presentedViewController)
        }
        walk(hostWindow?.rootViewController)
        for navigation in seen where navigation.viewControllers.count > 1 {
            rebuild(navigation)
        }
    }

    private func rebuild(_ navigation: UINavigationController) {
        guard let item = navigation.topViewController?.navigationItem, !item.hidesBackButton else { return }
        let apply = {
            UIView.performWithoutAnimation {
                item.setHidesBackButton(true, animated: false)
                navigation.navigationBar.layoutIfNeeded()
                item.setHidesBackButton(false, animated: false)
                navigation.navigationBar.layoutIfNeeded()
            }
        }
        if let transition = navigation.transitionCoordinator {
            if !transition.animate(alongsideTransition: nil, completion: { _ in apply() }) { apply() }
        } else {
            apply()
        }
    }

    func destroy() {
        generation += 1
        if let traitToken {
            registeredWindow?.unregisterForTraitChanges(traitToken)
            self.traitToken = nil
        }
        navigations.removeAllObjects()
        hostWindow = nil
        registeredWindow = nil
    }
}
#endif
