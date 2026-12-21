import SwiftUI

extension Color {
  static let velvetTop = Color(red: 0x24 / 255, green: 0x06 / 255, blue: 0x0D / 255)
  static let velvetLow = Color(red: 0x6A / 255, green: 0x14 / 255, blue: 0x23 / 255)
  static let velvetLight = Color(red: 0xFF / 255, green: 0xD9 / 255, blue: 0xC2 / 255)
    .opacity(0.16)
  static let velvetText = Color(red: 0xFF / 255, green: 0xF5 / 255, blue: 0xEA / 255)
  static let velvetTextQuiet = Color(red: 0xE9 / 255, green: 0xC9 / 255, blue: 0xC0 / 255)
  static let velvetTrack = Color.velvetText
    .opacity(0.24)
  static let velvetTrackDone = Color.velvetText
    .opacity(0.5)
  static let velvetScreen = Color(red: 0xF3 / 255, green: 0xEB / 255, blue: 0xE6 / 255)
  static let velvetScreenLow = Color(red: 0xE2 / 255, green: 0xD0 / 255, blue: 0xCB / 255)
  static let velvetStrip = Color.velvetPaper
    .opacity(0.62)
  static let velvetPaper = Color.white
  static let velvetInk = Color(red: 0x1F / 255, green: 0x11 / 255, blue: 0x14 / 255)
  static let velvetInkQuiet = Color.velvetInk
    .opacity(0.16)
  static let velvetAction = Color(red: 0xB5 / 255, green: 0x1A / 255, blue: 0x30 / 255)
  static let velvetActionDone = Color(red: 0x1F / 255, green: 0x7A / 255, blue: 0x36 / 255)
  static let velvetEdge = Color.velvetInk
    .opacity(0.9)
  static let velvetShadow = Color.velvetInk
    .opacity(0.45)
  static let velvetShadowSoft = Color.velvetInk
    .opacity(0.18)
}
