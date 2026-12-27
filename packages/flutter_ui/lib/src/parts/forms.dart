import 'package:material_ui/material_ui.dart';

import '../data.dart';
import 'controls.dart';
import 'scope.dart';

/// Opens a dialog over the chart; the focus goes back to where it was once it closes.
Future<T?> openDialog<T>(BuildContext context, WidgetBuilder builder, {double shade = 0.5}) {
  final ui = ChartUi.of(context);
  return showDialog<T>(
    context: context,
    barrierColor: Colors.black.withValues(alpha: shade),
    animationStyle: still(context) ? AnimationStyle.noAnimation : null,
    builder: (context) => ui.over(Builder(builder: builder)),
  );
}

/// The frame of every dialog: a title, a way out, what it is about, and its buttons.
class UiDialog extends StatelessWidget {
  /// A dialog.
  const UiDialog({
    super.key,
    required this.title,
    required this.child,
    this.actions = const [],
    this.status,
    this.width = ChartLayout.dialog,
    this.height,
    this.scrolls = true,
    this.onBack,
  });

  /// Its title.
  final String title;

  /// What it shows.
  final Widget child;

  /// Its buttons.
  final List<Widget> actions;

  /// What stays in sight above the buttons while the content scrolls.
  final Widget? status;

  /// Its widest.
  final double width;

  /// Its height where there is room, for one that must not jump as its content changes.
  final double? height;

  /// Whether its content scrolls here; otherwise the content does that itself.
  final bool scrolls;

  /// Goes one page back inside the dialog; null on the first page.
  final VoidCallback? onBack;

  @override
  Widget build(BuildContext context) {
    final ui = ChartUi.of(context);
    final fixed = height;
    return Dialog(
      insetPadding: const EdgeInsets.all(ChartSpace.md),
      child: ConstrainedBox(
        constraints: BoxConstraints(
          maxWidth: width,
          minHeight: fixed ?? 0,
          maxHeight: fixed ?? 720,
        ),
        child: Padding(
          padding: const EdgeInsets.all(ChartSpace.lg),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: ChartSpace.md,
            children: [
              Row(
                spacing: ChartSpace.xs,
                children: [
                  if (onBack != null) UiIcon(Glyphs.back, ui.words('back'), onBack),
                  Expanded(
                    child: Semantics(
                      header: true,
                      namesRoute: true,
                      child: Text(
                        title,
                        style: TextStyle(
                          color: ui.colors.text,
                          fontSize: ChartFont.lg,
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                    ),
                  ),
                  UiIcon(Glyphs.close, ui.words('close'), () => Navigator.of(context).pop()),
                ],
              ),
              Flexible(
                fit: fixed == null ? FlexFit.loose : FlexFit.tight,
                child: scrolls ? SingleChildScrollView(child: child) : child,
              ),
              if (status case final status?)
                ConstrainedBox(
                  constraints: const BoxConstraints(maxHeight: 80),
                  child: SingleChildScrollView(child: status),
                ),
              if (actions.isNotEmpty)
                OverflowBar(
                  alignment: MainAxisAlignment.end,
                  overflowAlignment: OverflowBarAlignment.end,
                  spacing: ChartSpace.sm,
                  overflowSpacing: ChartSpace.sm,
                  children: actions,
                ),
            ],
          ),
        ),
      ),
    );
  }
}

/// Asks before something that cannot be taken lightly; true for yes.
Future<bool> confirm(
  BuildContext context, {
  required String title,
  required String effect,
  required String yes,
  UiKind kind = UiKind.main,
}) async =>
    await openDialog<bool>(context, (context) {
      final ui = ChartUi.of(context);
      return UiDialog(
        title: title,
        width: 400,
        actions: [
          UiButton(ui.words('cancel'), () => Navigator.of(context).pop(false), kind: UiKind.quiet),
          UiButton(yes, () => Navigator.of(context).pop(true), kind: kind),
        ],
        child: Text(
          effect,
          style: TextStyle(color: ui.colors.text, fontSize: ChartFont.md),
        ),
      );
    }) ??
    false;

/// A small heading over a group.
class UiHeading extends StatelessWidget {
  /// A heading.
  const UiHeading(this.text, {super.key});

  /// Its words.
  final String text;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: ChartSpace.md, bottom: ChartSpace.xs),
    child: Semantics(
      header: true,
      child: Text(
        text,
        style: TextStyle(
          color: ChartUi.of(context).colors.muted,
          fontSize: ChartFont.sm,
          fontWeight: FontWeight.w600,
        ),
      ),
    ),
  );
}

/// A name over a field.
class UiLabelled extends StatelessWidget {
  /// A field named `label`.
  const UiLabelled({super.key, required this.label, required this.child});

  /// Its name.
  final String label;

  /// The field.
  final Widget child;

