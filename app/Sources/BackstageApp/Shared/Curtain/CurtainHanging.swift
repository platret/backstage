import simd

nonisolated struct CurtainHanging: Equatable {
  static let pleats: Float = 9

  var size: SIMD2<Float>
  var top: Float
  var hem: Float
  var drawn: SIMD3<Float>
  var time: Float
  var pleats = Self.pleats
}
