// A tab route's search field in the bottom toolbar. Contract owns the search
// phase and authors the field in the header; Exact projects it into a search
// controller. This hatch places it, activates it and reports the end of the
// opening by a press. The controller's and the bar's delegates stay Exact's.
#if os(iOS)
import UIKit
#endif

enum BottomSearchStep: Equatable {
    case none, prepare, activate, restore, cover, release
}

/// What a route's `data-search` word asks for. Before iOS 26 there is no
/// bottom toolbar search, so the field is only activated.
func bottomSearchStep(word: String, known: Bool, activated: Bool, newOS: Bool) -> BottomSearchStep {
    switch word {
    case "opening": return newOS && !known ? .prepare : .none
    case "open": return !activated ? .activate : newOS ? .restore : .none
    case "covered": return newOS && known ? .cover : .none
    case "": return known ? .release : .none
    default: return .none
    }
}

/// A downward pull closes the keyboard, also where the content is too short to scroll.
func searchDragCloses(x: Double, y: Double) -> Bool { y > 20 && y > abs(x) }

#if os(iOS)
final class DragCloses: NSObject, UIGestureRecognizerDelegate {
    weak var search: UISearchController?
    let pan = UIPanGestureRecognizer()

    override init() {
        super.init()
        pan.cancelsTouchesInView = false
        pan.delegate = self
        pan.addTarget(self, action: #selector(dragged))
    }

    @objc private func dragged() {
        guard pan.state == .changed, let search, search.isActive else { return }
        let move = pan.translation(in: pan.view)
        if searchDragCloses(x: move.x, y: move.y) { search.searchBar.searchTextField.resignFirstResponder() }
    }

    func gestureRecognizer(_: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith _: UIGestureRecognizer) -> Bool { true }
}

/// Exact's search bar delegate without its answer to the X.
final class SingleClose: NSObject, UISearchBarDelegate {
    private weak var inner: UISearchBarDelegate?
    private static let x = #selector(UISearchBarDelegate.searchBarCancelButtonClicked(_:))

    init(_ inner: UISearchBarDelegate) { self.inner = inner }
    override func responds(to selector: Selector!) -> Bool {
        selector != Self.x && (super.responds(to: selector) || inner?.responds(to: selector) == true)
    }
    override func forwardingTarget(for selector: Selector!) -> Any? { inner }
}

final class BottomSearch {
    private final class Record {
        weak var controller: UIViewController?
        weak var navigation: UINavigationController?
        var placement: NSKeyValueObservation?
        var bar: NSKeyValueObservation?
        var away = false
        var atTop = false
        var open = true
        var activated = false
    }

    private var records: [String: Record] = [:]
    private let singles = NSMapTable<UISearchBar, SingleClose>.weakToStrongObjects()
    private let drags = NSMapTable<UIView, DragCloses>.weakToStrongObjects()
    private var presented: ExactElement?
    private var dismissed: ExactElement?

    func element(_ element: ExactElement) {
        switch element.id {
        case "search-presented":
            presented = element
        case "search-dismissed":
            dismissed = element
        case "search-old-ios":
            if #available(iOS 26.0, *) {} else if element.isNew { element.click() }
        default:
            break
        }
    }

    func elementEnded(_ element: ExactElement) {
        if element.id == "search-presented" { presented = nil }
        if element.id == "search-dismissed" { dismissed = nil }
    }

