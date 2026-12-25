// GENERATED
// ignore_for_file: type=lint, unused_element, unused_import, unused_local_variable

import 'package:flutter/foundation.dart' show lerpDuration;
import 'package:flutter/material.dart';

/// The tokens of the theme around a widget: `context.trueline.color.action.primary.bg`.
extension TruelineContext on BuildContext {
  Trueline get trueline => Trueline._(this);
}

class Trueline {
  const Trueline._(this._context);

  final BuildContext _context;

  bool get _reducedMotion => MediaQuery.maybeDisableAnimationsOf(_context) ?? false;

  // NAMES
}

/// Material's theme, filled with tokens.
///
/// ```dart
/// MaterialApp(
///   theme: truelineTheme(),
///   darkTheme: truelineTheme(dark: true),
///   highContrastTheme: truelineTheme(moreContrast: true),
///   highContrastDarkTheme: truelineTheme(dark: true, moreContrast: true),
/// )
/// ```
///
/// Reduced motion needs no theme: `context.trueline.motion` follows the setting of the system.
ThemeData truelineTheme({bool dark = false, bool moreContrast = false, bool compact = false}) {
  // CHOSEN
  final material = ThemeData(
    colorScheme: (dark ? const ColorScheme.dark() : const ColorScheme.light()).copyWith(
      // COLORS
    ),
    textTheme: TextTheme(
      // TEXTS
    ),
    scaffoldBackgroundColor: {color.surface.page},
    dividerColor: {color.border.default},
    // The sizes are compact already.
    visualDensity: VisualDensity.standard,
    extensions: [
      // EXTENSIONS
    ],
  );
  final buttons = _Buttons(
    text: {type.label.md},
    height: {size.control.md},
    padding: {space.inset.md},
    radius: {radius.control},
    border: {border.width.thin},
    ring: BorderSide(color: {color.focus.ring}, width: {border.width.focus}, strokeAlign: 3),
    disabled: {opacity.disabled},
  );
  // `copyWith` on each part, because the names of these classes differ between versions of Flutter.
  return material.copyWith(
    cardTheme: material.cardTheme.copyWith(
      color: {color.surface.raised},
      elevation: 0,
      margin: EdgeInsets.zero,
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular({radius.card}), side: BorderSide(color: {color.border.default})),
    ),
    dialogTheme: material.dialogTheme.copyWith(
      backgroundColor: {color.surface.overlay},
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular({radius.overlay})),
      titleTextStyle: {type.title.md}.copyWith(color: {color.text.on-overlay}),
      contentTextStyle: {type.body.md}.copyWith(color: {color.text.on-overlay}),
    ),
    dividerTheme: material.dividerTheme.copyWith(
      color: {color.border.default},
      space: {border.width.thin},
      thickness: {border.width.thin},
    ),
    tooltipTheme: material.tooltipTheme.copyWith(
      decoration: BoxDecoration(color: {color.surface.inverse}, borderRadius: BorderRadius.circular({radius.control})),
      textStyle: {type.caption.md}.copyWith(color: {color.text.on-inverse}),
    ),
    textSelectionTheme: material.textSelectionTheme.copyWith(
      cursorColor: {color.text.default},
      selectionColor: {color.selection.bg},
      selectionHandleColor: {color.action.primary.bg},
    ),
    inputDecorationTheme: material.inputDecorationTheme.copyWith(
      filled: true,
      fillColor: {color.surface.field},
      isDense: true,
      // A text field uses bodyLarge, and Flutter rounds the line up.
      contentPadding: EdgeInsets.symmetric(horizontal: {space.inset.md}, vertical: ({size.control.md} - ({type.body.md}.fontSize! * {type.body.md}.height!).ceil()) / 2),
      hintStyle: {type.body.sm}.copyWith(color: {color.text.muted}),
      labelStyle: {type.body.sm}.copyWith(color: {color.text.muted}),
      helperStyle: {type.caption.md}.copyWith(color: {color.text.muted}),
      errorStyle: {type.caption.md}.copyWith(color: {color.status.danger.fg}),
      enabledBorder: _edge({radius.control}, {color.border.control}, {border.width.thin}),
      disabledBorder: _edge({radius.control}, {color.border.default}, {border.width.thin}),
      focusedBorder: _edge({radius.control}, {color.focus.ring}, {border.width.focus}),
      errorBorder: _edge({radius.control}, {color.status.danger.fg}, {border.width.thin}),
      focusedErrorBorder: _edge({radius.control}, {color.status.danger.fg}, {border.width.focus}),
    ),
    checkboxTheme: material.checkboxTheme.copyWith(
      fillColor: _when({WidgetState.selected: {color.action.primary.bg}}, {color.surface.field}),
      checkColor: WidgetStatePropertyAll({color.action.primary.fg}),
      side: BorderSide(color: {color.border.control}, width: {border.width.thin}),
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular({radius.sm})),
    ),
    filledButtonTheme: FilledButtonThemeData(style: _button({color.action.primary.bg}, {color.action.primary.bg-hover}, {color.action.primary.bg-pressed}, {color.action.primary.fg}, {color.action.primary.fg-hover}, {color.action.primary.border}, buttons)),
    outlinedButtonTheme: OutlinedButtonThemeData(style: _button({color.action.secondary.bg}, {color.action.secondary.bg-hover}, {color.action.secondary.bg-pressed}, {color.action.secondary.fg}, {color.action.secondary.fg-hover}, {color.action.secondary.border}, buttons)),
    textButtonTheme: TextButtonThemeData(style: _button({color.action.ghost.bg}, {color.action.ghost.bg-hover}, {color.action.ghost.bg-pressed}, {color.action.ghost.fg}, {color.action.ghost.fg-hover}, {color.action.ghost.border}, buttons)),
  );
}

