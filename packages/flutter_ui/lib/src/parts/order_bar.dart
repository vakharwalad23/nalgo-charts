import 'package:material_ui/material_ui.dart';
import 'package:nalgo_charts/nalgo_charts.dart';

import '../data.dart';
import '../setup.dart';
import 'controls.dart';
import 'forms.dart';
import 'scope.dart';

/// Buys and sells from the chart. Each order goes to the app as an event.
class OrderBar extends StatefulWidget {
  /// A bar.
  const OrderBar({super.key});

  @override
  State<OrderBar> createState() => _OrderBarState();
}

class _OrderBarState extends State<OrderBar> {
  final TextEditingController _quantity = TextEditingController();
  final FocusNode _focus = FocusNode();
  bool _wrong = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (!_focus.hasFocus && !_wrong) {
      _quantity.text = ChartUi.of(context).deck.setup.quantity;
    }
  }

  @override
  void dispose() {
    _quantity.dispose();
    _focus.dispose();
    super.dispose();
  }

  void _typed(String text) {
    final deck = ChartUi.of(context).deck;
    final right = isQuantity(text.trim());
    setState(() => _wrong = !right);
    if (right) {
      deck.change(deck.setup.copyWith(quantity: text.trim()));
    }
  }

  Future<void> _market(ChartSide side) async {
    final ui = ChartUi.of(context);
    final deck = ui.deck;
    if (!deck.setup.oneClick) {
      final sure = await confirm(
        context,
        title: ui.words('trade.confirm.${side.wire}', {
          'quantity': deck.setup.quantity,
          'symbol': deck.symbol.label,
        }),
        effect: ui.words('trade.confirm.effect'),
        yes: ui.words('trade.send'),
        kind: side == ChartSide.buy ? UiKind.up : UiKind.down,
      );
      if (!sure) {
        return;
      }
    }
    deck.orderNow(side);
  }

  @override
  Widget build(BuildContext context) {
    final ui = ChartUi.of(context);
    final (deck, c, words) = (ui.deck, ui.colors, ui.words);
    final live = deck.chart?.price != null && !deck.replaying && !_wrong;
    return Semantics(
      container: true,
      explicitChildNodes: true,
      label: words('trade'),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: ChartSpace.sm, vertical: ChartSpace.xs),
        child: Wrap(
          spacing: ChartSpace.xs,
          runSpacing: ChartSpace.xs,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: [
            for (final side in [ChartSide.sell, ChartSide.buy])
              UiButton(
                words('trade.${side.wire}'),
                live ? () => _market(side) : null,
                label: words('trade.${side.wire}.market'),
                kind: side == ChartSide.buy ? UiKind.up : UiKind.down,
              ),
            SizedBox(
              width: 96,
              child: Semantics(
                label: words('trade.quantity'),
                child: Tooltip(
                  message: words(_wrong ? 'trade.quantity.error' : 'trade.quantity'),
                  child: TextField(
                    controller: _quantity,
                    focusNode: _focus,
                    onChanged: _typed,
                    textAlign: TextAlign.end,
                    keyboardType: const TextInputType.numberWithOptions(decimal: true),
                    style: TextStyle(color: c.text, fontSize: ChartFont.md),
                    decoration: InputDecoration(
                      // The reason is in the tooltip and for a screen reader; the bar keeps its height
                      error: _wrong ? const SizedBox.shrink() : null,
                      semanticCounterText: _wrong ? words('trade.quantity.error') : null,
                    ),
                  ),
                ),
              ),
            ),
            for (final side in [ChartSide.sell, ChartSide.buy])
              UiButton(
                words('trade.${side.wire}.price'),
                live ? () => deck.arm(side) : null,
                toggled: deck.armed == side,
                icon: Glyphs.price,
              ),
            UiButton(
              words('trade.oneclick'),
              () => deck.change(deck.setup.copyWith(oneClick: !deck.setup.oneClick)),
              toggled: deck.setup.oneClick,
              icon: deck.setup.oneClick ? Glyphs.check : null,
            ),
          ],
        ),
      ),
    );
  }
}
