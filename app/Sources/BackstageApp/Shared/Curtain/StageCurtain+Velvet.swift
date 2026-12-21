import BackstageUI
import SwiftUI

extension StageCurtain {
  static let velvet: StageCurtain? = CurtainRenderer.shared
    .map { renderer in
      StageCurtain { pose in AnyView(Curtains(pose: pose, renderer: renderer)) }
    }

  static func still(width: Int, height: Int) -> StageCurtain? {
    CurtainRenderer.shared
      .map { renderer in
        StageCurtain { pose in
          guard let picture = renderer.picture(CurtainMotion(pose), width: width, height: height) else {
            return AnyView(EmptyView())
          }
          return AnyView(
            Image(decorative: picture, scale: 1)
              .resizable()
          )
        }
      }
  }
}
