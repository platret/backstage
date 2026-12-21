import SwiftUI

enum StageLayout {
  static let screen = CGSize(width: 336, height: 210)
  static let columnTop: CGFloat = 42
  static let screenCorner: CGFloat = 14
  static let bezel: CGFloat = 5
  static let headlineGap: CGFloat = 26
  static let lightCentre = UnitPoint(x: 0.5, y: 0.3)
  static let lightRadius: CGFloat = 330

  static let barHeight: CGFloat = 13
  static let barMark: CGFloat = 8
  static let barWord = CGSize(width: 14, height: 3)
  static let barWords = 3

  static let window = CGRect(x: 58, y: 32, width: 172, height: 146)
  static let windowCorner: CGFloat = 9
  static let windowInset: CGFloat = 14
  static let light: CGFloat = 5
  static let lights = 3
  static let row = CGSize(width: 58, height: 5)
  static let rowHeight: CGFloat = 18
  static let chip = CGSize(width: 34, height: 14)
  static let button: CGFloat = 26

  static let pointerHeight: CGFloat = 30
  static let pointerEdge: CGFloat = 1.5
  static let pressScale: CGFloat = 0.88
  static let buttonPressScale: CGFloat = 0.97
  static let shadowRadius: CGFloat = 26
  static let shadowDrop: CGFloat = 18
  static let softRadius: CGFloat = 9
  static let softDrop: CGFloat = 5
  static let pointerShadowRadius: CGFloat = 4
  static let pointerShadowDrop: CGFloat = 2

  static let shot = CGSize(width: 76, height: 47.5)
  static let shotEdge: CGFloat = 3
  static let shotCorner: CGFloat = 5
  static let shotInset: CGFloat = 10
}
