// Chat home drawer: Contract owns `drawerOpen` and the panel's authored
// position. This hatch moves the tab container's sublayers, the dim and the
// panel's sublayers, and presses authored buttons. It never writes the frame,
// transform, alpha or hidden state of a view Exact owns.
#if os(iOS)
import UIKit
#endif

final class AppHatches: ExactModule {
    #if os(iOS)
    private lazy var drawer = DrawerDriver(context: context)
    private var backButtons: BackButtonScheme?
    @MainActor private func backButtonScheme() -> BackButtonScheme {
        if backButtons == nil { backButtons = BackButtonScheme(context: context) }
        return backButtons!
    }
    override func element(_ element: ExactElement) {
        drawer.element(element)
        MainActor.assumeIsolated { backButtonScheme().element() }
    }
    override func elementEnded(_ element: ExactElement) { drawer.elementEnded(element) }
    override func navigation(_ navigation: ExactNavigation) { MainActor.assumeIsolated { backButtonScheme().navigation(navigation) } }
    override func route(_ route: ExactRoute) { MainActor.assumeIsolated { backButtonScheme().route(route) } }
    override func tabs(_ tabs: ExactTabs) {
        drawer.tabs(tabs)
        MainActor.assumeIsolated { backButtonScheme().tabs(tabs) }
    }
    override func window(_ window: ExactWindow) {
        drawer.window(window)
        MainActor.assumeIsolated { backButtonScheme().window(window) }
    }
    override func destroy() {
        drawer.destroy()
        MainActor.assumeIsolated {
            backButtons?.destroy()
            backButtons = nil
        }
    }
    #endif
    private lazy var scanReader = ScanReader(context: context)
    override func later(_ request: [String: Any], reply: ExactReply) {
        scanReader.later(request, reply: reply)
    }
}

let exactModule: ExactModule.Type = AppHatches.self

#if os(iOS)
final class DrawerDriver: NSObject, UIGestureRecognizerDelegate {
    private let context: ExactModuleContext
    private weak var tabController: UITabBarController?
    private weak var tabsView: UIView?
    private weak var panel: UIView?
    private weak var dim: UIView?
    private weak var hostWindow: UIWindow?
    private var panelElement: ExactElement?
    private var openElement: ExactElement?
    private var closeElement: ExactElement?
    private var chatElement: ExactElement?
    private var backgroundElement: ExactElement?
    private var scrimElement: ExactElement?
    private var corner: CornerCutoutsView?
    private var reduceMotionObserver: NSObjectProtocol?
    private var edge: UIScreenEdgePanGestureRecognizer?
    private var dimPan: UIPanGestureRecognizer?
    private var frameTicket: ExactTicket?
    private var progress: CGFloat = 0
    private var target: CGFloat = 0
    private var dragStart: CGFloat = 0
    private var dragging = false
    private var dataHome = false
    private var authoredOpen = false
    private var closeRequested = false
    private var lastWindowSize: CGSize?
    private var searchPending = false
    private var springStart: CGFloat = 0
    private var springTarget: CGFloat = 0
    private var springStartTime: Double = 0
    private var springVelocity: CGFloat = 0
    private var springLinear = false
    private let threshold: CGFloat = 300
    private let springW: Double = 18

    init(context: ExactModuleContext) {
        self.context = context
        super.init()
        reduceMotionObserver = NotificationCenter.default.addObserver(
            forName: UIAccessibility.reduceMotionStatusDidChangeNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            guard let self else { return }
            self.apply(self.progress)
        }
    }

    deinit {
        if let reduceMotionObserver { NotificationCenter.default.removeObserver(reduceMotionObserver) }
    }

    private var drawerWidth: CGFloat {
        if let width = panel?.bounds.width, width > 0 { return width }
        let width = tabsView?.bounds.width ?? panel?.superview?.bounds.width
            ?? tabsView?.window?.screen.bounds.width ?? 390
        return min(width * 0.8, 320)
    }

