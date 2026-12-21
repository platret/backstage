#if DEBUG
  import BackstageUI
  import SwiftUI

  struct InstallerBackdrop: View {
    static let size = CGSize(width: 720, height: 460)
    static let app = CGPoint(x: 220, y: 236)
    static let applications = CGPoint(x: 500, y: 236)

    private static let labels: CGFloat = 78
    private static let light = Color(red: 0xFF / 255, green: 0xD9 / 255, blue: 0xC2 / 255)
    private static let cream = Color(red: 0xFF / 255, green: 0xF5 / 255, blue: 0xEA / 255)
    private static let quiet = Color(red: 0xE9 / 255, green: 0xC9 / 255, blue: 0xC0 / 255)
    private static let top = Color(red: 0x24 / 255, green: 0x06 / 255, blue: 0x0D / 255)
    private static let low = Color(red: 0x6A / 255, green: 0x14 / 255, blue: 0x23 / 255)
    private static let floor = Color(red: 0xD6 / 255, green: 0x42 / 255, blue: 0x4E / 255)

    let curtain: StageCurtain?

    var body: some View {
      ZStack {
        LinearGradient(colors: [Self.top, Self.low], startPoint: .top, endPoint: .bottom)
        spot(at: Self.app)
        spot(at: Self.applications)
        path
        words
        curtain?.draw(.framing)
      }
      .frame(width: Self.size.width, height: Self.size.height)
      .clipped()
    }

    private var words: some View {
      VStack(spacing: 6) {
        Text("Drag Backstage into Applications")
          .font(.system(size: 24, weight: .bold))
          .foregroundStyle(Self.cream)
        Text("Then open it from there. The curtain does the rest.")
          .font(.system(size: 13, weight: .medium))
          .foregroundStyle(Self.quiet)
      }
      .position(x: Self.size.width / 2, y: 76)
    }

    private var path: some View {
      let start = CGPoint(x: Self.app.x + 84, y: Self.app.y + 8)
      let end = CGPoint(x: Self.applications.x - 92, y: Self.app.y - 4)
      return ZStack {
        Path { line in
          line.move(to: start)
          line.addQuadCurve(to: end, control: CGPoint(x: Self.size.width / 2, y: Self.app.y - 52))
        }
        .stroke(
          LinearGradient(colors: [Self.cream.opacity(0.25), Self.cream], startPoint: .leading, endPoint: .trailing),
          style: StrokeStyle(lineWidth: 4, lineCap: .round, dash: [0.1, 11])
        )
        Path(Curtain.pointer(tip: CGPoint(x: end.x - 2, y: end.y - 2), height: 36))
          .fill(Self.cream)
          .stroke(Self.top, lineWidth: 1.5)
          .shadow(color: Self.top.opacity(0.6), radius: 5, y: 3)
      }
    }

    private func spot(at icon: CGPoint) -> some View {
      ZStack {
        Path { beam in
          beam.move(to: CGPoint(x: icon.x - 22, y: 0))
          beam.addLine(to: CGPoint(x: icon.x + 22, y: 0))
          beam.addLine(to: CGPoint(x: icon.x + 92, y: icon.y + Self.labels))
          beam.addLine(to: CGPoint(x: icon.x - 92, y: icon.y + Self.labels))
        }
        .fill(
          LinearGradient(
            colors: [Self.light.opacity(0.02), Self.light.opacity(0.13)],
            startPoint: .top,
            endPoint: .bottom
          )
        )
        .blur(radius: 8)
        Ellipse()
          .fill(Self.floor)
          .frame(width: 184, height: 58)
          .blur(radius: 9)
          .position(x: icon.x, y: icon.y + Self.labels)
      }
    }
  }
#endif
