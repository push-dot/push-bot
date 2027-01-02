// A large title page that stood at its top before another page covered it slides back in with the small title and
// opens the large one after the slide.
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
        holdMargin()
        // At the start of a push UIKit takes the page out and puts it in again. That is not the way back.
        if window != nil, top != nil, let controller, controller.navigationController?.topViewController === controller {
            back(again: true)
        }
    }

    /// A tab selected from code has no margins yet when its page comes in, and the large title would stand at the edge.
    private func holdMargin() {
        guard window != nil, let controller, controller.navigationItem.largeTitleDisplayMode == .always,
              let nav = controller.navigationController, nav.systemMinimumLayoutMargins.leading < 1,
              let margin = nav.tabBarController?.systemMinimumLayoutMargins.leading, margin > 0 else { return }
        nav.navigationBar.directionalLayoutMargins.leading = margin
        nav.navigationBar.layoutIfNeeded()
    }

    /// The transition may not exist yet in the turn the page comes back, so one more turn is allowed.
    private func back(again: Bool) {
        if let coordinator = controller?.navigationController?.transitionCoordinator {
            coordinator.animate(alongsideTransition: nil) { [weak self] context in
                if !context.isCancelled { self?.open() }
            }
            return
        }
        DispatchQueue.main.async { [weak self] in
            if again { self?.back(again: false) } else { self?.open() }
        }
    }

    private func open() {
        // A page that is not the shown one keeps `top` for its way back.
        guard let top, window != nil, let controller, let nav = controller.navigationController,
              nav.topViewController === controller else { return }
        self.top = nil
        guard !nav.isNavigationBarHidden, controller.navigationItem.largeTitleDisplayMode == .always,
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
        let grow = {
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
        // Without the animation the title and the page jump about 50 points in one frame.
        if UIAccessibility.isReduceMotionEnabled {
            UIView.performWithoutAnimation(grow)
        } else {
            UIView.animate(withDuration: 0.25, delay: 0, options: [.curveEaseOut, .allowUserInteraction], animations: grow)
        }
    }
}
#endif
