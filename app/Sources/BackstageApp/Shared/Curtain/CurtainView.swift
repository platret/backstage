import AppKit
import BackstageUI
import QuartzCore

final class CurtainView: NSView {
  private let renderer: CurtainRenderer
  private let cloth = CAMetalLayer()
  private var motion: CurtainMotion
  private var link: CADisplayLink?
  private var last: CFTimeInterval?

  init(pose: StageCurtainPose, renderer: CurtainRenderer) {
    self.renderer = renderer
    motion = CurtainMotion(pose)
    super.init(frame: .zero)
    cloth.device = renderer.device
    cloth.pixelFormat = CurtainRenderer.format
    cloth.colorspace = CGColorSpace(name: CGColorSpace.sRGB)
    cloth.isOpaque = false
    wantsLayer = true
  }

  @available(*, unavailable)
  required init?(coder: NSCoder) { nil }

  override var mouseDownCanMoveWindow: Bool { true }

  override func makeBackingLayer() -> CALayer { cloth }

  override func hitTest(_ point: NSPoint) -> NSView? { nil }

  override func setFrameSize(_ newSize: NSSize) {
    super.setFrameSize(newSize)
    fit()
  }

  override func viewDidChangeBackingProperties() {
    super.viewDidChangeBackingProperties()
    fit()
  }

  override func viewDidMoveToWindow() {
    super.viewDidMoveToWindow()
    if window == nil { rest() } else { fit() }
  }

  func turn(to pose: StageCurtainPose, animated: Bool) {
    guard pose != motion.pose else { return }
    if animated {
      motion.turn(to: pose)
      wake()
    } else {
      motion = CurtainMotion(pose)
      draw()
    }
  }

  private func fit() {
    let scale = window?.backingScaleFactor ?? 1
    let size = CGSize(width: bounds.width * scale, height: bounds.height * scale)
    guard window != nil, size.width >= 1, size.height >= 1 else { return }
    cloth.contentsScale = scale
    cloth.drawableSize = size
    draw()
    if !motion.isSettled { wake() }
  }

  private func draw() {
    guard window != nil, cloth.drawableSize.width >= 1 else { return }
    renderer.draw(motion.hanging(in: cloth.drawableSize), in: cloth)
  }

  private func wake() {
    guard link == nil, window != nil else { return }
    last = nil
    let link = displayLink(target: self, selector: #selector(tick))
    link.add(to: .main, forMode: .common)
    self.link = link
  }

  private func rest() {
    link?.invalidate()
    link = nil
  }

  @objc private func tick(_ link: CADisplayLink) {
    let elapsed = last.map { link.timestamp - $0 } ?? 0
    last = link.timestamp
    motion.advance(by: elapsed)
    draw()
    if motion.isSettled { rest() }
  }
}