  @override
  Widget build(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    crossAxisAlignment: CrossAxisAlignment.stretch,
    spacing: ChartSpace.xs,
    children: [
      ExcludeSemantics(
        child: Text(
          label,
          style: TextStyle(color: ChartUi.of(context).colors.muted, fontSize: ChartFont.sm),
        ),
      ),
      child,
    ],
  );
}

/// A text field with its name above, and its error or a hint below.
class UiField extends StatelessWidget {
  /// A field.
  const UiField({
    super.key,
    required this.label,
    required this.controller,
    this.error,
    this.helper,
    this.hint,
    this.icon,
    this.autofocus = false,
    this.number = false,
    this.onSubmitted,
    this.onChanged,
  });

  /// Its name.
  final String label;

  /// Its text.
  final TextEditingController controller;

  /// What is wrong with the text.
  final String? error;

  /// What the text is for.
  final String? helper;

  /// An example while it is empty.
  final String? hint;

  /// A picture at its start.
  final Glyph? icon;

  /// Whether it takes the focus as it shows.
  final bool autofocus;

  /// Whether a phone offers digits for it.
  final bool number;

  /// Enter was pressed.
  final ValueChanged<String>? onSubmitted;

  /// The text changed.
  final ValueChanged<String>? onChanged;

  @override
  Widget build(BuildContext context) {
    final c = ChartUi.of(context).colors;
    return UiLabelled(
      label: label,
      child: Semantics(
        label: label,
        child: TextField(
          controller: controller,
          autofocus: autofocus,
          onSubmitted: onSubmitted,
          onChanged: onChanged,
          keyboardType: number
              ? const TextInputType.numberWithOptions(decimal: true, signed: true)
              : null,
          style: TextStyle(color: c.text, fontSize: ChartFont.md),
          decoration: InputDecoration(
            errorText: error,
            helperText: helper,
            hintText: hint,
            prefixIcon: icon == null ? null : UiGlyph(icon!, c.muted),
            prefixIconConstraints: const BoxConstraints(minWidth: 36),
          ),
        ),
      ),
    );
  }
}

/// One choice of a few, opened as a menu.
class UiSelect<T> extends StatelessWidget {
  /// A choice among `options`.
  const UiSelect({
    super.key,
    required this.label,
    required this.options,
    required this.value,
    required this.onChanged,
  });

  /// Its name.
  final String label;

  /// The choices with their words.
  final List<(T, String)> options;

  /// The one picked.
  final T value;

  /// Picks another.
  final ValueChanged<T> onChanged;

  @override
  Widget build(BuildContext context) {
    final c = ChartUi.of(context).colors;
    final shown = options.where((one) => one.$1 == value).firstOrNull?.$2 ?? '';
    return UiLabelled(
      label: label,
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: c.field,
          borderRadius: BorderRadius.circular(ChartRadius.sm),
          border: Border.all(color: c.edge),
        ),
        child: UiMenu(
          label: '$label: $shown',
          entries: () => [
            for (final (one, text) in options)
              UiEntry(text, () => onChanged(one), checked: one == value),
          ],
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: ChartSpace.md),
            child: Row(
              children: [
                Expanded(
                  child: Text(
                    shown,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(color: c.text, fontSize: ChartFont.md),
                  ),
                ),
                UiGlyph(Glyphs.open, c.muted),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// A box to tick with its words beside it.
class UiCheck extends StatelessWidget {
  /// A box.
  const UiCheck({super.key, required this.label, required this.value, required this.onChanged});

  /// Its words.
  final String label;

  /// Whether it is ticked.
  final bool value;

  /// Ticks it or not.
  final ValueChanged<bool> onChanged;

  @override
  Widget build(BuildContext context) => MergeSemantics(
    child: InkWell(
      canRequestFocus: false,
      onTap: () => onChanged(!value),
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: ChartSizes.touch),
        child: Row(
          spacing: ChartSpace.sm,
          children: [
            Checkbox(
              value: value,
              onChanged: (on) => onChanged(on ?? false),
              materialTapTargetSize: MaterialTapTargetSize.shrinkWrap,
            ),
            Expanded(
              child: Text(
                label,
                style: TextStyle(color: ChartUi.of(context).colors.text, fontSize: ChartFont.md),
              ),
            ),
          ],
        ),
      ),
    ),
  );
}

/// Its children in two columns where they fit, else in one.
class UiColumns extends StatelessWidget {
  /// Columns.
  const UiColumns({super.key, required this.children});

  /// What stands in them.
  final List<Widget> children;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final width = box.maxWidth >= ChartLayout.columns
          ? (box.maxWidth - ChartSpace.lg) / 2
          : box.maxWidth;
      return Wrap(
        spacing: ChartSpace.lg,
        runSpacing: ChartSpace.sm,
        crossAxisAlignment: WrapCrossAlignment.center,
        children: [for (final child in children) SizedBox(width: width, child: child)],
      );
    },
  );
}
