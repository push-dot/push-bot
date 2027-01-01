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

#if os(iOS)
final class BottomSearch {
    private final class Record {
        weak var controller: UIViewController?
        weak var navigation: UINavigationController?
        var placement: NSKeyValueObservation?
        var open = true
        var activated = false
    }

    private var records: [String: Record] = [:]
    private var presented: ExactElement?

    func element(_ element: ExactElement) {
        switch element.id {
        case "search-presented":
            presented = element
        case "search-old-ios":
            if #available(iOS 26.0, *) {} else if element.isNew { element.click() }
        default:
            break
        }
    }

    func elementEnded(_ element: ExactElement) {
        if element.id == "search-presented" { presented = nil }
    }

    func route(_ route: ExactRoute) {
        let word = route.data[.search] ?? ""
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
        guard #available(iOS 26.0, *) else { return }
        record.controller?.toolbarItems = nil
        hideToolbar(record)
        record.controller?.navigationItem.preferredSearchBarPlacement = .automatic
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
                search.isActive = true
                let coordinator = search.transitionCoordinator
                coordinator?.animate(alongsideTransition: nil) { _ in self?.report(record, key, search) }
                self?.next(record, key) {
                    search.searchBar.searchTextField.becomeFirstResponder()
                    if coordinator == nil { self?.awaitPresented(record, key, search) }
                }
            }
        }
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
