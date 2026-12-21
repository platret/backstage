import SwiftUI

struct StageWindow: View {
  let act: StageAct

  var body: some View {
    VStack(alignment: .leading, spacing: .zero) {
      lights
      Text("Book the sauna")
        .font(Typography.font(.callout, weight: .semibold))
        .foregroundStyle(Color.velvetInk)
        .padding(.top, Spacing.sPlus)
        .padding(.bottom, Spacing.xsPlus)
      row(chip: "18:30", isOn: act.isChosen)
      row(chip: "2", isOn: true)
      Spacer(minLength: .zero)
      button
    }
    .padding(StageLayout.windowInset)
    .frame(width: StageLayout.window.width, height: StageLayout.window.height)
    .background(Color.velvetPaper)
    .clipShape(shape)
    .background {
      shape
        .fill(Color.velvetPaper)
        .shadow(color: .velvetShadowSoft, radius: StageLayout.softRadius, y: StageLayout.softDrop)
    }
  }

  private var shape: RoundedRectangle {
    RoundedRectangle(cornerRadius: StageLayout.windowCorner, style: .continuous)
  }

  private var lights: some View {
    HStack(spacing: Spacing.xs) {
      ForEach(0..<StageLayout.lights, id: \.self) { _ in
        Circle()
          .fill(Color.velvetInkQuiet)
          .frame(width: StageLayout.light, height: StageLayout.light)
      }
    }
  }

  private var button: some View {
    ZStack {
      Text("Book")
        .opacity(act.isBooked ? 0 : 1)
      Label("Booked", systemImage: SymbolName.done.rawValue)
        .opacity(act.isBooked ? 1 : 0)
    }
    .font(Typography.font(.caption, weight: .semibold))
    .foregroundStyle(Color.velvetPaper)
    .frame(maxWidth: .infinity)
    .frame(height: StageLayout.button)
    .background(act.isBooked ? Color.velvetActionDone : Color.velvetAction, in: .capsule)
    .scaleEffect(act.isPressed && act.isChosen && !act.isBooked ? StageLayout.buttonPressScale : 1)
    .animation(Motion.state, value: act.isBooked)
    .animation(Motion.pop, value: act.isPressed)
  }

  private func row(chip: String, isOn: Bool) -> some View {
    HStack {
      Capsule()
        .fill(Color.velvetInkQuiet)
        .frame(width: StageLayout.row.width, height: StageLayout.row.height)
      Spacer()
      Text(chip)
        .font(Typography.digits(.caption2, weight: .medium))
        .foregroundStyle(isOn ? Color.velvetPaper : Color.velvetInk)
        .frame(width: StageLayout.chip.width, height: StageLayout.chip.height)
        .background(isOn ? Color.velvetInk : Color.velvetInkQuiet, in: .capsule)
        .animation(Motion.state, value: isOn)
    }
    .frame(height: StageLayout.rowHeight)
  }
}
