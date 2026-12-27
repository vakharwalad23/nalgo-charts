import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../deck.dart';
import '../words.dart';

/// Hands the deck, the colors and the size of touch targets to the controls below it.
class ChartUi extends InheritedNotifier<ChartDeck> {
  /// A scope over `child`, whose controls build again whenever the deck has something new.
  const ChartUi({
    super.key,
    required this.deck,
    required this.colors,
    required this.touch,
    required super.child,
  }) : super(notifier: deck);

  /// The chart the controls act on.
  final ChartDeck deck;

  /// The colors of the controls.
  final ChartUiColors colors;

  /// Whether a finger presses them.
  final bool touch;

  /// The scope above `context`.
  static ChartUi of(BuildContext context) => context.dependOnInheritedWidgetOfExactType<ChartUi>()!;

  /// The texts.
  ChartWords get words => deck.words;

  /// Height of a control.
  double get control => touch ? ChartSizes.touch : ChartSizes.dense;

  /// Height of a menu entry.
  double get entry => touch ? ChartSizes.touch + ChartSpace.sm : ChartSizes.control;

  /// The scope and its theme again over `child`, for a route that opens outside of it.
  Widget over(Widget child) => ChartUi(
    deck: deck,
    colors: colors,
    touch: touch,
    child: Theme(
      data: chartUiTheme(colors, touch: touch),
      child: child,
    ),
  );

  @override
  bool updateShouldNotify(covariant ChartUi oldWidget) =>
      super.updateShouldNotify(oldWidget) || oldWidget.colors != colors || oldWidget.touch != touch;
}

/// Whether the reader asked for less motion.
bool still(BuildContext context) => MediaQuery.maybeDisableAnimationsOf(context) ?? false;

/// The Material theme of the controls.
ThemeData chartUiTheme(ChartUiColors c, {required bool touch}) {
  final dark = c.ground.computeLuminance() < 0.5;
  final edge = OutlineInputBorder(
    borderRadius: BorderRadius.circular(ChartRadius.sm),
    borderSide: BorderSide(color: c.edge),
  );
  OutlineInputBorder border(Color color) =>
      edge.copyWith(borderSide: BorderSide(color: color, width: 2));
  final text = TextStyle(color: c.text, fontSize: ChartFont.md);
  return ThemeData(
    brightness: dark ? Brightness.dark : Brightness.light,
    colorScheme: ColorScheme(
      brightness: dark ? Brightness.dark : Brightness.light,
      primary: c.accent,
      onPrimary: c.onAccent,
      secondary: c.accent,
      onSecondary: c.onAccent,
      error: c.downText,
      onError: c.ground,
      surface: c.surface,
      onSurface: c.text,
      onSurfaceVariant: c.muted,
      outline: c.edge,
      outlineVariant: c.line,
    ),
    visualDensity: touch ? VisualDensity.standard : VisualDensity.compact,
    splashFactory: NoSplash.splashFactory,
    focusColor: c.accentSoft,
    hoverColor: c.field,
    textSelectionTheme: TextSelectionThemeData(
      cursorColor: c.accentText,
      selectionColor: c.accentSoft,
    ),
    dialogTheme: DialogThemeData(
      backgroundColor: c.surface,
      surfaceTintColor: Colors.transparent,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(ChartRadius.md),
        side: BorderSide(color: c.line),
      ),
    ),
    popupMenuTheme: PopupMenuThemeData(
      color: c.raised,
      surfaceTintColor: Colors.transparent,
      textStyle: text,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(ChartRadius.sm),
        side: BorderSide(color: c.line),
      ),
    ),
    bottomSheetTheme: BottomSheetThemeData(
      backgroundColor: c.surface,
      surfaceTintColor: Colors.transparent,
      dragHandleColor: c.edge,
    ),
    tooltipTheme: TooltipThemeData(
      waitDuration: const Duration(milliseconds: 500),
      textStyle: TextStyle(color: c.text, fontSize: ChartFont.xs),
      decoration: BoxDecoration(
        color: c.raised,
        borderRadius: BorderRadius.circular(ChartRadius.xs),
        border: Border.all(color: c.line),
      ),
    ),
    dividerTheme: DividerThemeData(color: c.line, space: ChartSpace.sm, thickness: 1),
    checkboxTheme: CheckboxThemeData(
      side: BorderSide(color: c.edge, width: 1.5),
      fillColor: WidgetStateProperty.resolveWith(
        (states) => states.contains(WidgetState.selected) ? c.accent : Colors.transparent,
      ),
      checkColor: WidgetStatePropertyAll(c.onAccent),
    ),
    inputDecorationTheme: InputDecorationThemeData(
      isDense: true,
      filled: true,
      fillColor: c.field,
      enabledBorder: edge,
      focusedBorder: border(c.focus),
      errorBorder: edge.copyWith(borderSide: BorderSide(color: c.downText)),
      focusedErrorBorder: border(c.downText),
      hintStyle: TextStyle(color: c.muted, fontSize: ChartFont.md),
      errorStyle: TextStyle(color: c.downText, fontSize: ChartFont.sm),
      helperStyle: TextStyle(color: c.muted, fontSize: ChartFont.sm),
      errorMaxLines: 3,
      helperMaxLines: 3,
      contentPadding: EdgeInsets.symmetric(
        horizontal: ChartSpace.md,
        vertical: touch ? ChartSpace.md : ChartSpace.sm,
      ),
    ),
  );
}
