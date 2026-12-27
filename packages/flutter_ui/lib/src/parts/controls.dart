import 'package:material_ui/material_ui.dart';

import '../data.dart';
import 'glyph.dart';
import 'scope.dart';

export 'glyph.dart';

/// Something to press: at least a finger wide on a touch screen, with a ring while it has the focus
/// of the keyboard.
class UiTap extends StatefulWidget {
  /// Something to press named `label`.
  const UiTap({
    super.key,
    required this.label,
    required this.onTap,
    required this.child,
    this.tooltip = true,
    this.selected,
    this.toggled,
    this.color,
    this.square = false,
    this.radius = ChartRadius.xs,
  });

  /// What a screen reader calls it.
  final String label;

  /// What it does; null while it cannot.
  final VoidCallback? onTap;

  /// What it shows.
  final Widget child;

  /// Whether the label shows on hover, for one without a text of its own.
  final bool tooltip;

  /// Whether it is the picked one of several; null when there is no such thing.
  final bool? selected;

  /// Whether it is switched on; null for no switch.
  final bool? toggled;

  /// Its ground.
  final Color? color;

  /// Whether it is as wide as high.
  final bool square;

  /// Its corners.
  final double radius;

  @override
  State<UiTap> createState() => _UiTapState();
}

class _UiTapState extends State<UiTap> {
  bool _ringed = false;

  @override
  Widget build(BuildContext context) {
    final ui = ChartUi.of(context);
    final corners = BorderRadius.circular(widget.radius);
    final face = Semantics(
      // Else a lone button melts into the title beside it
      container: true,
      button: true,
      enabled: widget.onTap != null,
      selected: widget.selected,
      toggled: widget.toggled,
      label: widget.label,
      excludeSemantics: true,
      onTap: widget.onTap,
      child: Material(
        color: widget.color ?? Colors.transparent,
        borderRadius: corners,
        child: InkWell(
          onTap: widget.onTap,
          borderRadius: corners,
          onFocusChange: (on) => setState(() => _ringed = on),
          child: Container(
            constraints: BoxConstraints(
              minHeight: ui.control,
              minWidth: widget.square ? ui.control : 0,
            ),
            foregroundDecoration: _ringed
                ? BoxDecoration(
                    borderRadius: corners,
                    border: Border.all(color: ui.colors.focus, width: 2),
                  )
                : null,
            child: Center(widthFactor: 1, heightFactor: 1, child: widget.child),
          ),
        ),
      ),
    );
    return widget.tooltip
        ? Tooltip(message: widget.label, excludeFromSemantics: true, child: face)
        : face;
  }
}

/// A button that is an icon.
class UiIcon extends StatelessWidget {
  /// A button; `on` marks a switch, and what is switched on stands out.
  const UiIcon(this.icon, this.label, this.onTap, {super.key, this.on});

  /// Its picture.
  final Glyph icon;

  /// What it does, in words.
  final String label;

  /// Does it; null while it cannot.
  final VoidCallback? onTap;

  /// Whether it is switched on; null for no switch.
  final bool? on;

  @override
  Widget build(BuildContext context) {
    final c = ChartUi.of(context).colors;
    return UiTap(
      label: label,
      onTap: onTap,
      toggled: on,
      square: true,
      color: on ?? false ? c.accentSoft : null,
      child: UiGlyph(icon, switch ((onTap, on)) {
        (null, _) => c.edge,
        (_, true) => c.accentText,
        _ => c.muted,
      }),
    );
  }
}

/// How much a button stands out.
enum UiKind {
  /// The one main action.
  main,

  /// Any other action.
  plain,

  /// An action beside the main one that changes nothing.
  quiet,

  /// Something that is lost, or a sale.
  down,

  /// A purchase.
  up,
}

/// A button with words on one line.
class UiButton extends StatelessWidget {
  /// A button.
  const UiButton(
    this.text,
    this.onTap, {
    super.key,
    this.kind = UiKind.plain,
    this.label,
    this.icon,
    this.toggled,
  });

  /// Its words.
  final String text;

  /// What it does; null while it cannot.
  final VoidCallback? onTap;

  /// How much it stands out.
  final UiKind kind;

  /// What a screen reader says instead of the words, which also shows on hover.
  final String? label;

  /// A picture before the words.
  final Glyph? icon;

  /// Whether it is switched on; null for no switch.
  final bool? toggled;

