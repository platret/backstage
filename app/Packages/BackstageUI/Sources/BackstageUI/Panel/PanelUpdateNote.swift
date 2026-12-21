import SwiftUI

struct PanelUpdateNote: View {
  let version: String
  let send: @MainActor (PanelEvent) -> Void

  var body: some View {
    VStack(alignment: .leading, spacing: Spacing.sPlus) {
      VStack(alignment: .leading, spacing: Spacing.half) {
        Text("Backstage \(version) is available")
          .textStyle(.callout, weight: .semibold)
          .foregroundStyle(Color.textPrimary)
        Text("Backstage restarts itself to finish.")
          .textStyle(.callout)
          .foregroundStyle(Color.textSecondary)
      }
      .fixedSize(horizontal: false, vertical: true)
      .frame(maxWidth: .infinity, alignment: .leading)
      .accessibilityElement(children: .combine)
      HStack(spacing: Spacing.s) {
        Spacer(minLength: 0)
        Button("Later") { send(.postponeUpdate) }
          .buttonStyle(.capsule(.secondary, size: .small))
          .help("Hide this until Backstage opens again")
        Button("Install…") { send(.openUpdate) }
          .buttonStyle(.capsule(.primary, size: .small))
      }
    }
    .padding(PanelLayout.noteInset)
    .background(Color.fillTile, in: RoundedRectangle(cornerRadius: PanelLayout.noteCorner, style: .continuous))
  }
}

#if DEBUG
  #Preview("Update note") {
    PanelUpdateNote(version: "0.4.0") { _ in }
      .frame(width: PanelLayout.picture.width)
      .sampleSurface()
  }
#endif
