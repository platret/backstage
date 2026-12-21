import BackstageUI
import SwiftUI

struct Curtains: NSViewRepresentable {
  let pose: StageCurtainPose
  let renderer: CurtainRenderer

  func makeNSView(context: Context) -> CurtainView {
    CurtainView(pose: pose, renderer: renderer)
  }

  func updateNSView(_ view: CurtainView, context: Context) {
    view.turn(to: pose, animated: !context.environment.motionReduced)
  }
}
