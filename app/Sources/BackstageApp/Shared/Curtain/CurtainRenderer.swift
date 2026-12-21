import CoreGraphics
import Metal
import QuartzCore

final class CurtainRenderer {
  static let shared = CurtainRenderer()
  static let format = MTLPixelFormat.bgra8Unorm

  let device: any MTLDevice
  private let queue: any MTLCommandQueue
  private let pipeline: any MTLRenderPipelineState

  init?() {
    guard
      let device = MTLCreateSystemDefaultDevice(),
      let queue = device.makeCommandQueue(),
      let library = try? device.makeLibrary(source: CurtainShader.source, options: nil)
    else { return nil }
    let description = MTLRenderPipelineDescriptor()
    description.vertexFunction = library.makeFunction(name: CurtainShader.vertex)
    description.fragmentFunction = library.makeFunction(name: CurtainShader.fragment)
    description.colorAttachments[0].pixelFormat = Self.format
    guard let pipeline = try? device.makeRenderPipelineState(descriptor: description) else { return nil }
    self.device = device
    self.queue = queue
    self.pipeline = pipeline
  }

  func draw(_ hanging: CurtainHanging, in layer: CAMetalLayer) {
    guard let drawable = layer.nextDrawable(), let buffer = encode(hanging, into: drawable.texture) else { return }
    buffer.present(drawable)
    buffer.commit()
  }

  func picture(_ motion: CurtainMotion, width: Int, height: Int) -> CGImage? {
    let description = MTLTextureDescriptor.texture2DDescriptor(
      pixelFormat: Self.format,
      width: width,
      height: height,
      mipmapped: false
    )
    description.usage = [.renderTarget]
    description.storageMode = .shared
    guard
      let texture = device.makeTexture(descriptor: description),
      let buffer = encode(motion.hanging(in: CGSize(width: width, height: height)), into: texture)
    else { return nil }
    buffer.commit()
    buffer.waitUntilCompleted()
    let row = width * 4
    var bytes = [UInt8](repeating: 0, count: row * height)
    texture.getBytes(&bytes, bytesPerRow: row, from: MTLRegionMake2D(0, 0, width, height), mipmapLevel: 0)
    guard let provider = CGDataProvider(data: Data(bytes) as CFData), let space = CGColorSpace(name: CGColorSpace.sRGB)
    else { return nil }
    let order = CGBitmapInfo.byteOrder32Little.rawValue | CGImageAlphaInfo.premultipliedFirst.rawValue
    return CGImage(
      width: width,
      height: height,
      bitsPerComponent: 8,
      bitsPerPixel: 32,
      bytesPerRow: row,
      space: space,
      bitmapInfo: CGBitmapInfo(rawValue: order),
      provider: provider,
      decode: nil,
      shouldInterpolate: true,
      intent: .defaultIntent
    )
  }

  private func encode(_ hanging: CurtainHanging, into texture: any MTLTexture) -> (any MTLCommandBuffer)? {
    let pass = MTLRenderPassDescriptor()
    pass.colorAttachments[0].texture = texture
    pass.colorAttachments[0].loadAction = .clear
    pass.colorAttachments[0].clearColor = MTLClearColor()
    pass.colorAttachments[0].storeAction = .store
    guard
      let buffer = queue.makeCommandBuffer(),
      let encoder = buffer.makeRenderCommandEncoder(descriptor: pass)
    else { return nil }
    var hanging = hanging
    encoder.setRenderPipelineState(pipeline)
    encoder.setFragmentBytes(&hanging, length: MemoryLayout<CurtainHanging>.stride, index: 0)
    encoder.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
    encoder.endEncoding()
    return buffer
  }
}
