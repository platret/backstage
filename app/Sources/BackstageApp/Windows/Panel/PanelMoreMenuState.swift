/// The panel's ⋯ menu as the presenter decides it: whether Open Backstage leads it.
struct PanelMoreMenuState: Equatable {
  /// Whether Open Backstage leads the menu: only while the panel's main button is something else.
  var showsOpenBackstage: Bool
}
