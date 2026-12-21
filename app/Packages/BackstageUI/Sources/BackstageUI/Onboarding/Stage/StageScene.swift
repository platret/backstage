import SwiftUI

struct StageScene: View {
  @State private var began = Date.now
  @State private var isOver = false
  @Environment(\.animatesArrivals) private var animatesArrivals
  @Environment(\.motionReduced) private var reduceMotion
  @Environment(\.isInSight) private var isInSight

  var body: some View {
    Group {
      if animatesArrivals, !reduceMotion {
        TimelineView(.animation(paused: isOver || !isInSight)) { timeline in
          let elapsed = timeline.date.timeIntervalSince(began)
          screen(StageAct.playing(for: elapsed))
            .onChange(of: StageAct.isOver(after: elapsed)) { _, over in isOver = over }
        }
      } else {
        screen(.still)
      }
    }
    .accessibilityElement(children: .ignore)
    .accessibilityLabel("An agent’s pointer books a sauna in an app on a hidden desktop, then takes a screenshot.")
    .accessibilityAddTraits(.isImage)
  }

  private func screen(_ act: StageAct) -> some View {
    StageDesktop(act: act)
      .overlay(alignment: .bottomTrailing) { shot(act) }
      .clipShape(shape)
      .padding(StageLayout.bezel)
      .background {
        RoundedRectangle(cornerRadius: StageLayout.screenCorner + StageLayout.bezel, style: .continuous)
          .fill(Color.letterbox)
          .shadow(color: .velvetShadow, radius: StageLayout.shadowRadius, y: StageLayout.shadowDrop)
      }
  }

  private var shape: RoundedRectangle {
    RoundedRectangle(cornerRadius: StageLayout.screenCorner, style: .continuous)
  }

  private func shot(_ act: StageAct) -> some View {
    StageDesktop(act: .still)
      .scaleEffect(StageLayout.shot.width / StageLayout.screen.width, anchor: .topLeading)
      .frame(width: StageLayout.shot.width, height: StageLayout.shot.height, alignment: .topLeading)
      .clipShape(.rect(cornerRadius: StageLayout.shotCorner))
      .padding(StageLayout.shotEdge)
      .background(Color.velvetPaper, in: .rect(cornerRadius: StageLayout.shotCorner + StageLayout.shotEdge))
      .shadow(color: .velvetShadowSoft, radius: StageLayout.softRadius, y: StageLayout.softDrop)
      .padding(StageLayout.shotInset)
      .offset(x: (1 - act.shot) * (StageLayout.shot.width + StageLayout.shotInset * 2))
  }
}

#if DEBUG
  #Preview("Scene") {
    StageScene()
      .padding(StageLayout.shadowRadius)
      .background(StageGround())
  }
#endif
