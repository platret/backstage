// Draws Backstage's app icon and builds, beside this script, AppIcon.icns, the
// layers of the Icon Composer icon, AppIcon.icon/Assets/Curtain.png and
// Pointer.png, and the helper account's picture, HelperPicture.png, and the
// plugin's and README's logo, agents/backstage/assets/backstage.svg:
//
//     swift app/Resources/AppIcon.swift
//
// The icon is a stage: two red curtains drawn aside, and the agent's pointer
// in the opening. The curtains fill the tile. macOS 26 and later shape and
// light the icon themselves, from the two layers on the dark stage
// AppIcon.icon/icon.json names for the light and the dark appearance alike: a
// fill without its own dark value is darkened by macOS. Earlier macOS shows
// AppIcon.icns: the same picture on the rounded-square grid (an 824-point tile
// with a soft shadow in a 1024-point canvas). The account picture fills its
// canvas, which macOS shows in a circle. The flat one-colour mark of the menu
// bar and the headers is Curtain.swift's.
import AppKit

let canvas = CGRect(x: 0, y: 0, width: 1024, height: 1024)
let space = CGColorSpace(name: CGColorSpace.sRGB)!

// Each part's blend, from the drawing's top to its bottom. The stage's is in
// AppIcon.icon/icon.json too.
let stageShade = (0x24060d, 0x6a1423)
let clothShade = (0xe8454e, 0xb51a30)
let foldShade = (0xcb2c3b, 0x931025)
let pointerShade = (0xfffaf2, 0xffe3c8)

func colour(_ hex: Int) -> CGColor {
    CGColor(
        colorSpace: space,
        components: [16, 8, 0].map { CGFloat(hex >> $0 & 0xff) / 255 } + [1])!
}