    private var hasLiveController: Bool {
        guard let tabController, let tabsView, tabController.viewIfLoaded === tabsView else { return false }
        return tabsView.window != nil
    }

    func element(_ element: ExactElement) {
        switch element.id {
        case "home-drawer":
            panelElement = element
            if panel !== element.view {
                panel = element.view
            }
            dataHome = element.data[.home] == "true"
            let open = element.data[.drawer] == "open"
            let wasOpen = authoredOpen
            authoredOpen = open
            if open { installEscape() } else { clearEscape() }
            if !hasLiveController { scheduleSearch() }
            if open {
                if !wasOpen {
                    closeRequested = false
                    context.diagnostics.log("drawer: open target")
                }
                ensureController(logIfMissing: !wasOpen)
            }
            if let edge { element.owns(recognizer: edge, "left edge opens the drawer") }
            let wanted: CGFloat = open ? 1 : 0
            if element.isNew {
                stopAnimation()
                target = wanted
                progress = wanted
                apply(progress)
                logRest()
            } else {
                switch drawerHomeLoss(
                    dataHome: dataHome,
                    authoredOpen: open,
                    progress: Double(progress),
                    target: Double(target)
                ) {
                case .snapClosed:
                    closeFromHost()
                case .animateClosed:
                    dragging = false
                    animate(to: 0)
                case .none:
                    if !dragging {
                        if wanted != target {
                            animate(to: wanted)
                        } else if frameTicket == nil {
                            apply(progress)
                        }
                    }
                }
            }
            // The authored jump and our shift change in the same turn.
            apply(progress)
            if !wasOpen && open { focusFirstRow() }
            if wasOpen && !open { focusOpenButton() }
        case "home-drawer-bg":
            backgroundElement = element
            corner?.cutColor = panelColor
        case "home-drawer-scrim":
            scrimElement = element
            dim?.backgroundColor = scrimColor ?? UIColor.black.withAlphaComponent(0.4)
        case "home-drawer-open": openElement = element
        case "home-drawer-close": closeElement = element
        case "home-drawer-chat": chatElement = element
        default: break
        }
    }

    func elementEnded(_ element: ExactElement) {
        if element === openElement { openElement = nil }
        if element === closeElement { closeElement = nil }
        if element === chatElement { chatElement = nil }
        if element === backgroundElement { backgroundElement = nil }
        if element === scrimElement { scrimElement = nil }
        guard element === panelElement else { return }
        clearEscape()
        removeCorner()
        stopAnimation()
        dragging = false
        target = 0
        progress = 0
        removeDim()
        panel?.layer.sublayerTransform = CATransform3DIdentity
        panel?.isHidden = false
        panel = nil
        panelElement = nil
        scrimElement = nil
        authoredOpen = false
        closeRequested = false
        dataHome = false
    }

    /// The drawer background Exact paints on the inner column's layer
    /// (`applyBoxLayer`), already resolved for the app's theme.
    private var panelColor: UIColor? {
        backgroundElement?.view?.layer.backgroundColor.map { UIColor(cgColor: $0) }
    }

    /// The theme's scrim (`push.scrim`), already resolved for the app's theme.
    private var scrimColor: UIColor? {
        scrimElement?.view?.layer.backgroundColor.map { UIColor(cgColor: $0) }
    }

