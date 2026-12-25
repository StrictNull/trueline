// swiftc Trueline.swift Shot.swift -o shot && ./shot <folder> <Inter .ttf files>
import AppKit
import SwiftUI

struct TruelineButton: ButtonStyle {
    @Environment(\.trueline) private var trueline
    @Environment(\.isEnabled) private var isEnabled
    var colors = Trueline.color.action.primary

    func makeBody(configuration: Configuration) -> some View {
        let shape = RoundedRectangle(cornerRadius: trueline.radius.control)
        configuration.label
            .truelineText(trueline.type.label.md)
            .foregroundStyle(colors.fg)
            .padding(.horizontal, trueline.space.inset.md)
            .frame(minHeight: trueline.size.control.md)
            .background(configuration.isPressed ? colors.bgPressed : colors.bg, in: shape)
            .overlay { shape.strokeBorder(colors.border, lineWidth: trueline.border.width.thin) }
            .opacity(isEnabled ? 1 : trueline.opacity.disabled)
            .truelineAnimation(\.motion.transition.control, value: configuration.isPressed)
    }
}

struct TruelineCheckbox: ToggleStyle {
    @Environment(\.trueline) private var trueline

    func makeBody(configuration: Configuration) -> some View {
        let shape = RoundedRectangle(cornerRadius: trueline.radius.sm)
        Button { configuration.isOn.toggle() } label: {
            HStack(spacing: trueline.space.inline.md) {
                Image(systemName: "checkmark")
                    .font(.system(size: 11, weight: .bold))
                    .foregroundStyle(Trueline.color.action.primary.fg)
                    .opacity(configuration.isOn ? 1 : 0)
                    .frame(width: 20, height: 20)
                    .background(configuration.isOn ? Trueline.color.action.primary.bg : Trueline.color.surface.field, in: shape)
                    .overlay {
                        shape.strokeBorder(configuration.isOn ? Trueline.color.action.primary.border : Trueline.color.border.control)
                    }
                configuration.label.truelineText(trueline.type.label.md)
            }
        }
        .buttonStyle(.plain)
    }
}

struct InviteScreen: View {
    @Environment(\.trueline) private var trueline
    @State private var email = "ada@example.com"
    @State private var remind = true

    var body: some View {
        let card = RoundedRectangle(cornerRadius: trueline.radius.card)
        let control = RoundedRectangle(cornerRadius: trueline.radius.control)
        VStack(alignment: .leading, spacing: trueline.space.stack.md) {
            VStack(alignment: .leading, spacing: trueline.space.stack.sm) {
                Text("Invite a guest").truelineText(trueline.type.title.md)
                Text("They get an email with a link to their ticket.")
                    .truelineText(trueline.type.body.sm)
                    .foregroundStyle(Trueline.color.text.muted)
            }
            VStack(alignment: .leading, spacing: trueline.space.stack.sm) {
                Text("Email").truelineText(trueline.type.label.md)
                TextField("Email", text: $email)
                    .textFieldStyle(.plain)
                    .truelineText(trueline.type.body.sm)
                    .padding(.horizontal, trueline.space.inset.md)
                    .frame(minHeight: trueline.size.control.md)
                    .background(Trueline.color.surface.field, in: control)
                    .overlay { control.strokeBorder(Trueline.color.border.control, lineWidth: trueline.border.width.thin) }
            }
            Toggle("Remind them the day before", isOn: $remind).toggleStyle(TruelineCheckbox())
            HStack(spacing: trueline.space.inline.md) {
                Spacer()
                Button("Cancel") {}.buttonStyle(TruelineButton(colors: Trueline.color.action.secondary))
                Button("Send invitation") {}.buttonStyle(TruelineButton())
            }
            .padding(.top, trueline.space.stack.sm)
        }
        .foregroundStyle(Trueline.color.text.onRaised)
        .padding(trueline.space.inset.card)
        .frame(width: 400)
        .background(Trueline.color.surface.raised, in: card)
        .overlay { card.strokeBorder(Trueline.color.border.default, lineWidth: trueline.border.width.thin) }
        .truelineShadow(trueline.shadow.raised, in: card)
        .frame(width: 480, height: 400)
        .background(Trueline.color.surface.page)
    }
}

@main
struct Shot {
    @MainActor static func main() throws {
        let folder = CommandLine.arguments[1]
        for font in CommandLine.arguments.dropFirst(2) {
            CTFontManagerRegisterFontsForURL(URL(fileURLWithPath: font) as CFURL, .process, nil)
        }
        NSApplication.shared.setActivationPolicy(.prohibited)
        for (name, appearance) in [("light", NSAppearance.Name.aqua), ("dark", .darkAqua)] {
            // A text field is an AppKit view, which ImageRenderer leaves out. This window is never shown.
            let view = NSHostingView(rootView: InviteScreen())
            let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 480, height: 400), styleMask: .borderless, backing: .buffered, defer: true)
            window.appearance = NSAppearance(named: appearance)
            window.contentView = view
            view.layoutSubtreeIfNeeded()
            let image = NSBitmapImageRep(
                bitmapDataPlanes: nil, pixelsWide: 960, pixelsHigh: 800, bitsPerSample: 8, samplesPerPixel: 4,
                hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0
            )!.retagging(with: .displayP3)!
            image.size = view.bounds.size
            view.cacheDisplay(in: view.bounds, to: image)
            try image.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: "\(folder)/swiftui-\(name).png"))
        }
    }
}
