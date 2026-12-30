// The main window's toolbar, as a real NSToolbar: on macOS 26+ the system draws its items
// in Liquid Glass. The web view below keeps the title and reports state through update().
import AppKit

private extension NSToolbarItem.Identifier {
    static let views = Self("views"), group = Self("group"), actions = Self("actions")
    static let search = Self("search"), settings = Self("settings"), apply = Self("apply")
    static let sidebarEdge = Self("sidebarEdge"), nav = Self("nav"), searchButton = Self("searchButton"), inspector = Self("inspector")
}

final class MainToolbar: NSObject, NSToolbarDelegate, NSSearchFieldDelegate {
    static let shared = MainToolbar()
    private(set) weak var window: NSWindow?
    private var toolbar: NSToolbar?
    private var viewsItem: NSToolbarItemGroup?
    private var actionsItem: NSToolbarItemGroup?
    private var groupItem: NSMenuToolbarItem?
    private var applyItem: NSToolbarItem?
    private var searchItem: NSSearchToolbarItem?
    private var settingsItem: NSToolbarItem?
    private var navItem: NSToolbarItemGroup?
    private var groupBy = "none"
    /// An empty leading item, as wide as the sidebar past the traffic lights.
    private var spacerView: NSView?
    private var spacerWidth: NSLayoutConstraint?
    private var sidebarWidth: CGFloat = 220
    private var lastHeight: CGFloat = -1

    static let views: [(id: String, label: String, symbol: String)] = [
        ("icons", "Icons", "square.grid.2x2"),
        ("list", "List", "list.bullet"),
    ]
    static let groups: [(id: String, label: String)] = [
        ("none", "None"), ("folder", "Folder"), ("artist", "Artist"), ("album", "Album"),
        ("genre", "Genre"), ("key", "Key"), ("status", "Status"), ("format", "Format"),
    ]

    /// ⌘F (Edit → Find) opens the search field.
    func focusSearch() {
        if toolbar?.items.contains(where: { $0.itemIdentifier == .searchButton }) == true { openSearch() }
        else if let f = searchItem?.searchField { f.window?.makeFirstResponder(f) }
    }

    private var welcomeToolbar: NSToolbar?
    private let welcomeDelegate = WelcomeToolbarDelegate()
    private var libraryShown: Bool { toolbar != nil && window?.toolbar === toolbar }

    func install(on w: NSWindow) {
        window = w
        let t = NSToolbar(identifier: "DeckprepMain")
        t.delegate = self
        t.displayMode = .iconOnly
        t.allowsUserCustomization = false
        toolbar = t
        // The welcome screen gets an empty unified toolbar, so the window keeps the macOS 27 title bar
        // height and the traffic lights keep their inset when no stick is open.
        let empty = NSToolbar(identifier: "DeckprepWelcome")
        empty.allowsUserCustomization = false
        // One flexible space, so AppKit doesn't collapse an empty toolbar when the window is resized.
        empty.delegate = welcomeDelegate
        welcomeToolbar = empty
        w.toolbar = empty
        w.toolbarStyle = .unified
        w.titleVisibility = .hidden
        NotificationCenter.default.addObserver(forName: NSWindow.didResizeNotification, object: w, queue: .main) { [weak self] _ in
            self?.placeDivider(); self?.reportHeight()
        }
    }

    /// System Settings → Appearance → Sidebar icon size: 1 small, 2 medium, 3 large. Finder's sidebar follows it.
    static var sizeMode: Int {
        let v = UserDefaults.standard.integer(forKey: "NSTableViewDefaultSizeMode")
        return (1...3).contains(v) ? v : 2
    }

    /// Widens the leading spacer so Back/Forward and the title start just past the web sidebar, as in Finder.
    private func placeDivider() {
        guard let v = spacerView, let w = window, v.window != nil else { return }
        let start = v.convert(v.bounds, to: nil).minX
        // Finder leaves the same gap after its sidebar as between toolbar groups.
        let width = max(0, sidebarWidth + 12 - start)
        if abs((spacerWidth?.constant ?? 0) - width) > 0.5 { spacerWidth?.constant = width; w.toolbar?.validateVisibleItems() }
    }

