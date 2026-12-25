// GENERATED

import SwiftUI

#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif
#if os(watchOS)
import WatchKit
#endif

/// Colours follow light, dark and increased contrast by themselves:
///
///     Text("Orders").truelineText(Trueline.type.title.md).foregroundStyle(Trueline.color.text.default)
///
/// Sizes and motion also depend on density and reduced motion. Inside a view, read them from the environment:
///
///     @Environment(\.trueline) private var trueline
///     VStack(spacing: trueline.space.stack.md) { … }
public enum Trueline {
    // NAMES
}

/// What the person or the app has chosen.
public struct TruelineMode: Sendable, Equatable {
    public var dark = false
    public var moreContrast = false
    public var compact = false
    public var reducedMotion = false

    public init(dark: Bool = false, moreContrast: Bool = false, compact: Bool = false, reducedMotion: Bool = false) {
        self.dark = dark
        self.moreContrast = moreContrast
        self.compact = compact
        self.reducedMotion = reducedMotion
    }

    /// For code outside a view: the standard mode, with the system's setting for motion.
    @MainActor static var system: TruelineMode {
        #if os(watchOS)
        return TruelineMode(reducedMotion: WKAccessibilityIsReduceMotionEnabled())
        #elseif canImport(UIKit)
        return TruelineMode(reducedMotion: UIAccessibility.isReduceMotionEnabled)
        #else
        return TruelineMode(reducedMotion: NSWorkspace.shared.accessibilityDisplayShouldReduceMotion)
        #endif
    }
}

/// The tokens for the mode a view is in.
public struct TruelineTheme: Sendable {
    public let mode: TruelineMode

    // THEME
}

private struct CompactKey: EnvironmentKey {
    static let defaultValue = false
}

extension EnvironmentValues {
    public var truelineCompact: Bool {
        get { self[CompactKey.self] }
        set { self[CompactKey.self] = newValue }
    }

    public var trueline: TruelineTheme {
        TruelineTheme(mode: TruelineMode(
            dark: colorScheme == .dark,
            moreContrast: colorSchemeContrast == .increased,
            compact: truelineCompact,
            reducedMotion: accessibilityReduceMotion
        ))
    }
}

extension View {
    /// Smaller controls and spacing for everything inside.
    public func truelineCompact(_ compact: Bool = true) -> some View {
        environment(\.truelineCompact, compact)
    }

    /// Font, line height and letter spacing. Grows with Dynamic Type.
    public func truelineText(_ style: Trueline.TextStyle) -> some View {
        modifier(TextStyleModifier(style: style))
    }

    /// Give it the same shape as the background of the view.
    public func truelineShadow(_ shadow: Trueline.Shadow, in shape: some InsettableShape) -> some View {
        modifier(ShadowModifier(shadow: shadow, shape: shape))
    }

    /// Animates changes of `value`. With reduced motion the change is immediate.
    public func truelineAnimation(_ motion: KeyPath<TruelineTheme, Trueline.Motion>, value: some Equatable) -> some View {
        modifier(MotionModifier(motion: motion, value: value))
    }
}

extension Trueline {
    public enum FontFamily: Sendable, Equatable {
        /// A font in the app. SwiftUI shows the system font until the app includes it.
        case named(String)
        case system(Font.Design)

        public func font(size: CGFloat, weight: Font.Weight = .regular) -> Font {
            switch self {
            case .named(let name): .custom(name, fixedSize: size).weight(weight)
            case .system(let design): .system(size: size, weight: weight, design: design)
            }
        }
    }

    public struct TextStyle: Sendable, Equatable {
        public let family: FontFamily
        public let size: CGFloat
        public let weight: Font.Weight
        public let tracking: CGFloat
        /// Times the size.
        public let lineHeight: CGFloat
        /// The system style it grows with.
        public let relativeTo: Font.TextStyle
    }

    public struct ShadowLayer: Sendable {
        public let color: Color
        public let x: CGFloat
        public let y: CGFloat
        public let blur: CGFloat
        public let spread: CGFloat
        public var inset = false
    }

    public struct Shadow: Sendable {
        public let layers: [ShadowLayer]

        init(_ layers: [ShadowLayer]) {
            self.layers = layers
        }
    }

    public struct Border: Sendable {
        public let width: CGFloat
        public let dash: [CGFloat]
        public let color: Color

        public var stroke: StrokeStyle { StrokeStyle(lineWidth: width, dash: dash) }
    }

    public struct Curve: Sendable, Equatable {
        public let x1, y1, x2, y2: Double

        init(_ x1: Double, _ y1: Double, _ x2: Double, _ y2: Double) {
            (self.x1, self.y1, self.x2, self.y2) = (x1, y1, x2, y2)
        }

