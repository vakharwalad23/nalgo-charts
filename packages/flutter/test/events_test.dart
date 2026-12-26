import 'package:flutter_test/flutter_test.dart';
import 'package:nalgo_charts/nalgo_charts.dart';
import 'package:nalgo_charts/src/events.dart';

void main() {
  test('every event kind decodes from the engine JSON', () {
    expect(
      ChartEvent.decode(1, '{"id":"a1","price":"24510"}'),
      isA<ChartAlertMoved>().having((e) => e.price, 'price', '24510'),
    );
    expect(
      ChartEvent.decode(2, '{"price":"24500.05"}'),
      isA<ChartAlertRequested>().having((e) => e.price, 'price', '24500.05'),
    );
    expect(
      ChartEvent.decode(3, '{"id":"a1","price":"24510"}'),
      isA<ChartAlertFired>().having((e) => e.id, 'id', 'a1'),
    );
    final drop = ChartEvent.decode(
      4,
      '{"id":"e","from":"100","to":"101","followers":[{"id":"sl","price":"96"}],"problem":null}',
    );
    expect(drop, isA<ChartLineDropped>());
    final dropped = drop! as ChartLineDropped;
    expect((dropped.to, dropped.followers.single.id, dropped.problem), ('101', 'sl', null));
    expect(
      ChartEvent.decode(5, '{"id":"o1","button":"add-exits"}'),
      isA<ChartLineButtonPressed>().having((e) => e.button, 'button', ChartLineButton.addExits),
    );
    expect(
      ChartEvent.decode(6, '{"id":"p1","reason":"exit first"}'),
      isA<ChartLineLocked>().having((e) => e.reason, 'reason', 'exit first'),
    );
    expect(
      ChartEvent.decode(7, '{"side":"sell","price":"101","order_type":"stop-limit"}'),
      isA<ChartTradeAt>()
          .having((e) => e.side, 'side', ChartSide.sell)
          .having((e) => e.orderType, 'type', ChartOrderType.stopLimit),
    );
    expect(
      ChartEvent.decode(8, '{"id":null}'),
      isA<ChartDrawingSelected>().having((e) => e.id, 'id', isNull),
    );
    expect(
      ChartEvent.decode(
        9,
        '{"id":4503599627370495,"kind":"double_top","label":"Double top","scale":"medium",'
        '"stage":"breakout","expected":"down","direction":"down","quality":7,'
        '"breakout":"104.00","target":"98.00","invalidation":null}',
      ),
      isA<ChartPatternSelected>()
          .having((e) => e.pattern?.id, 'id', 4503599627370495)
          .having((e) => e.pattern?.stage, 'stage', ChartPatternStage.breakout)
          .having((e) => e.pattern?.direction, 'direction', ChartPatternWay.down)
          .having((e) => e.pattern?.target, 'target', '98.00')
          .having((e) => e.pattern?.invalidation, 'invalidation', isNull),
    );
    expect(
      ChartEvent.decode(9, '{"id":null}'),
      isA<ChartPatternSelected>().having((e) => e.pattern, 'pattern', isNull),
    );
  });

  test('unknown kinds, bad JSON and missing fields decode to null', () {
    expect(ChartEvent.decode(10, '{}'), isNull);
    expect(ChartEvent.decode(11, '{}'), isNull);
    expect(ChartEvent.decode(9, '{}'), isNull);
    expect(ChartEvent.decode(9, '{"id":1,"kind":"x","stage":"melting"}'), isNull);
    expect(ChartEvent.decode(1, 'not json'), isNull);
    expect(ChartEvent.decode(1, '{"id":"a1"}'), isNull);
    expect(ChartEvent.decode(5, '{"id":"o1","button":"fly"}'), isNull);
    expect(ChartEvent.decode(7, '{"side":"HOLD","price":"1","order_type":"limit"}'), isNull);
  });

  test('shape events carry points and plugins of the app reach it as they are', () {
    expect(
      ChartEvent.decode(10, '{"plugin":"shapes","name":"hover","data":{"id":null}}'),
      isA<ChartShapeHovered>().having((e) => e.id, 'id', isNull),
    );
    expect(
      ChartEvent.decode(
        10,
        '{"plugin":"shapes","name":"click","data":{"id":"s1","time":60000,"price":101.5}}',
      ),
      isA<ChartShapePressed>()
          .having((e) => e.clicked, 'clicked', isTrue)
          .having((e) => e.time, 'time', DateTime.utc(1970, 1, 1, 0, 1))
          .having((e) => e.price, 'price', 101.5),
    );
    expect(
      ChartEvent.decode(
        10,
        '{"plugin":"shapes","name":"drop","data":{"id":"s1","points":[{"price":101}]}}',
      ),
      isA<ChartShapeMoved>().having((e) => e.dropped, 'dropped', isTrue).having(
        (e) => e.points,
        'points',
        [
          {'price': 101},
        ],
      ),
    );
    expect(
      ChartEvent.decode(10, '{"plugin":"mine","name":"ping","data":{"n":1}}'),
      isA<ChartPluginEvent>().having((e) => (e.plugin, e.name), 'from', ('mine', 'ping')),
    );
  });

  test('indicator errors and text encodings', () {
    final error = ChartIndicatorError.decode(
      '{"error":"invalid","diagnostics":[{"message":"unknown name"}]}',
    );
    expect(error.code, 'invalid');
    expect(error.diagnostics.single.message, 'unknown name');
    expect(ChartIndicatorError.decode('junk').code, 'unknown');
    expect(encodeBands([const ChartBand(1, 2, 'Pre-open')]), '1\t2\tPre-open\n');
    expect(encodeIndicator('rsi', 'src', {}), 'rsi\t\tsrc');
    expect(encodeIndicator('rsi', 'src', {'length': 10}), 'rsi\t{"length":10}\tsrc');
  });
}
