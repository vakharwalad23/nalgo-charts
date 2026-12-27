part of 'deck.dart';

const String _draftId = 'nalgo-draft';

/// Trading from a deck: it asks the app to send orders and never sends one itself.
mixin _DeckTrading on _Deck {
  /// The side the next press on the chart prices; null for none.
  ChartSide? armed;

  /// The order waiting on the chart for the reader to send it.
  ChartOrder? draft;

  List<ChartTradeLine> _lines = const [];

  /// Whether orders can be asked for.
  bool get trades => onOrder != null && has(ChartPlugin.trading);

  /// The app's own order and position lines; the reader's draft stays beside them.
  List<ChartTradeLine> get lines => _lines;
  set lines(List<ChartTradeLine> next) {
    _lines = next;
    _sendLines();
  }

  /// Lets the next press on the chart price an order, or stops that.
  void arm(ChartSide? side) {
    armed = side == armed ? null : side;
    chart?.clickTrade(armed);
    _changed();
  }

  /// Asks the app for an order at market.
  void orderNow(ChartSide side) => _send(
    ChartOrder(symbol: symbol, side: side, kind: ChartOrderKind.market, quantity: setup.quantity),
  );

  void _send(ChartOrder order) => onOrder?.call(order);

  void _put(ChartOrder? order) {
    draft = order;
    _sendLines();
    _changed();
  }

  void _sendLines() => chart?.setLines([
    ..._lines,
    if (draft case ChartOrder(:final side, :final kind, :final quantity, :final price?))
      ChartTradeLine(
        id: _draftId,
        kind: ChartLineKind.draftEntry,
        price: price,
        label: words(
          'trade.draft.${side.wire}.${kind == ChartOrderKind.limit ? 'limit' : 'stop-limit'}',
          {'quantity': quantity},
        ),
        tone: ChartLineTone.draft,
        status: ChartLineStatus.draft,
        draggable: true,
        buttons: const [ChartLineButton.send, ChartLineButton.discard],
      ),
  ]);

  ChartOrder _priced(ChartSide side, String price, {ChartOrderKind? kind}) {
    final last = chart?.price;
    final at = double.tryParse(price);
    final beyond = last != null && at != null && (side == ChartSide.buy ? at > last : at < last);
    return ChartOrder(
      symbol: symbol,
      side: side,
      kind: kind ?? (beyond ? ChartOrderKind.stopLimit : ChartOrderKind.limit),
      quantity: setup.quantity,
      price: price,
    );
  }

  // Takes the events of the deck's own line and of an armed press; the rest are the app's
  bool _tradeEvent(ChartEvent event) {
    switch (event) {
      case ChartTradeAt(:final side, :final price, :final orderType):
        arm(null);
        final order = _priced(
          side,
          price,
          kind: orderType == ChartOrderType.limit ? ChartOrderKind.limit : ChartOrderKind.stopLimit,
        );
        setup.oneClick ? _send(order) : _put(order);
        return true;
      case ChartLineDropped(id: _draftId, :final to, :final problem):
        final now = draft;
        if (problem != null) {
          notify('trade.refused');
          _sendLines();
        } else if (now != null) {
          _put(_priced(now.side, to));
        }
        return true;
      case ChartLineButtonPressed(id: _draftId, :final button):
        final now = draft;
        _put(null);
        if (now != null && button == ChartLineButton.send) {
          _send(now);
        }
        return true;
      case _:
        return false;
    }
  }
}
