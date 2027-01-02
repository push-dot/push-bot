// A tab route's search field in the bottom toolbar. Contract owns the search
// phase and authors the field in the header; Exact projects it into a search
// controller. This hatch places it, activates it and reports the end of the
// opening by a press. The controller's and the bar's delegates stay Exact's.
#if os(iOS)
import UIKit
#endif

enum BottomSearchStep: Equatable {
    case none, prepare, activate, restore, close, cover, release
}

/// What a route's `data-search` word asks for. Before iOS 26 there is no
/// bottom toolbar search, so the field is only activated. "sheet" (a modal page) asks for no step.
func bottomSearchStep(word: String, known: Bool, activated: Bool, newOS: Bool) -> BottomSearchStep {
    switch word {
    case "opening": return newOS && !known ? .prepare : .none
    case "open": return !activated ? .activate : newOS ? .restore : .none
    case "closing": return newOS && activated ? .close : .none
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

/// Exact's search bar delegate with the app's own answer to the X in place of Exact's.
final class SingleClose: NSObject, UISearchBarDelegate {
    private weak var inner: UISearchBarDelegate?
    private let close: () -> Void

    init(_ inner: UISearchBarDelegate, close: @escaping () -> Void) {
        self.inner = inner
        self.close = close
    }
    override func responds(to selector: Selector!) -> Bool {
        super.responds(to: selector) || inner?.responds(to: selector) == true
    }
    override func forwardingTarget(for selector: Selector!) -> Any? { inner }
    func searchBarCancelButtonClicked(_: UISearchBar) { close() }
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
        weak var title: UIView?
        var large = false
        var hold: ListHold?
        var cover: UIView?
        var covered = false
        var closing = false
    }

    /// The height of the bar's button row; the large title stands below it.
    private static let buttonRow: CGFloat = 54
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
        case .close:
            if let known, let search = route.controller.navigationItem.searchController {
                known.closing = true
                closeNow(known, search)
                pageBack(known)
            }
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
        record.cover?.removeFromSuperview()
        record.cover = nil
        record.hold?.end()
        record.hold = nil
        guard #available(iOS 26.0, *) else { return }
        record.controller?.toolbarItems = nil
        hideToolbar(record)
        record.controller?.navigationItem.preferredSearchBarPlacement = .automatic
    }

    /// A search inside a presented sheet leaves the sheet's header where it is. The page says it is a sheet from its
    /// first build, before UIKit knows who presents it.
    private func keepSheetHeader(_ route: ExactRoute, word: String) {
        guard word == "sheet" || word == "leave", records[route.key] == nil,
              let search = route.controller.navigationItem.searchController,
              search.hidesNavigationBarDuringPresentation else { return }
        search.hidesNavigationBarDuringPresentation = false
    }

    /// The X of the bar closes the search by itself. Exact's delegate closes it a second time, and that second
    /// dismissal takes the sheet under the search with it.
    private func closeOnce(_ route: ExactRoute) {
        guard let bar = route.controller.navigationItem.searchController?.searchBar,
              let delegate = bar.delegate, !(delegate is SingleClose) else { return }
        let key = route.key
        let single = SingleClose(delegate) { [weak self, weak bar, weak controller = route.controller] in
            guard #available(iOS 26.0, *), let record = self?.records[key], record.activated,
                  let search = record.controller?.navigationItem.searchController, search.searchBar === bar else {
                if #available(iOS 26.0, *) { self?.closeSheet(bar, controller) }
                return
            }
            self?.closeNow(record, search)
        }
        singles.setObject(single, forKey: bar)
        bar.delegate = single
    }

    /// Field, keyboard bar and results go at once. A search already on its way out is not dismissed again:
    /// the second dismissal would take a sheet with it.
    private func closeNow(_ record: Record, _ search: UISearchController) {
        record.hold?.end()
        record.hold = nil
        cover(record)
        UIView.performWithoutAnimation {
            search.searchBar.searchTextField.resignFirstResponder()
            hideToolbar(record)
            if search.isActive && !search.isBeingDismissed { search.isActive = false }
            record.navigation?.view.layoutIfNeeded()
        }
    }

    /// The last picture of the page stays until title, tabs and list are back together.
    private func cover(_ record: Record) {
        guard record.large, !record.covered, let view = record.controller?.view,
              let bar = record.navigation?.navigationBar, let host = bar.superview,
              let picture = view.snapshotView(afterScreenUpdates: false) else { return }
        record.covered = true
        picture.frame = view.convert(view.bounds, to: host)
        picture.isUserInteractionEnabled = false
        host.insertSubview(picture, belowSubview: bar)
        record.cover = picture
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) {
            record.cover?.removeFromSuperview()
            record.cover = nil
        }
    }

    private func pageBack(_ record: Record) {
        guard record.closing, !record.away, record.cover != nil else { return }
        DispatchQueue.main.async { [weak self] in
            self?.openTitle(record)
            record.cover?.removeFromSuperview()
            record.cover = nil
        }
    }

    /// UIKit closes this search itself. A second dismissal would take the sheet with it, so the one it does only
    /// runs without animation.
    private func closeSheet(_ bar: UISearchBar?, _ controller: UIViewController?) {
        guard let bar, let controller, controller.presentingViewController != nil,
              !records.values.contains(where: { $0.controller === controller }),
              let search = controller.navigationItem.searchController, search.searchBar === bar else { return }
        UIView.performWithoutAnimation { _ = bar.searchTextField.resignFirstResponder() }
        UIView.setAnimationsEnabled(false)
        DispatchQueue.main.async { [weak controller] in
            if let view = controller?.navigationController?.view {
                view.layoutIfNeeded()
                if search.isBeingDismissed {
                    let bar = controller?.navigationController?.navigationBar.layer
                    settle(view.layer, sparing: bar)
                    if let container = search.presentationController?.containerView {
                        settle(container.layer, sparing: bar)
                    }
                }
            }
            DispatchQueue.main.async { UIView.setAnimationsEnabled(true) }
        }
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
            record.title = largeTitleView(in: scroll, of: route.controller)
            record.large = record.title != nil
        }
        if let bar = record.navigation?.navigationBar { slideOut(bar, title: record.title) }
        if record.large, let scroll = route.controller.contentScrollView(for: .top) {
            record.hold = ListHold(scroll)
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.8) {
                record.hold?.end()
                record.hold = nil
            }
        }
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
                    if !away, let bar = record.navigation?.navigationBar { self?.slideIn(bar, title: record.title) }
                    DispatchQueue.main.async {
                        guard let self, self.records[key] === record else { return }
                        if away { search.searchBar.searchTextField.becomeFirstResponder() }
                        else if !search.isActive { self.dismissed?.click(); self.openTitle(record); self.pageBack(record) }
                    }
                }
                search.isActive = true
                record.hold?.keep()
                let coordinator = search.transitionCoordinator
                coordinator?.animate(alongsideTransition: nil) { _ in self?.report(record, key, search) }
                self?.next(record, key) {
                    record.hold?.keep()
                    if coordinator == nil { self?.awaitPresented(record, key, search) }
                }
            }
        }
    }

    /// iOS 26 only fades the round header buttons, and a batch during the opening cuts even that. A picture of the
    /// button row slides up instead while the bar itself is unseen, so the large title goes with the page.
    /// The large title stands in the page's scroll view, so it is hidden by itself.
    private func slideOut(_ bar: UINavigationBar, title: UIView?) {
        let row = CGRect(x: 0, y: 0, width: bar.bounds.width, height: min(Self.buttonRow, bar.bounds.height))
        guard #available(iOS 26.0, *), let host = bar.superview,
              let picture = bar.resizableSnapshotView(from: row, afterScreenUpdates: false, withCapInsets: .zero) else { return }
        picture.frame = CGRect(origin: bar.frame.origin, size: row.size)
        picture.isUserInteractionEnabled = false
        host.addSubview(picture)
        let unseen = CABasicAnimation(keyPath: "opacity")
        unseen.fromValue = 0
        unseen.toValue = 0
        unseen.duration = 0.6
        bar.layer.add(unseen, forKey: "search-unseen")
        title?.layer.add(unseen, forKey: "search-unseen")
        let still = UIAccessibility.isReduceMotionEnabled
        UIView.animate(withDuration: 0.3, delay: 0, options: .curveEaseInOut) {
            if !still { picture.transform = CGAffineTransform(translationX: 0, y: -(bar.frame.minY + row.height)) }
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

    /// The title and the page are back at once; only the buttons fade in on their way down.
    private func slideIn(_ bar: UINavigationBar, title: UIView?) {
        guard #available(iOS 26.0, *) else { return }
        bar.layer.removeAnimation(forKey: "search-unseen")
        title?.layer.removeAnimation(forKey: "search-unseen")
        bar.layoutIfNeeded()
        let row = bar.subviews.filter { !$0.isHidden && $0.frame.height > 0 && $0.frame.maxY <= Self.buttonRow }
        let fade = CABasicAnimation(keyPath: "opacity")
        fade.fromValue = 0
        fade.toValue = 1
        let down = CABasicAnimation(keyPath: "transform.translation.y")
        down.fromValue = -(bar.frame.minY + 60)
        down.toValue = 0
        let group = CAAnimationGroup()
        group.animations = UIAccessibility.isReduceMotionEnabled ? [fade] : [fade, down]
        group.duration = 0.35
        group.timingFunction = CAMediaTimingFunction(name: .easeOut)
        for view in row.isEmpty ? [bar] : row { view.layer.add(group, forKey: "search-down") }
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
        let current = records[key] === record && record.open && search.isActive
        record.hold?.end()
        record.hold = nil
        if current { presented?.click() }
    }

    private func next(_ record: Record, _ key: String, _ work: @escaping () -> Void) {
        DispatchQueue.main.async { [weak self] in
            guard self?.records[key] === record, record.open else { return }
            work()
        }
    }
}
#endif
