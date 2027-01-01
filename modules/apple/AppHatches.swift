#if os(iOS)
import UIKit
#endif

final class AppHatches: ExactModule {
    #if os(iOS)
    private lazy var drawer = DrawerDriver(context: context)
    private let bottomSearch = BottomSearch()
    override func element(_ element: ExactElement) {
        if element.hatch == "bottom-search" { bottomSearch.element(element) } else { drawer.element(element) }
    }
    override func elementEnded(_ element: ExactElement) {
        if element.hatch == "bottom-search" { bottomSearch.elementEnded(element) } else { drawer.elementEnded(element) }
    }
    override func route(_ route: ExactRoute) { bottomSearch.route(route) }
    override func routeEnded(_ route: ExactRoute) { bottomSearch.ended(route) }
    override func tabs(_ tabs: ExactTabs) { drawer.tabs(tabs) }
    override func window(_ window: ExactWindow) { drawer.window(window) }
    override func destroy() {
        drawer.destroy()
    }
    #endif
    required init(context: ExactModuleContext) {
        super.init(context: context)
        TemporaryFileCleanup.start(resolve: { context.file($0) })
    }
    private lazy var scanReader = ScanReader(context: context)
    override func later(_ request: [String: Any], reply: ExactReply) {
        if !PhoneNotifications.took(request, reply: reply) { scanReader.later(request, reply: reply) }
    }
}

let exactModule: ExactModule.Type = AppHatches.self