        public func animation(duration: TimeInterval) -> Animation {
            .timingCurve(x1, y1, x2, y2, duration: duration)
        }
    }

    public struct Motion: Sendable, Equatable {
        public let duration: TimeInterval
        public let delay: TimeInterval
        public let curve: Curve

        /// `withAnimation(Trueline.motion.transition.overlay.animation) { … }`. Empty with reduced motion.
        public var animation: Animation? {
            duration > 0 ? curve.animation(duration: duration).delay(delay) : nil
        }
    }

    // TYPES
}

private struct TextStyleModifier: ViewModifier {
    let style: Trueline.TextStyle
    @ScaledMetric private var size: CGFloat

    init(style: Trueline.TextStyle) {
        self.style = style
        _size = ScaledMetric(wrappedValue: style.size, relativeTo: style.relativeTo)
    }

    func body(content: Content) -> some View {
        // Fonts bring about 1.2 times their size themselves.
        let extra = max(0, size * (style.lineHeight - 1.2))
        content
            .font(style.family.font(size: size, weight: style.weight))
            .tracking(style.tracking * size / style.size)
            .lineSpacing(extra)
            .padding(.vertical, extra / 2)
    }
}

private struct ShadowModifier<S: InsettableShape>: ViewModifier {
    let shadow: Trueline.Shadow
    let shape: S

    func body(content: Content) -> some View {
        content
            .background {
                ForEach(layers(inset: false), id: \.self) { i in
                    let layer = shadow.layers[i]
                    shape.inset(by: -layer.spread).fill(layer.color).blur(radius: layer.blur / 2).offset(x: layer.x, y: layer.y)
                }
            }
            .overlay {
                ForEach(layers(inset: true), id: \.self) { i in
                    // A frame around the shape, blurred and cut off at the edge.
                    let layer = shadow.layers[i]
                    let width = layer.blur + abs(layer.x) + abs(layer.y) + 1
                    shape.inset(by: layer.spread - width / 2).stroke(layer.color, lineWidth: width)
                        .blur(radius: layer.blur / 2).offset(x: layer.x, y: layer.y)
                }
                .clipShape(shape)
                .allowsHitTesting(false)
            }
    }

    private func layers(inset: Bool) -> [Int] {
        shadow.layers.indices.filter { shadow.layers[$0].inset == inset }
    }
}

private struct MotionModifier<Value: Equatable>: ViewModifier {
    @Environment(\.trueline) private var trueline
    let motion: KeyPath<TruelineTheme, Trueline.Motion>
    let value: Value

    func body(content: Content) -> some View {
        content.animation(trueline[keyPath: motion].animation, value: value)
    }
}

private struct Shade {
    let red, green, blue, alpha: Double
    let wide: Bool

    #if canImport(UIKit)
    var native: UIColor {
        wide ? UIColor(displayP3Red: red, green: green, blue: blue, alpha: alpha) : UIColor(red: red, green: green, blue: blue, alpha: alpha)
    }
    #elseif canImport(AppKit)
    var native: NSColor {
        wide ? NSColor(displayP3Red: red, green: green, blue: blue, alpha: alpha) : NSColor(srgbRed: red, green: green, blue: blue, alpha: alpha)
    }
    #endif
}

private func rgb(_ hex: Int, _ alpha: Double = 1) -> Shade {
    Shade(red: Double(hex >> 16) / 255, green: Double(hex >> 8 & 255) / 255, blue: Double(hex & 255) / 255, alpha: alpha, wide: false)
}

/// Display P3, for colours that sRGB cannot show.
private func p3(_ red: Double, _ green: Double, _ blue: Double, _ alpha: Double = 1) -> Shade {
    Shade(red: red, green: green, blue: blue, alpha: alpha, wide: true)
}

private func shade(_ light: Shade, dark: Shade? = nil, more: Shade? = nil, darkMore: Shade? = nil) -> Color {
    let dark = dark ?? light
    let more = more ?? light
    let darkMore = darkMore ?? dark
    #if os(watchOS)
    return Color(uiColor: dark.native)
    #elseif canImport(UIKit)
    return Color(uiColor: UIColor { traits in
        let contrast = traits.accessibilityContrast == .high
        return (traits.userInterfaceStyle == .dark ? (contrast ? darkMore : dark) : (contrast ? more : light)).native
    })
    #else
    return Color(nsColor: NSColor(name: nil) { appearance in
        switch appearance.bestMatch(from: [.aqua, .darkAqua, .accessibilityHighContrastAqua, .accessibilityHighContrastDarkAqua]) {
        case .darkAqua?: dark.native
        case .accessibilityHighContrastAqua?: more.native
        case .accessibilityHighContrastDarkAqua?: darkMore.native
        default: light.native
        }
    })
    #endif
}