/// Fills a path from its 256-unit drawing with a part's blend.
func fill(_ path: CGPath, _ shade: (Int, Int), in context: CGContext) {
    context.saveGState()
    context.addPath(path)
    context.clip()
    context.drawLinearGradient(
        CGGradient(colorsSpace: space, colors: [colour(shade.0), colour(shade.1)] as CFArray, locations: nil)!,
        start: .zero, end: CGPoint(x: 0, y: 256),
        options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
    context.restoreGState()
}

/// The left curtain between two of its folds: 0 is the edge at the opening and
/// 1 the tile's side. Every fold hangs from the top, is gathered at the tie
/// and falls straight from there.
func pleat(from inner: CGFloat, to outer: CGFloat) -> CGPath {
    func hang(_ fold: CGFloat) -> [CGPoint] {
        [
            CGPoint(x: 123 - 135 * fold, y: -8), CGPoint(x: 123 - 135 * fold, y: 80),
            CGPoint(x: 98 - 112 * fold, y: 140 - 12 * fold), CGPoint(x: 41 - 53 * fold, y: 168 - 14 * fold),
        ]
    }
    func fall(_ fold: CGFloat) -> [CGPoint] {
        [
            CGPoint(x: 34 - 46 * fold, y: 182 - 10 * fold), CGPoint(x: 41 - 53 * fold, y: 212),
            CGPoint(x: 44 - 56 * fold, y: 236), CGPoint(x: 44 - 56 * fold, y: 264),
        ]
    }
    let path = CGMutablePath()
    let (near, far) = (hang(inner) + fall(inner), hang(outer) + fall(outer))
    path.move(to: near[0])
    path.addCurve(to: near[3], control1: near[1], control2: near[2])
    path.addQuadCurve(to: near[4], control: CGPoint(x: near[3].x - 10, y: near[3].y + 5))
    path.addCurve(to: near[7], control1: near[5], control2: near[6])
    path.addLine(to: far[7])
    path.addCurve(to: far[4], control1: far[6], control2: far[5])
    path.addLine(to: far[3])
    path.addCurve(to: far[0], control1: far[2], control2: far[1])
    path.closeSubpath()
    return path
}

/// Every second pleat of six, in the darker red.
let shadedPleats = [1, 3, 5].map { pleat(from: $0 / 6, to: ($0 + 1) / 6) }

/// Both curtains, in pleats of two reds.
func drawCurtains(in context: CGContext) {
    for mirrored in [false, true] {
        context.saveGState()
        if mirrored { context.concatenate(CGAffineTransform(a: -1, b: 0, c: 0, d: 1, tx: 256, ty: 0)) }
        // The whole curtain first, so no seam shows between two pleats.
        fill(pleat(from: 0, to: 1), clothShade, in: context)
        shadedPleats.forEach { fill($0, foldShade, in: context) }
        context.restoreGState()
    }
}

/// The agent's pointer, its corners rounded.
let pointer: CGPath = {
    let (tip, height) = (CGPoint(x: 93, y: 112), CGFloat(112))
    let corners = [(0, 0), (0, 1), (0.31, 0.74), (0.74, 0.74)].map {
        CGPoint(x: tip.x + $0.0 * height, y: tip.y + $0.1 * height)
    }
    let path = CGMutablePath()
    path.move(to: CGPoint(x: tip.x, y: tip.y + height / 2))
    for (index, radius) in [(1, 7.5), (2, 4.5), (3, 7.5), (0, 7.5)] {
        path.addArc(tangent1End: corners[index], tangent2End: corners[(index + 1) % 4], radius: radius)
    }
    path.closeSubpath()
    return path
}()

func drawPointer(in context: CGContext) {
    fill(pointer, pointerShade, in: context)
}

/// Draws `layers` from their 256-unit drawing, whose y grows downward, over `tile`.
func draw(_ layers: [(CGContext) -> Void], over tile: CGRect, in context: CGContext) {
    context.saveGState()
    context.translateBy(x: tile.minX, y: tile.maxY)
    context.scaleBy(x: tile.width / 256, y: -tile.height / 256)
    layers.forEach { $0(context) }
    context.restoreGState()
}

/// The stage behind the curtains.
func drawStage(in context: CGContext) {
    fill(CGPath(rect: CGRect(x: 0, y: 0, width: 256, height: 256), transform: nil), stageShade, in: context)
}

func drawIcon(in context: CGContext) {
    let tile = CGRect(x: 100, y: 100, width: 824, height: 824)
    let shape = CGPath(roundedRect: tile, cornerWidth: 185, cornerHeight: 185, transform: nil)
    context.saveGState()
    context.setShadow(
        offset: CGSize(width: 0, height: -10), blur: 24, color: CGColor(gray: 0, alpha: 0.28))
    context.addPath(shape)
    context.setFillColor(colour(stageShade.0))
    context.fillPath()
    context.restoreGState()
    context.saveGState()
    context.addPath(shape)
    context.clip()
    draw([drawStage, drawCurtains, drawPointer], over: tile, in: context)
    context.restoreGState()
}

func png(pixels: Int, draw: (CGContext) -> Void) -> Data {
    let context = CGContext(
        data: nil, width: pixels, height: pixels, bitsPerComponent: 8, bytesPerRow: 0, space: space,
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.interpolationQuality = .high
    context.scaleBy(x: CGFloat(pixels) / canvas.width, y: CGFloat(pixels) / canvas.height)
    draw(context)
    return NSBitmapImageRep(cgImage: context.makeImage()!).representation(using: .png, properties: [:])!
}

/// The picture as an SVG tile: the shapes the drawing fills, in its own units.
func svg() -> String {
    func data(_ path: CGPath) -> String {
        var data = ""
        path.applyWithBlock { element in
            let (letter, count) = [("M", 1), ("L", 1), ("Q", 2), ("C", 3), ("Z", 0)][Int(element.pointee.type.rawValue)]
            data += letter + (0..<count).map { index in
                let point = element.pointee.points[index]
                return String(format: "%.5g %.5g", point.x, point.y)
            }.joined(separator: " ")
        }
        return data
    }
    func blend(_ id: String, _ shade: (Int, Int)) -> String {
        "<linearGradient id=\"\(id)\" gradientUnits=\"userSpaceOnUse\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"256\">"
            + String(format: "<stop stop-color=\"#%06x\"/><stop offset=\"1\" stop-color=\"#%06x\"/>", shade.0, shade.1)
            + "</linearGradient>"
    }
    let folds = shadedPleats.map(data).joined()
    return """
        <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256">
          <defs>
            \(blend("stage", stageShade))
            \(blend("cloth", clothShade))
            \(blend("fold", foldShade))
            \(blend("pointer", pointerShade))
            <clipPath id="tile"><rect width="256" height="256" rx="58"/></clipPath>
            <g id="side"><path fill="url(#cloth)" d="\(data(pleat(from: 0, to: 1)))"/><path fill="url(#fold)" d="\(folds)"/></g>
          </defs>
          <g clip-path="url(#tile)">
            <rect width="256" height="256" fill="url(#stage)"/>
            <use href="#side"/>
            <use href="#side" transform="matrix(-1 0 0 1 256 0)"/>
            <path fill="url(#pointer)" d="\(data(pointer))"/>
          </g>
        </svg>

        """
}

let here = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
let iconset = FileManager.default.temporaryDirectory
    .appendingPathComponent("AppIcon-\(ProcessInfo.processInfo.processIdentifier).iconset")
try FileManager.default.createDirectory(at: iconset, withIntermediateDirectories: true)
for points in [16, 32, 128, 256, 512] {
    try png(pixels: points, draw: drawIcon).write(
        to: iconset.appendingPathComponent("icon_\(points)x\(points).png"))
    try png(pixels: points * 2, draw: drawIcon).write(
        to: iconset.appendingPathComponent("icon_\(points)x\(points)@2x.png"))
}
let iconutil = Process()
iconutil.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
iconutil.arguments = [
    "--convert", "icns", "--output", here.appendingPathComponent("AppIcon.icns").path, iconset.path,
]
try iconutil.run()
iconutil.waitUntilExit()
// Only a scratch folder: one left behind is harmless, and the icon is already written.
try? FileManager.default.removeItem(at: iconset)
// The size macOS keeps for account pictures.
try png(pixels: 512) { draw([drawStage, drawCurtains, drawPointer], over: canvas, in: $0) }
    .write(to: here.appendingPathComponent("HelperPicture.png"))
for (name, layer) in [("Curtain", drawCurtains), ("Pointer", drawPointer)] {
    try png(pixels: 1024) { draw([layer], over: canvas, in: $0) }
        .write(to: here.appendingPathComponent("AppIcon.icon/Assets/\(name).png"))
}
try svg().write(
    to: here.appendingPathComponent("../../agents/backstage/assets/backstage.svg"), atomically: true, encoding: .utf8)
exit(iconutil.terminationStatus)