OutlineInputBorder _edge(double radius, Color color, double width) =>
    OutlineInputBorder(borderRadius: BorderRadius.circular(radius), borderSide: BorderSide(color: color, width: width));

/// The first state that applies decides.
WidgetStateProperty<T> _when<T>(Map<WidgetState, T> states, T otherwise) => WidgetStateProperty.resolveWith(
      (now) => states.entries.where((e) => now.contains(e.key)).map((e) => e.value).firstOrNull ?? otherwise,
    );

/// What all buttons share.
class _Buttons {
  const _Buttons({
    this.text = const TextStyle(),
    this.height = 40,
    this.padding = 16,
    this.radius = 8,
    this.border = 1,
    this.ring = const BorderSide(width: 2, strokeAlign: 3),
    this.disabled = 0.5,
  });

  final TextStyle text;
  final double height;
  final double padding;
  final double radius;
  final double border;

  /// Two points outside the button.
  final BorderSide ring;
  final double disabled;
}

ButtonStyle _button(Color bg, Color hover, Color pressed, Color fg, Color fgHover, Color border, _Buttons b) {
  Color faded(Color color) => Color.lerp(color.withAlpha(0), color, b.disabled)!;
  final edge = BorderSide(color: border, width: b.border);
  final text = _when({WidgetState.disabled: faded(fg), WidgetState.pressed: fgHover, WidgetState.hovered: fgHover}, fg);
  return ButtonStyle(
    textStyle: WidgetStatePropertyAll(b.text),
    foregroundColor: text,
    iconColor: text,
    backgroundColor: _when({WidgetState.disabled: faded(bg), WidgetState.pressed: pressed, WidgetState.hovered: hover}, bg),
    overlayColor: const WidgetStatePropertyAll(Colors.transparent),
    side: _when({WidgetState.disabled: BorderSide(color: faded(border), width: b.border), WidgetState.focused: b.ring}, edge),
    elevation: const WidgetStatePropertyAll(0),
    minimumSize: WidgetStatePropertyAll(Size(b.height, b.height)),
    padding: WidgetStatePropertyAll(EdgeInsets.symmetric(horizontal: b.padding)),
    shape: WidgetStatePropertyAll(RoundedRectangleBorder(borderRadius: BorderRadius.circular(b.radius))),
  );
}

// VALUES

/// A change over time: `AnimatedContainer(duration: t.duration, curve: t.curve)`.
@immutable
class TruelineTransition {
  const TruelineTransition({required this.duration, required this.delay, required this.curve});

  final Duration duration;
  final Duration delay;
  final Curve curve;
}

// TYPES