    func route(_ route: ExactRoute) {
        closeOnce(route)
        closeByDrag(route)
        let word = route.data[.search] ?? ""
        keepSheetHeader(route, word: word)
        // The search ends before its field goes: a field taken away during the end dismisses the sheet as well.
        if word == "leave", let search = route.controller.navigationItem.searchController, search.isActive {
            DispatchQueue.main.async { if search.isActive { search.isActive = false } }
        }
        let known = records[route.key]
        known?.open = word == "opening" || word == "open"
        var newOS = false
        if #available(iOS 26.0, *) { newOS = true }
        switch bottomSearchStep(word: word, known: known != nil, activated: known?.activated ?? false, newOS: newOS) {
        case .prepare:
            _ = prepare(route)
        case .activate:
            guard route.controller.navigationItem.searchController != nil else { return }
            let record = known ?? (newOS ? prepare(route) : make(route))
            if newOS { place(record) }
            activate(record, key: route.key)
        case .restore:
            if let known { place(known) }
        case .cover:
            hideToolbar(known)
        case .release:
            ended(route)
        case .none:
            break
        }
    }

    func ended(_ route: ExactRoute) {
        guard let record = records.removeValue(forKey: route.key) else { return }
        record.placement = nil
        record.bar = nil
        guard #available(iOS 26.0, *) else { return }
        record.controller?.toolbarItems = nil
        hideToolbar(record)
        record.controller?.navigationItem.preferredSearchBarPlacement = .automatic
    }

    /// A search inside a presented sheet leaves the sheet's header where it is. A tab route is never presented.
    private func keepSheetHeader(_ route: ExactRoute, word: String) {
        guard word == "" || word == "leave", records[route.key] == nil,
              route.controller.presentingViewController != nil,
              let search = route.controller.navigationItem.searchController,
              search.hidesNavigationBarDuringPresentation else { return }
        search.hidesNavigationBarDuringPresentation = false
    }

    /// The X of the bar closes the search by itself. Exact's delegate closes it a second time, and that second
    /// dismissal takes the sheet under the search with it.
    private func closeOnce(_ route: ExactRoute) {
        guard let bar = route.controller.navigationItem.searchController?.searchBar,
              let delegate = bar.delegate, !(delegate is SingleClose) else { return }
        let single = SingleClose(delegate)
        singles.setObject(single, forKey: bar)
        bar.delegate = single
    }

    private func closeByDrag(_ route: ExactRoute) {
        guard let search = route.controller.navigationItem.searchController, let view = route.controller.view else { return }
        if let drag = drags.object(forKey: view) {
            drag.search = search
            return
        }
        let drag = DragCloses()
        drag.search = search
        view.addGestureRecognizer(drag.pan)
        drags.setObject(drag, forKey: view)
    }

    private func make(_ route: ExactRoute) -> Record {
        let record = Record()
        record.controller = route.controller
        record.navigation = route.navigation?.controller
        records[route.key] = record
        return record
    }

    /// Toolbar, then placement: any other order makes the title jump.
    private func prepare(_ route: ExactRoute) -> Record {
        let record = make(route)
        guard #available(iOS 26.0, *) else { return record }
        if let scroll = route.controller.contentScrollView(for: .top) {
            record.atTop = scroll.contentOffset.y <= 0.5 - scroll.adjustedContentInset.top
        }
        if let bar = record.navigation?.navigationBar { slideOut(bar) }
        place(record)
        record.placement = route.controller.navigationItem.observe(\.preferredSearchBarPlacement) { item, _ in
            if item.preferredSearchBarPlacement != .integrated { item.preferredSearchBarPlacement = .integrated }
        }
        return record
    }

    private func place(_ record: Record) {
        guard #available(iOS 26.0, *), let controller = record.controller else { return }
        UIView.performWithoutAnimation { record.navigation?.setToolbarHidden(false, animated: false) }
        let item = controller.navigationItem
        if item.preferredSearchBarPlacement != .integrated { item.preferredSearchBarPlacement = .integrated }
        if controller.toolbarItems?.first !== item.searchBarPlacementBarButtonItem {
            controller.toolbarItems = [item.searchBarPlacementBarButtonItem]
        }
    }

    private func hideToolbar(_ record: Record?) {
        UIView.performWithoutAnimation { record?.navigation?.setToolbarHidden(true, animated: false) }
    }

