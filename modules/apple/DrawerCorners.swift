#if os(iOS)
import UIKit

/// Two non-interactive cut-outs that paint the drawer's background over the
/// moved content's leading top and bottom corners, so the content reads as
/// rounded while it slides. Each is one even-odd shape: the corner's r x r
/// square minus the content's rounded corner. It lives inside the tab
/// controller's view, above the dim, and moves with the content through
/// `sublayerTransform`.
final class CornerCutoutsView: UIView {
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