  @override
  Widget build(BuildContext context) {
    final c = ChartUi.of(context).colors;
    final on = toggled ?? false;
    final (ground, ink) = switch (kind) {
      _ when onTap == null => (c.field, c.muted),
      _ when on => (c.accentSoft, c.accentText),
      UiKind.main => (c.accent, c.onAccent),
      UiKind.plain => (c.field, c.text),
      UiKind.quiet => (Colors.transparent, c.text),
      UiKind.down => (c.down, c.onDown),
      UiKind.up => (c.up, c.onUp),
    };
    return UiTap(
      label: label ?? text,
      tooltip: label != null,
      onTap: onTap,
      toggled: toggled,
      color: ground,
      radius: ChartRadius.sm,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: ChartSpace.md),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: ChartSpace.xs,
          children: [
            if (icon case final icon?) UiGlyph(icon, ink),
            Flexible(
              child: Text(
                text,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: TextStyle(color: ink, fontSize: ChartFont.md, fontWeight: FontWeight.w600),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// An entry of a menu.
final class UiEntry {
  /// An entry; `checked` marks a choice and `picture` stands before its text.
  const UiEntry(this.text, this.onTap, {this.checked, this.picture, this.enabled = true});

  /// Its words.
  final String text;

  /// What it does.
  final VoidCallback onTap;

  /// Whether it is on; null for a plain action.
  final bool? checked;

  /// Its picture.
  final Widget? picture;

  /// Whether it can be picked now.
  final bool enabled;
}

/// A button that opens a menu; a null entry draws a line between two groups.
class UiMenu extends StatelessWidget {
  /// A menu named `label`.
  const UiMenu({
    super.key,
    required this.label,
    required this.entries,
    required this.child,
    this.enabled = true,
    this.square = false,
  });

  /// What the button does, in words.
  final String label;

  /// The entries, made when the menu opens.
  final List<UiEntry?> Function() entries;

  /// What the button shows.
  final Widget child;

  /// Whether it opens now.
  final bool enabled;

  /// Whether the button is as wide as high.
  final bool square;

  Future<void> _open(BuildContext context) async {
    final ui = ChartUi.of(context);
    final list = entries();
    final button = context.findRenderObject()! as RenderBox;
    final overlay = Navigator.of(context).overlay!.context.findRenderObject()! as RenderBox;
    final place = Rect.fromPoints(
      button.localToGlobal(Offset(0, button.size.height), ancestor: overlay),
      button.localToGlobal(button.size.bottomRight(Offset.zero), ancestor: overlay),
    );
    final picked = await showMenu<int>(
      context: context,
      semanticLabel: label,
      constraints: const BoxConstraints(minWidth: 180, maxWidth: 320),
      position: RelativeRect.fromRect(place, Offset.zero & overlay.size),
      items: [
        for (final (i, entry) in list.indexed)
          entry == null
              ? const PopupMenuDivider()
              : PopupMenuItem(
                  value: i,
                  enabled: entry.enabled,
                  height: ui.entry,
                  child: Semantics(checked: entry.checked, child: _face(ui, entry)),
                ),
      ],
    );
    if (picked != null) {
      list[picked]!.onTap();
    }
  }

  Widget _face(ChartUi ui, UiEntry entry) => Row(
    spacing: ChartSpace.sm,
    children: [
      if (entry.checked case final on?)
        SizedBox(
          width: ChartSizes.icon,
          child: on ? UiGlyph(Glyphs.check, ui.colors.accentText) : null,
        ),
      ?entry.picture,
      Expanded(child: Text(entry.text)),
    ],
  );

  @override
  Widget build(BuildContext context) => UiTap(
    label: label,
    square: square,
    onTap: enabled ? () => _open(context) : null,
    child: child,
  );
}

/// A small panel that floats over the chart.
class UiFloat extends StatelessWidget {
  /// A panel.
  const UiFloat({
    super.key,
    required this.child,
    this.padding = const EdgeInsets.all(ChartSpace.xxs),
  });

  /// What it holds.
  final Widget child;

  /// The space around it.
  final EdgeInsetsGeometry padding;

  @override
  Widget build(BuildContext context) {
    final c = ChartUi.of(context).colors;
    return Material(
      color: c.raised,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(ChartRadius.sm),
        side: BorderSide(color: c.line),
      ),
      child: Padding(padding: padding, child: child),
    );
  }
}
