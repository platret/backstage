#if DEBUG
  import AppKit
  import BackstageUI
  import SwiftUI

  enum InstallerRender {
    static let file = "13-installer.png"

    static func draw(to directory: String) -> Bool {
      let size = InstallerBackdrop.size
      let renderer = ImageRenderer(
        content: InstallerBackdrop(
          curtain: .still(width: Int(size.width) * PNG.scale, height: Int(size.height) * PNG.scale)
        )
      )
      renderer.scale = CGFloat(PNG.scale)
      renderer.isOpaque = true
      guard let picture = renderer.cgImage else { return false }
      let file = URL(fileURLWithPath: directory)
        .appendingPathComponent(file)
      let data = NSBitmapImageRep(cgImage: picture)
        .representation(using: .png, properties: [:])
      return (try? data?.write(to: file)) != nil
    }
  }
#endif
