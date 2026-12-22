// Colours, the purple buttons and the artwork.
import SwiftUI

extension Color {
    init(_ red: Int, _ green: Int, _ blue: Int) {
        self.init(.sRGB, red: Double(red) / 255, green: Double(green) / 255, blue: Double(blue) / 255)
    }

    static let backgroundTop = Color(27, 27, 57)
    static let backgroundBottom = Color(22, 22, 46)
    static let panel = Color(32, 32, 64)
    static let control = Color(37, 36, 71)
    static let edge = Color(61, 60, 100)
    static let chosen = Color(54, 49, 94)
    static let muted = Color(183, 182, 211)
    static let accent = Color(148, 92, 240)
    static let accentDeep = Color(92, 92, 216)
    static let accentEdge = Color(176, 142, 255)
}

struct Pill: ButtonStyle {
    var primary = false
    var radius: CGFloat = 11

    func makeBody(configuration: Configuration) -> some View {
        let shape = RoundedRectangle(cornerRadius: radius)
        let fill = primary ? [Color.accent, Color.accentDeep] : [Color.control, Color.control]
        configuration.label
            .foregroundColor(.white)
            .background(shape.fill(LinearGradient(colors: fill, startPoint: .topLeading, endPoint: .bottomTrailing)))
            .overlay(shape.stroke(primary ? Color.accentEdge : Color.edge, lineWidth: 1))
            .opacity(configuration.isPressed ? 0.75 : 1)
    }
}

struct Panel: ViewModifier {
    func body(content: Content) -> some View {
        content
            .background(RoundedRectangle(cornerRadius: 14).fill(Color.panel))
            .overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.edge, lineWidth: 1))
    }
}

/// The soft hills behind the top right corner.
struct Waves: View {
    var body: some View {
        Canvas { context, size in
            func hill(_ points: [CGPoint], base: CGFloat, opacity: Double) {
                var path = Path()
                path.move(to: CGPoint(x: points[0].x, y: base))
                path.addLine(to: points[0])
                for (from, to) in zip(points, points.dropFirst()) {
                    let middle = (from.x + to.x) / 2
                    path.addCurve(to: to, control1: CGPoint(x: middle, y: from.y), control2: CGPoint(x: middle, y: to.y))
                }
                path.addLine(to: CGPoint(x: points[points.count - 1].x, y: base))
                let violet = Color(98, 72, 180).opacity(opacity)
                context.fill(path, with: .linearGradient(
                    Gradient(colors: [violet, violet.opacity(0)]),
                    startPoint: CGPoint(x: 0, y: 60), endPoint: CGPoint(x: 0, y: base)))
            }
            let right = size.width
            hill([CGPoint(x: right - 480, y: 176), CGPoint(x: right - 360, y: 130), CGPoint(x: right - 225, y: 42),
                  CGPoint(x: right - 128, y: 54), CGPoint(x: right - 15, y: 101), CGPoint(x: right, y: 98)],
                 base: 248, opacity: 0.3)
            hill([CGPoint(x: right - 390, y: 225), CGPoint(x: right - 248, y: 196), CGPoint(x: right - 135, y: 214),
                  CGPoint(x: right - 68, y: 172), CGPoint(x: right, y: 161)],
                 base: 260, opacity: 0.18)
        }
        .allowsHitTesting(false)
    }
}

/// The blob with headphones.
struct Mascot: View {
    var body: some View {
        Canvas { context, size in
            let c = CGPoint(x: size.width / 2, y: size.height / 2)
            func oval(_ x: CGFloat, _ y: CGFloat, _ rx: CGFloat, _ ry: CGFloat, _ color: Color) {
                let rect = CGRect(x: c.x + x - rx, y: c.y + y - ry, width: rx * 2, height: ry * 2)
                context.fill(Path(ellipseIn: rect), with: .color(color))
            }
            oval(0, 14, 56, 42, Color(150, 136, 236))
            oval(-3, 8, 51, 38, Color(178, 166, 250))
            var band = Path()
            band.addArc(center: CGPoint(x: c.x, y: c.y + 6), radius: 62,
                        startAngle: .degrees(180), endAngle: .degrees(360), clockwise: false)
            context.stroke(band, with: .color(.accent), lineWidth: 10)
            for side in [CGFloat(-1), 1] {
                let cup = CGRect(x: c.x + side * 60 - 13, y: c.y - 6, width: 27, height: 50)
                context.fill(Path(roundedRect: cup, cornerRadius: 13), with: .color(.accent))
                oval(side * 49, 19, 7, 20, Color(99, 78, 190))
            }
            let ink = Color(36, 30, 78)
            oval(-20, 6, 6, 7, ink)
            oval(21, 9, 6, 7, ink)
            var smile = Path()
            smile.addArc(center: CGPoint(x: c.x + 1, y: c.y + 14), radius: 12,
                         startAngle: .degrees(25), endAngle: .degrees(155), clockwise: false)
            context.stroke(smile, with: .color(ink), style: StrokeStyle(lineWidth: 4, lineCap: .round))
            context.draw(Text("♫").font(.system(size: 44, weight: .bold)).foregroundColor(.accent),
                         at: CGPoint(x: c.x - 96, y: c.y - 22))
            context.draw(Text("♫").font(.system(size: 40, weight: .bold)).foregroundColor(.accentEdge),
                         at: CGPoint(x: c.x + 96, y: c.y + 26))
        }
        .frame(width: 240, height: 160)
        .allowsHitTesting(false)
    }
}