    private func installEscape() {
        guard let panel else { return }
        if #available(iOS 17.0, *) {
            panel.accessibilityPerformEscapeBlock = { [weak self] in
                guard let self, self.authoredOpen, !self.closeRequested else { return false }
                self.closeRequested = true
                self.settle(open: false, velocity: 0)
                return true
            }
        }
    }

    private func clearEscape() {
        if #available(iOS 17.0, *) {
            panel?.accessibilityPerformEscapeBlock = nil
        }
    }

    private func focusFirstRow() {
        DispatchQueue.main.async { [weak self] in
            guard let self, self.authoredOpen, let view = self.chatElement?.view else { return }
            UIAccessibility.post(notification: .layoutChanged, argument: view)
        }
    }

    private func focusOpenButton() {
        DispatchQueue.main.async { [weak self] in
            guard let self, !self.authoredOpen, self.dataHome, let view = self.openElement?.view else { return }
            UIAccessibility.post(notification: .layoutChanged, argument: view)
        }
    }

    private func ensureCorner() {
        guard let tabsView else { return }
        let view: CornerCutoutsView
        if let existing = corner {
            view = existing
        } else {
            view = CornerCutoutsView()
            corner = view
        }
        if view.superview !== tabsView { tabsView.addSubview(view) }
        view.layer.zPosition = 1001
        view.isUserInteractionEnabled = false
        view.cutColor = panelColor
        view.onTraitChange = { [weak self] in
            DispatchQueue.main.async { [weak self] in
                guard let self else { return }
                self.corner?.cutColor = self.panelColor
                self.dim?.backgroundColor = self.scrimColor ?? UIColor.black.withAlphaComponent(0.4)
            }
        }
    }

    private func removeCorner() {
        corner?.removeFromSuperview()
        corner = nil
    }

    private func updateCorner(_ p: CGFloat) {
        guard !UIAccessibility.isReduceMotionEnabled else {
            removeCorner()
            return
        }
        guard p > 0.001, let tabsView else {
            corner?.isHidden = true
            return
        }
        ensureCorner()
        guard let corner else { return }
        corner.isHidden = false
        corner.frame = CGRect(x: 0, y: 0, width: 32, height: tabsView.bounds.height)
        corner.radius = 32 * p
        corner.cutColor = panelColor
    }

    private func layoutCorner() {
        guard let corner, let tabsView else { return }
        corner.frame = CGRect(x: 0, y: 0, width: 32, height: tabsView.bounds.height)
    }

    func tabs(_ tabs: ExactTabs) {
        let controller = tabs.controller
        guard let view = controller.view else { return }
        context.diagnostics.log("drawer: tabs hook \(type(of: view))")
        stopAnimation()
        if tabsView !== view {
            removeDim()
            tabsView?.layer.sublayerTransform = CATransform3DIdentity
        }
        setup(controller)
        apply(progress)
        layoutCorner()
    }

    func window(_ window: ExactWindow) {
        hostWindow = window.window
        let size = window.frame.size
        let resized = lastWindowSize != nil && lastWindowSize != size
        lastWindowSize = size
        layoutCorner()
        if !hasLiveController { scheduleSearch() }
        guard !window.isNew, resized else { return }
        guard target > 0 || frameTicket != nil || dragging else { return }
        closeFromHost(logWindow: true)
    }

    func destroy() {
        clearEscape()
        if let reduceMotionObserver {
            NotificationCenter.default.removeObserver(reduceMotionObserver)
            self.reduceMotionObserver = nil
        }
        removeCorner()
        stopAnimation()
        target = 0
        progress = 0
        removeEdge()
        removeDim()
        tabsView?.layer.sublayerTransform = CATransform3DIdentity
        panel?.layer.sublayerTransform = CATransform3DIdentity
        panel?.isHidden = false
        panel = nil
        panelElement = nil
        openElement = nil
        closeElement = nil
        chatElement = nil
        backgroundElement = nil
        scrimElement = nil
        tabController = nil
        tabsView = nil
        hostWindow = nil
    }

    // MARK: - Tab controller

    private func setup(_ controller: UITabBarController) {
        guard let view = controller.view else { return }
        if tabsView === view, tabController === controller, edge?.view === view { return }
        if tabsView !== view {
            removeEdge()
            tabsView?.layer.sublayerTransform = CATransform3DIdentity
            removeDim()
            tabsView = view
        }
        tabController = controller
        if edge == nil || edge?.view !== view {
            let edge = UIScreenEdgePanGestureRecognizer(target: self, action: #selector(onPan(_:)))
            edge.edges = .left
            edge.delegate = self
            view.addGestureRecognizer(edge)
            self.edge = edge
        }
        if let edge { panelElement?.owns(recognizer: edge, "left edge opens the drawer") }
        apply(progress)
    }

    /// Public API only: the panel window's root controller, its children and
    /// theirs, to the first UITabBarController.
    private func findTabController() -> (UITabBarController?, [String]) {
        let root = panel?.window?.rootViewController
            ?? tabsView?.window?.rootViewController
            ?? hostWindow?.rootViewController
        guard let root else { return (nil, []) }
        var queue = [root]
        var index = 0
        var names: [String] = []
        while index < queue.count {
            let controller = queue[index]
            index += 1
            names.append(String(describing: type(of: controller)))
            if let tabs = controller as? UITabBarController { return (tabs, names) }
            queue.append(contentsOf: controller.children)
        }
        return (nil, names)
    }

    private func scheduleSearch() {
        guard !searchPending else { return }
        searchPending = true
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            self.searchPending = false
            self.ensureController(logIfMissing: false)
        }
    }

    private func ensureController(logIfMissing: Bool) {
        if hasLiveController { return }
        let (found, names) = findTabController()
        if let found {
            if let view = found.view {
                context.diagnostics.log("drawer: tabs found by walk \(type(of: view))")
            }
            setup(found)
        } else if logIfMissing {
            context.diagnostics.log("drawer: no tab controller \(names.joined(separator: ","))")
        }
    }

    // MARK: - Rendering

    private func apply(_ value: CGFloat) {
        let p = max(0, min(1, value))
        progress = p
        let width = drawerWidth
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        if UIAccessibility.isReduceMotionEnabled {
            tabsView?.layer.sublayerTransform = CATransform3DIdentity
            panel?.layer.sublayerTransform = CATransform3DIdentity
        } else {
            tabsView?.layer.sublayerTransform = p == 0
                ? CATransform3DIdentity
                : CATransform3DMakeTranslation(width * p, 0, 0)
            let shift = width * (p - 1) - (authoredOpen ? 0 : -width)
            panel?.layer.sublayerTransform = shift == 0
                ? CATransform3DIdentity
                : CATransform3DMakeTranslation(shift, 0, 0)
        }
        if p > 0 {
            ensureDim()
            dim?.alpha = p
        } else {
            dim?.alpha = 0
        }
        let hidden = drawerPanelHidden(authoredOpen: authoredOpen, progress: Double(p))
        if panel?.isHidden != hidden {
            panel?.isHidden = hidden
        }
        CATransaction.commit()
        if p == 0 { removeDim() }
        updateCorner(p)
    }

    private func ensureDim() {
        guard let tabsView else { return }
        if let dim {
            if dim.superview !== tabsView { tabsView.addSubview(dim) }
            if dim.frame != tabsView.bounds { dim.frame = tabsView.bounds }
            return
        }
        let dim = UIView(frame: tabsView.bounds)
        dim.backgroundColor = scrimColor ?? UIColor.black.withAlphaComponent(0.4)
        dim.alpha = 0
        dim.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        dim.layer.zPosition = 1000
        let pan = UIPanGestureRecognizer(target: self, action: #selector(onPan(_:)))
        pan.delegate = self
        let tap = UITapGestureRecognizer(target: self, action: #selector(onDimTap))
        dim.addGestureRecognizer(pan)
        dim.addGestureRecognizer(tap)
        tabsView.addSubview(dim)
        self.dim = dim
        dimPan = pan
        panelElement?.owns(view: dim, "dim behind the drawer")
        panelElement?.owns(recognizer: pan, "drag the dim to close")
        panelElement?.owns(recognizer: tap, "tap the dim to close")
    }

    private func removeDim() {
        dim?.removeFromSuperview()
        dim = nil
        dimPan = nil
    }

    private func logRest() {
        context.diagnostics.log("drawer: rest \(progress)")
    }

    // MARK: - Animation

    private func sample(at now: Double) -> (p: CGFloat, v: CGFloat) {
        let t = max(0, (now - springStartTime) / 1000)
        if springLinear {
            let d = springTarget - springStart
            let u = min(1, t / 0.2)
            return (springStart + d * CGFloat(u), u < 1 ? d / 0.2 : 0)
        }
        let d = Double(springStart - springTarget)
        let a = Double(springVelocity) + springW * d
        let e = exp(-springW * t)
        let x = Double(springTarget) + (d + a * t) * e
        let v = (Double(springVelocity) - springW * a * t) * e
        return (CGFloat(x), CGFloat(v))
    }

    private func animate(to target: CGFloat, velocity: CGFloat? = nil) {
        let now = context.now()
        var start = progress
        var v = velocity ?? 0
        if frameTicket != nil {
            let current = sample(at: now)
            start = current.p
            if velocity == nil { v = current.v }
        }
        stopAnimation()
        self.target = target
        progress = start
        springStart = start
        springTarget = target
        springStartTime = now
        springVelocity = v
        springLinear = UIAccessibility.isReduceMotionEnabled
        apply(progress)
        frameTicket = context.frames { [weak self] frame in self?.tick(frame) }
    }

    private func tick(_ frame: ExactFrame) {
        let t = max(0, (frame.now - springStartTime) / 1000)
        if springLinear {
            let u = min(1, t / 0.2)
            progress = springStart + (springTarget - springStart) * CGFloat(u)
            apply(progress)
            if u >= 1 { finish() }
            return
        }
        let d = Double(springStart - springTarget)
        let a = Double(springVelocity) + springW * d
        let e = exp(-springW * t)
        let x = Double(springTarget) + (d + a * t) * e
        let v = (Double(springVelocity) - springW * a * t) * e
        if t >= 1 || (abs(x - Double(springTarget)) < 0.001 && abs(v) < 0.01) {
            progress = springTarget
            apply(progress)
            finish()
        } else {
            progress = CGFloat(x)
            apply(progress)
        }
    }

    private func finish() {
        frameTicket?.stop()
        frameTicket = nil
        logRest()
    }

    private func stopAnimation() {
        if frameTicket != nil { progress = sample(at: context.now()).p }
        frameTicket?.stop()
        frameTicket = nil
    }

    private func settle(open: Bool, velocity: CGFloat) {
        animate(to: open ? 1 : 0, velocity: velocity / max(drawerWidth, 1))
        if open {
            closeRequested = false
            openElement?.click()
        } else {
            closeRequested = true
            closeElement?.click()
        }
    }

    private func closeFromHost(logWindow: Bool = false) {
        stopAnimation()
        dragging = false
        target = 0
        progress = 0
        apply(0)
        removeDim()
        if logWindow { context.diagnostics.log("drawer: closed by window") }
        logRest()
        guard authoredOpen, !closeRequested, let closeElement else { return }
        closeRequested = true
        closeElement.click()
    }

    // MARK: - Gestures

    @objc private func onPan(_ gesture: UIPanGestureRecognizer) {
        switch gesture.state {
        case .began:
            ensureController(logIfMissing: true)
            stopAnimation()
            dragging = true
            dragStart = progress
            panel?.isHidden = false
            ensureDim()
        case .changed:
            let value = dragStart + gesture.translation(in: tabsView).x / max(drawerWidth, 1)
            apply(value)
        case .ended, .cancelled:
            dragging = false
            let velocity = gesture.velocity(in: tabsView).x
            settle(open: decidedOpen(velocity), velocity: velocity)
        default: break
        }
    }

    @objc private func onDimTap() {
        guard dim != nil, target != 0 else { return }
        settle(open: false, velocity: 0)
    }

    private func decidedOpen(_ velocity: CGFloat) -> Bool {
        if velocity > threshold { return true }
        if velocity < -threshold { return false }
        return progress > 0.5
    }

    func gestureRecognizerShouldBegin(_ gesture: UIGestureRecognizer) -> Bool {
        if gesture === edge { return dataHome && !dragging && progress <= 0.001 }
        if gesture === dimPan { return progress > 0.001 }
        return true
    }

    func gestureRecognizer(_ gesture: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool {
        guard gesture === edge else { return true }
        var view = touch.view
        while let current = view {
            if let scroll = current as? UIScrollView, scroll.isScrollEnabled,
               scroll.contentSize.width > scroll.bounds.width + 1 {
                return false
            }
            view = current.superview
        }
        return true
    }

    func gestureRecognizer(
        _ gesture: UIGestureRecognizer,
        shouldRequireFailureOf other: UIGestureRecognizer
    ) -> Bool {
        gesture === edge && other !== edge && other is UIScreenEdgePanGestureRecognizer
    }

    private func removeEdge() {
        if let edge { edge.view?.removeGestureRecognizer(edge) }
        edge = nil
    }
}

/// Two non-interactive cut-outs that paint the drawer's background over the
/// moved content's leading top and bottom corners, so the content reads as
/// rounded while it slides. Each is one even-odd shape: the corner's r x r
/// square minus the content's rounded corner. It lives inside the tab
/// controller's view, above the dim, and moves with the content through
/// `sublayerTransform`.
private final class CornerCutoutsView: UIView {
    private let topPatch = CAShapeLayer()
    private let bottomPatch = CAShapeLayer()

    var radius: CGFloat = 0 { didSet { setNeedsLayout() } }
    var cutColor: UIColor? {
        didSet {
            let color = cutColor?.cgColor
            topPatch.fillColor = color
            bottomPatch.fillColor = color
        }
    }
    var onTraitChange: (() -> Void)?

    override func traitCollectionDidChange(_ previous: UITraitCollection?) {
        super.traitCollectionDidChange(previous)
        onTraitChange?()
    }

    override init(frame: CGRect) {
        super.init(frame: frame)
        isUserInteractionEnabled = false
        backgroundColor = .clear
        for patch in [topPatch, bottomPatch] {
            patch.fillRule = .evenOdd
            patch.actions = [
                "path": NSNull(),
                "fillColor": NSNull(),
                "bounds": NSNull(),
                "position": NSNull(),
            ]
            layer.addSublayer(patch)
        }
    }

    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        let r = max(0, min(radius, bounds.width, bounds.height / 2))
        let scale = window?.screen.scale ?? traitCollection.displayScale
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        for patch in [topPatch, bottomPatch] {
            patch.contentsScale = scale > 0 ? scale : 2
        }
        topPatch.frame = CGRect(x: 0, y: 0, width: r, height: r)
        topPatch.path = Self.cutPath(r: r, top: true)
        bottomPatch.frame = CGRect(x: 0, y: bounds.height - r, width: r, height: r)
        bottomPatch.path = Self.cutPath(r: r, top: false)
        CATransaction.commit()
    }

    /// The square plus the content's rounded corner, even-odd: the corner
    /// region outside the arc. Core Graphics measures angles counter-
    /// clockwise, so both arcs use `clockwise: false`.
    private static func cutPath(r: CGFloat, top: Bool) -> CGPath {
        let path = CGMutablePath()
        guard r > 0 else { return path }
        path.addRect(CGRect(x: 0, y: 0, width: r, height: r))
        let shape = CGMutablePath()
        if top {
            shape.move(to: CGPoint(x: r, y: 0))
            shape.addLine(to: CGPoint(x: r, y: r))
            shape.addLine(to: CGPoint(x: 0, y: r))
            shape.addArc(center: CGPoint(x: r, y: r), radius: r,
                         startAngle: .pi, endAngle: 3 * .pi / 2, clockwise: false)
        } else {
            shape.move(to: CGPoint(x: 0, y: 0))
            shape.addLine(to: CGPoint(x: r, y: 0))
            shape.addLine(to: CGPoint(x: r, y: r))
            shape.addArc(center: CGPoint(x: r, y: 0), radius: r,
                         startAngle: .pi / 2, endAngle: .pi, clockwise: false)
        }
        shape.closeSubpath()
        path.addPath(shape)
        return path
    }
}
#endif