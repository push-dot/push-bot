// A large title page that stood at its top before another page covered it stands there again after the way back.
// Exact keeps such a page at the start of the pushed page's smaller bar, which UIKit takes for a scrolled page.
#if os(iOS)
import UIKit

/// A probe without size in the page's view: its window says when the page leaves and comes back.
final class TitleReturn: UIView {
    private weak var controller: UIViewController?
    /// The adjusted top inset of a page that left at its top.
    private var top: CGFloat?

    static func watch(_ controller: UIViewController) {
        guard let view = controller.view, !view.subviews.contains(where: { $0 is TitleReturn }) else { return }
        let probe = TitleReturn(frame: .zero)
        probe.controller = controller
        probe.isHidden = true
        probe.isUserInteractionEnabled = false
        probe.isAccessibilityElement = false
        view.insertSubview(probe, at: 0)
    }

    private var scroll: UIScrollView? { controller?.contentScrollView(for: .top) }

    override func willMove(toWindow newWindow: UIWindow?) {
        super.willMove(toWindow: newWindow)
        // A kept `top` is the cancelled swipe: the page leaves again while its title is still small.
        guard newWindow == nil, window != nil, top == nil, let scroll,
              scroll.contentOffset.y <= 0.5 - scroll.adjustedContentInset.top else { return }
        top = scroll.adjustedContentInset.top
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window != nil, top != nil { back(again: true) }
    }

    /// The transition may not exist yet in the turn the page comes back, so one more turn is allowed.
    private func back(again: Bool) {
        if let coordinator = controller?.navigationController?.transitionCoordinator {
            coordinator.animate(alongsideTransition: { [weak self] _ in self?.hold() }, completion: { [weak self] context in
                if !context.isCancelled { self?.open() }
            })
            return
        }
        DispatchQueue.main.async { [weak self] in
            if again { self?.back(again: false) } else { self?.open() }
        }
    }

    /// The page slides in where it will stand.
    private func hold() {
        guard let top, let scroll, !scroll.isTracking, scroll.contentOffset.y > 0.5 - top else { return }
        UIView.performWithoutAnimation { scroll.contentOffset.y = -top }
    }

    private func open() {
        let was = top
        top = nil
        guard let top = was, window != nil, let controller, let nav = controller.navigationController,
              nav.topViewController === controller, !nav.isNavigationBarHidden,
              controller.navigationItem.largeTitleDisplayMode == .always,
              controller.navigationItem.searchController?.isActive != true,
              let scroll, !scroll.isTracking, !scroll.isDragging, !scroll.isDecelerating,
              scroll.contentOffset.y <= 0.5 - scroll.adjustedContentInset.top else { return }
        if scroll.adjustedContentInset.top >= top - 1 {
            if abs(scroll.contentOffset.y + scroll.adjustedContentInset.top) > 0.5 {
                scroll.contentOffset.y = -scroll.adjustedContentInset.top
            }
            return
        }
        // The bar came back collapsed. Pull the page down until the bar stops growing, as Exact's restAtTop does.
        UIView.performWithoutAnimation {
            for _ in 0..<4 {
                let before = scroll.adjustedContentInset.top
                scroll.contentOffset.y = -before - nav.navigationBar.frame.height
                nav.navigationBar.setNeedsLayout()
                nav.view.setNeedsLayout()
                nav.navigationBar.layoutIfNeeded()
                nav.view.layoutIfNeeded()
                if scroll.adjustedContentInset.top <= before + 0.5 { break }
            }
            scroll.contentOffset.y = -scroll.adjustedContentInset.top
        }
    }
}
#endif