    private func activate(_ record: Record, key: String) {
        record.activated = true
        next(record, key) { [weak self] in
            record.navigation?.view.layoutIfNeeded()
            self?.next(record, key) {
                guard let search = record.controller?.navigationItem.searchController else { return }
                record.bar = record.navigation?.navigationBar.layer.observe(\.bounds) { [weak self] layer, _ in
                    let away = layer.bounds.height < 1
                    guard record.away != away else { return }
                    record.away = away
                    if !away, let bar = record.navigation?.navigationBar { self?.slideIn(bar) }
                    DispatchQueue.main.async {
                        guard let self, self.records[key] === record else { return }
                        if away { search.searchBar.searchTextField.becomeFirstResponder() }
                        else if !search.isActive { self.dismissed?.click(); self.openTitle(record) }
                    }
                }
                search.isActive = true
                let coordinator = search.transitionCoordinator
                coordinator?.animate(alongsideTransition: nil) { _ in self?.report(record, key, search) }
                self?.next(record, key) {
                    if coordinator == nil { self?.awaitPresented(record, key, search) }
                }
            }
        }
    }

    /// iOS 26 only fades the round header buttons, and a batch during the opening cuts even that. A picture of the
    /// bar slides up instead while the bar itself is unseen; on the way back the bar slides down.
    private func slideOut(_ bar: UINavigationBar) {
        guard #available(iOS 26.0, *), !UIAccessibility.isReduceMotionEnabled, let host = bar.superview,
              let picture = bar.snapshotView(afterScreenUpdates: false) else { return }
        picture.frame = bar.frame
        picture.isUserInteractionEnabled = false
        host.addSubview(picture)
        let unseen = CABasicAnimation(keyPath: "opacity")
        unseen.fromValue = 0
        unseen.toValue = 0
        unseen.duration = 0.6
        bar.layer.add(unseen, forKey: "search-unseen")
        UIView.animate(withDuration: 0.3, delay: 0, options: .curveEaseInOut) {
            picture.transform = CGAffineTransform(translationX: 0, y: -bar.frame.maxY)
            picture.alpha = 0
        } completion: { _ in picture.removeFromSuperview() }
    }

    /// The large title comes back where it stood open before the search.
    private func openTitle(_ record: Record) {
        guard record.atTop, let controller = record.controller, let nav = record.navigation,
              controller.navigationItem.largeTitleDisplayMode == .always || nav.navigationBar.prefersLargeTitles,
              let scroll = controller.contentScrollView(for: .top) else { return }
        nav.navigationBar.sizeToFit()
        nav.view.layoutIfNeeded()
        scroll.setContentOffset(CGPoint(x: 0, y: -scroll.adjustedContentInset.top), animated: false)
    }

    private func slideIn(_ bar: UINavigationBar) {
        guard #available(iOS 26.0, *), !UIAccessibility.isReduceMotionEnabled else { return }
        bar.layer.removeAnimation(forKey: "search-unseen")
        let down = CABasicAnimation(keyPath: "transform.translation.y")
        down.fromValue = -(bar.frame.minY + 60)
        down.toValue = 0
        down.duration = 0.35
        down.timingFunction = CAMediaTimingFunction(name: .easeOut)
        bar.layer.add(down, forKey: "search-down")
    }

    private func awaitPresented(_ record: Record, _ key: String, _ search: UISearchController) {
        next(record, key) { [weak self] in
            if search.isBeingPresented {
                self?.awaitPresented(record, key, search)
            } else {
                self?.report(record, key, search)
            }
        }
    }

    private func report(_ record: Record, _ key: String, _ search: UISearchController) {
        guard records[key] === record, record.open, search.isActive else { return }
        presented?.click()
    }

    private func next(_ record: Record, _ key: String, _ work: @escaping () -> Void) {
        DispatchQueue.main.async { [weak self] in
            guard self?.records[key] === record, record.open else { return }
            work()
        }
    }
}
#endif