    /// Tells the web view how tall the toolbar is, so its content starts below it whatever the display mode.
    private func reportHeight() {
        guard let w = window else { return }
        let h = libraryShown ? w.frame.height - w.contentLayoutRect.height : 0
        if abs(h - lastHeight) > 0.5 {
            lastHeight = h
            send("chrome", ["toolbarHeight": h, "sizeMode": Self.sizeMode])
        }
    }

    func update(_ v: [String: Any]) {
        guard let t = toolbar else { return }
        if v["focusSearch"] as? Bool == true { focusSearch(); return }
        if let visible = v["visible"] as? Bool, libraryShown != visible {
            window?.toolbar = visible ? t : welcomeToolbar
            // With a library open the window shows its title and subtitle in the toolbar, as Finder does;
            // the system gives them room and truncates them.
            window?.titleVisibility = visible ? .visible : .hidden
        }
        // The toolbar lays itself out after this call; measure the spacer again once it has
        // (right after a switch to the library toolbar the old position is still there).
        DispatchQueue.main.async { [weak self] in self?.reportHeight(); self?.placeDivider() }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) { [weak self] in self?.placeDivider() }
        if let sw = v["sidebarWidth"] as? NSNumber, CGFloat(truncating: sw) != sidebarWidth {
            sidebarWidth = CGFloat(truncating: sw)
        }
        placeDivider()
        if let title = v["title"] as? String { window?.title = title }
        if let sub = v["subtitle"] as? String { window?.subtitle = sub }
        if let nav = navItem?.subitems, nav.count == 2 {
            nav[0].isEnabled = (v["canBack"] as? Bool) ?? false
            nav[1].isEnabled = (v["canForward"] as? Bool) ?? false
        }
        let canAct = (v["canAct"] as? Bool) ?? false
        actionsItem?.subitems.forEach { $0.isEnabled = canAct }
        if let tips = v["tips"] as? [String] {
            for (i, tip) in tips.enumerated() where i < (actionsItem?.subitems.count ?? 0) { actionsItem?.subitems[i].toolTip = tip }
        }
        if let view = v["view"] as? String, let i = Self.views.firstIndex(where: { $0.id == view }) {
            viewsItem?.selectedIndex = i
        }
        if let g = v["group"] as? String { groupBy = g; groupItem?.menu = groupMenu() }
        if let title = v["applyTitle"] as? String { applyItem?.title = title; applyItem?.label = title }
        applyItem?.isEnabled = (v["applyEnabled"] as? Bool) ?? false
        if let q = v["query"] as? String {
            if !q.isEmpty, toolbar?.items.contains(where: { $0.itemIdentifier == .searchButton }) == true { openSearch() }
            if let f = searchItem?.searchField, f.stringValue != q { f.stringValue = q }
        }
    }

    // MARK: Delegate

    func toolbarDefaultItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] {
        [.sidebarEdge, .nav, .flexibleSpace, .views, .group, .space, .actions, .searchButton, .apply, .inspector]
    }
    func toolbarAllowedItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] {
        toolbarDefaultItemIdentifiers(toolbar) + [.search]
    }

    @objc private func navigate(_ g: NSToolbarItemGroup) {
        send("toolbar", ["id": g.selectedIndex == 0 ? "back" : "forward"])
    }

    /// Search starts as a button, as in Finder, and opens into the field when clicked:
    /// the field starts at the button's width and grows, and shrinks back before closing.
    private static let searchOpen: CGFloat = 200, searchShut: CGFloat = 34

    private func animateSearch(to width: CGFloat, done: (() -> Void)? = nil) {
        guard let s = searchItem else { done?(); return }
        let reduce = NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
        NSAnimationContext.runAnimationGroup({ ctx in
            ctx.duration = reduce ? 0 : 0.28
            ctx.timingFunction = CAMediaTimingFunction(controlPoints: 0.2, 0.9, 0.25, 1)
            ctx.allowsImplicitAnimation = true
            s.preferredWidthForSearchField = width
            s.searchField.alphaValue = width > Self.searchShut ? 1 : 0.4
            s.searchField.window?.contentView?.superview?.layoutSubtreeIfNeeded()
        }, completionHandler: done)
    }

    @objc private func openSearch() {
        guard let t = toolbar, let i = t.items.firstIndex(where: { $0.itemIdentifier == .searchButton }) else { return }
        t.removeItem(at: i)
        t.insertItem(withItemIdentifier: .search, at: i)
        searchItem?.preferredWidthForSearchField = Self.searchShut
        searchItem?.searchField.alphaValue = 0.4
        DispatchQueue.main.async { [weak self] in
            self?.animateSearch(to: Self.searchOpen)
            self?.searchItem?.beginSearchInteraction()
            if let f = self?.searchItem?.searchField { f.window?.makeFirstResponder(f) }
        }
    }

    private func closeSearch() {
        guard toolbar?.items.contains(where: { $0.itemIdentifier == .search }) == true else { return }
        animateSearch(to: Self.searchShut) { [weak self] in
            guard let t = self?.toolbar, let i = t.items.firstIndex(where: { $0.itemIdentifier == .search }) else { return }
            t.removeItem(at: i)
            t.insertItem(withItemIdentifier: .searchButton, at: i)
        }
    }

    func controlTextDidEndEditing(_ n: Notification) {
        guard let f = n.object as? NSSearchField, f.stringValue.isEmpty else { return }
        DispatchQueue.main.async { [weak self] in self?.closeSearch() }
    }

    func toolbar(_ toolbar: NSToolbar, itemForItemIdentifier id: NSToolbarItem.Identifier, willBeInsertedIntoToolbar flag: Bool) -> NSToolbarItem? {
        if id == .sidebarEdge {
            let i = NSToolbarItem(itemIdentifier: id)
            let v = NSView()
            v.translatesAutoresizingMaskIntoConstraints = false
            let c = v.widthAnchor.constraint(equalToConstant: 120)
            c.isActive = true
            v.heightAnchor.constraint(equalToConstant: 1).isActive = true
            i.view = v
            i.isBordered = false
            i.isNavigational = true
            i.label = ""
            spacerView = v
            spacerWidth = c
            DispatchQueue.main.async { [weak self] in self?.placeDivider() }
            return i
        }
        switch id {
        case .nav:
            // Back and Forward through the places viewed, as in Finder. Being navigational, they sit
            // just after the sidebar, and the window title follows them.
            // One segmented control with a divider, as Finder's Back and Forward.
            let g = NSToolbarItemGroup(itemIdentifier: id, images: ["chevron.left", "chevron.right"].map { NSImage(systemSymbolName: $0, accessibilityDescription: nil)! },
                                       selectionMode: .momentary, labels: ["Back", "Forward"], target: self, action: #selector(navigate(_:)))
            g.controlRepresentation = .expanded
            for (i, item) in g.subitems.enumerated() {
                item.toolTip = i == 0 ? "Back (⌘[)" : "Forward (⌘])"
                item.isEnabled = false
            }
            g.label = "Back/Forward"
            g.isNavigational = true
            navItem = g
            return g
        case .views:
            let g = NSToolbarItemGroup(itemIdentifier: id, images: Self.views.map { NSImage(systemSymbolName: $0.symbol, accessibilityDescription: $0.label)! },
                                       selectionMode: .selectOne, labels: Self.views.map(\.label), target: self, action: #selector(pickView(_:)))
            g.label = "View"
            g.controlRepresentation = .expanded
            g.selectedIndex = 1
            for (i, item) in g.subitems.enumerated() { item.toolTip = "as \(Self.views[i].label)" }
            viewsItem = g
            return g
        case .group:
            let m = NSMenuToolbarItem(itemIdentifier: id)
            m.image = NSImage(systemSymbolName: "square.grid.3x1.below.line.grid.1x2", accessibilityDescription: "Group")
            m.label = "Group"
            m.toolTip = "Group tracks"
            m.menu = groupMenu()
            groupItem = m
            return m
        case .actions:
            let specs: [(String, String, String)] = [("analyze", "Analyze", "waveform"), ("lookup", "Find Info", "text.magnifyingglass"), ("ai", "Fix Names", "sparkles")]
            // One momentary segmented control, like Back/Forward and the view switcher: each part gets a
            // compact, inset hover instead of a full-height button of its own.
            let g = NSToolbarItemGroup(itemIdentifier: id, images: specs.map { NSImage(systemSymbolName: $0.2, accessibilityDescription: $0.1)! },
                                       selectionMode: .momentary, labels: specs.map(\.1), target: self, action: #selector(pickAction(_:)))
            g.controlRepresentation = .expanded
            for (i, item) in g.subitems.enumerated() { item.toolTip = specs[i].1 }
            g.label = "Actions"
            actionsItem = g
            return g
        case .searchButton:
            let i = NSToolbarItem(itemIdentifier: id)
            i.image = NSImage(systemSymbolName: "magnifyingglass", accessibilityDescription: "Search")
            i.label = "Search"
            i.toolTip = "Search tracks (⌘F)"
            i.isBordered = true
            i.target = self
            i.action = #selector(openSearch)
            return i
        case .search:
            let s = NSSearchToolbarItem(itemIdentifier: id)
            s.searchField.placeholderString = "Search tracks"
            s.searchField.delegate = self
            s.preferredWidthForSearchField = Self.searchOpen
            searchItem = s
            return s
        case .settings:
            let i = NSToolbarItem(itemIdentifier: id)
            i.image = NSImage(systemSymbolName: "gearshape", accessibilityDescription: "Settings")
            i.label = "Settings"
            i.toolTip = "Settings (⌘,)"
            i.isBordered = true
            i.target = self
            i.action = #selector(act(_:))
            settingsItem = i
            return i
        case .apply:
            let i = NSToolbarItem(itemIdentifier: id)
            i.title = "Apply"
            i.label = "Apply"
            i.toolTip = "Write the changes to the stick"
            i.isBordered = true
            if #available(macOS 26.0, *) { i.style = .prominent }
            i.target = self
            i.action = #selector(act(_:))
            i.isEnabled = false
            applyItem = i
            return i
        case .inspector:
            // Shows and hides the track details, at the trailing end as the HIG places an inspector toggle.
            let i = NSToolbarItem(itemIdentifier: id)
            i.image = NSImage(systemSymbolName: "sidebar.trailing", accessibilityDescription: "Inspector")
            i.label = "Inspector"
            i.toolTip = "Show or hide the inspector (⌥⌘I)"
            i.isBordered = true
            i.target = self
            i.action = #selector(act(_:))
            return i
        default:
            return nil
        }
    }

    private func groupMenu() -> NSMenu {
        let m = NSMenu(title: "Group By")
        let head = NSMenuItem(title: "Group By", action: nil, keyEquivalent: "")
        head.isEnabled = false
        m.addItem(head)
        for g in Self.groups {
            let item = NSMenuItem(title: g.label, action: #selector(pickGroup(_:)), keyEquivalent: "")
            item.target = self
            item.representedObject = g.id
            item.state = g.id == groupBy ? .on : .off
            m.addItem(item)
        }
        return m
    }

    // MARK: Actions

    @objc private func pickView(_ g: NSToolbarItemGroup) {
        let i = g.selectedIndex
        guard i >= 0, i < Self.views.count else { return }
        send("toolbar", ["id": "view", "value": Self.views[i].id])
    }
    @objc private func pickGroup(_ item: NSMenuItem) {
        groupBy = item.representedObject as? String ?? "none"
        groupItem?.menu = groupMenu()
        send("toolbar", ["id": "group", "value": groupBy])
    }
    private static let actionIds = ["analyze", "lookup", "ai"]
    @objc private func pickAction(_ g: NSToolbarItemGroup) {
        guard Self.actionIds.indices.contains(g.selectedIndex) else { return }
        send("toolbar", ["id": Self.actionIds[g.selectedIndex]])
    }
    @objc private func act(_ item: NSToolbarItem) {
        send("toolbar", ["id": item.itemIdentifier.rawValue])
    }
    func controlTextDidChange(_ n: Notification) {
        guard let f = n.object as? NSSearchField else { return }
        send("toolbar", ["id": "search", "value": f.stringValue])
    }
}

final class WelcomeToolbarDelegate: NSObject, NSToolbarDelegate {
    func toolbarDefaultItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] { [.flexibleSpace] }
    func toolbarAllowedItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] { [.flexibleSpace] }
    func toolbar(_ toolbar: NSToolbar, itemForItemIdentifier id: NSToolbarItem.Identifier, willBeInsertedIntoToolbar flag: Bool) -> NSToolbarItem? { nil }
}
