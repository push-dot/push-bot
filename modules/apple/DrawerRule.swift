/// What a host update that says Chat Home is no longer the current surface
/// does to the drawer. `authoredOpen` is the update's `data-drawer=open`.
///
/// - Home lost while the drawer is still authored open: snap closed, because
///   the surface the drawer belongs to is gone.
/// - Home lost in the same update that authors the drawer closed: animate to
///   0, so the drawer slides away over the screen that replaced Chat Home.
/// - Otherwise: nothing; the normal open/close path handles the update.
enum DrawerHomeLoss: Equatable {
    case none
    case animateClosed
    case snapClosed
}

func drawerHomeLoss(
    dataHome: Bool,
    authoredOpen: Bool,
    progress: Double,
    target: Double
) -> DrawerHomeLoss {
    guard !dataHome else { return .none }
    if authoredOpen { return .snapClosed }
    return progress > 0 || target > 0 ? .animateClosed : .none
}

/// Whether the panel is hidden at rest: authored closed and no opening
/// progress. It hides only once the closing motion has ended, and an edge
/// swipe shows it again before the panel moves.
func drawerPanelHidden(authoredOpen: Bool, progress: Double) -> Bool {
    !authoredOpen && progress <= 0
}

/// A drawer that no finger or frame ticket is moving still has to travel to its target.
func drawerOwesMove(progress: Double, target: Double, dragging: Bool, moving: Bool) -> Bool {
    !dragging && !moving && progress != target
}
