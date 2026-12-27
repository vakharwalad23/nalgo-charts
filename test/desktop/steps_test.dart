// Does the steps of test/devices/flutter.json inside the example as a desktop app, with a mouse. The
// events come from Flutter's test tools and not from the system, which would take over the real mouse.
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:nalgo_charts_desktop/main.dart' as app;
import 'package:path_provider/path_provider.dart';

typedef Step = Map<String, Object?>;
typedef Seen = ({Rect at, String text});

const _steps = String.fromEnvironment('STEPS');
const _out = String.fromEnvironment('OUT');

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized().framePolicy =
      LiveTestWidgetsFlutterBindingFramePolicy.fullyLive;

  testWidgets('the whole list', (tester) async {
    final steps = (jsonDecode(File(_steps).readAsStringSync()) as List).cast<Step>();
    final run = _Run(tester);
    // What the last run of this app saved
    final saved = (await getApplicationSupportDirectory()).listSync().whereType<File>();
    for (final file in saved) {
      file.deleteSync();
    }
    final semantics = tester.ensureSemantics();
    await run.open();
    for (final (i, step) in steps.indexed) {
      // Read by whoever waits for this test
      // ignore: avoid_print
      print('step ${i + 1} of ${steps.length}: ${jsonEncode(step)}');
      try {
        await run.step(step);
      } on Object {
        await run.picture('failed');
        // ignore: avoid_print
        run.names().forEach(print);
        rethrow;
      }
    }
    await run.close();
    semantics.dispose();
  }, timeout: const Timeout(Duration(minutes: 15)));
}

class _Run {
  _Run(this.tester);

  final WidgetTester tester;
  final Map<String, String> kept = {};
  final TestPointer _mouse = TestPointer(1, PointerDeviceKind.mouse);

  Future<void> open() async {
    app.main();
    await wait(1);
  }

  Future<void> close() async {
    await tester.pumpWidget(const SizedBox());
    await wait(0.5);
  }

  Future<void> wait(num seconds) =>
      Future<void>.delayed(Duration(milliseconds: (seconds * 1000).round()));

  /// The last element with the name, which is the one of the page on top.
  Seen? look(Step step) {
    Seen? seen;
    final view = tester.binding.renderViews.first;
    final ratio = view.flutterView.devicePixelRatio;
    void visit(SemanticsNode node, Matrix4 to) {
      final here = to.multiplied(node.transform ?? Matrix4.identity());
      final data = node.getSemanticsData();
      final names = [
        data.label,
        data.hint,
        data.tooltip,
      ].map((text) => text.replaceAll('\n', ', '));
      final has = step['has'] as String?;
      if (names.any((name) => has == null ? name == step['on'] : name.contains(has))) {
        final box = MatrixUtils.transformRect(here, node.rect);
        seen = (
          at: Rect.fromPoints(box.topLeft / ratio, box.bottomRight / ratio),
          text: [data.label, data.value].where((text) => text.isNotEmpty).join(', '),
        );
      }
      node.visitChildren((child) {
        visit(child, here);
        return true;
      });
    }

    final root = view.owner?.semanticsOwner?.rootSemanticsNode;
    if (root != null) visit(root, Matrix4.identity());
    return seen;
  }

  /// Everything a screen reader would find, for whoever looks into a failure.
  Set<String> names() {
    final all = <String>{};
    void visit(SemanticsNode node) {
      all.add('${node.label} ${node.value}'.replaceAll('\n', ', ').trim());
      node.visitChildren((child) {
        visit(child);
        return true;
      });
    }

    final root = tester.binding.renderViews.first.owner?.semanticsOwner?.rootSemanticsNode;
    if (root != null) visit(root);
    return all;
  }

  Future<T> until<T extends Object>(T? Function() test, String otherwise) async {
    final end = DateTime.now().add(const Duration(seconds: 10));
    while (true) {
      final value = test();
      if (value != null) return value;
      if (DateTime.now().isAfter(end)) fail(otherwise);
      await wait(0.1);
    }
  }

  Future<Seen> seen(Step step) => until(() => look(step), 'nothing on screen for $step');

  Future<Offset> place(Step step, Object? at) async {
    final box = (await seen(step)).at;
    final [x as num, y as num] = (at as List?) ?? const [0.5, 0.5];
    return box.topLeft + Offset(box.width * x, box.height * y);
  }

  Future<Offset> settled(Step step) async {
    Rect? before;
    while (true) {
      final box = (await seen(step)).at;
      if (box == before) return box.center;
      before = box;
      await wait(0.1);
    }
  }

  Future<String> text(Step step) async {
    final all = (await seen(step)).text;
    final part = step['part'] as String?;
    if (part == null) return all;
    return RegExp(part).firstMatch(all)?[1] ?? 'nothing like $part in $all';
  }

  Future<void> compare(Step step, {required bool equal}) async {
    final before = kept[step['as']];
    final end = DateTime.now().add(const Duration(seconds: 5));
    while (true) {
      final now = await text(step);
      if ((now == before) == equal) return;
      if (DateTime.now().isAfter(end)) fail('$step: $before and now $now');
      await wait(0.1);
    }
  }

  void send(PointerEvent event) =>
      tester.binding.handlePointerEventForSource(event, source: TestBindingEventSource.test);

  Duration get now => Duration(microseconds: DateTime.now().microsecondsSinceEpoch);

  Future<void> click(Offset at) async {
    send(_mouse.hover(at, timeStamp: now));
    send(_mouse.down(at, timeStamp: now));
    await wait(0.03);
    send(_mouse.up(timeStamp: now));
    await wait(0.05);
  }

  Future<void> drag(Offset from, Offset to, {required int ms, required num rest}) async {
    send(_mouse.hover(from, timeStamp: now));
    send(_mouse.down(from, timeStamp: now));
    final watch = Stopwatch()..start();
    while (watch.elapsedMilliseconds < ms) {
      await wait(0.008);
      final part = (watch.elapsedMilliseconds / ms).clamp(0.0, 1.0);
      send(_mouse.move(Offset.lerp(from, to, part)!, timeStamp: now));
    }
    await wait(rest);
    send(_mouse.up(timeStamp: now));
  }

  /// Two fingers on a trackpad.
  Future<void> pinch(Offset at, double scale) async {
    final pad = TestPointer(2, PointerDeviceKind.trackpad);
    send(pad.panZoomStart(at, timeStamp: now));
    for (var i = 1; i <= 20; i++) {
      await wait(0.016);
      send(pad.panZoomUpdate(at, scale: 1 + (scale - 1) * i / 20, timeStamp: now));
    }
    send(pad.panZoomEnd(timeStamp: now));
  }

  /// What the window shows, drawn again from its own layers.
  Future<void> picture(String name) async {
    final view = tester.binding.renderViews.first;
    final layer = view.debugLayer! as OffsetLayer;
    final image = await layer.toImage(view.paintBounds);
    final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
    File('$_out/$name.png').writeAsBytesSync(bytes!.buffer.asUint8List());
    image.dispose();
  }

  Future<void> step(Step step) async {
    final others = (step['unless'] as String?)?.split('|') ?? const [];
    if (others.any((other) => look({'on': other}) != null)) return;
    final seconds = step['s'] as num? ?? 0;
    switch (step['do']) {
      case 'wait':
        await wait(seconds);
      case 'tap':
        await click(await settled(step));
      case 'touch':
        await click(await place(step, step['at']));
      case 'double':
        // Only a finger does this; a mouse has a button for it
        await click(await settled({'on': 'Go to the latest bar'}));
      case 'drag' when step['held'] != null:
        // A mouse shows the crosshair without a press
        send(_mouse.hover(await place(step, step['to']), timeStamp: now));
        await wait(0.3);
        await picture(step['held']! as String);
      case 'drag':
        final from = await place(step, step['from']);
        await drag(from, await place(step, step['to']), ms: 400, rest: 0.3);
      case 'flick':
        final from = await place(step, step['from']);
        await drag(from, await place(step, step['to']), ms: 100, rest: 0);
      case 'pinch':
        await pinch(await place(step, step['at']), (step['scale']! as num).toDouble());
      case 'replace':
        await click(await settled(step));
        await wait(0.2);
        final text = step['text']! as String;
        tester
            .stateList<EditableTextState>(find.byType(EditableText))
            .lastWhere((field) => field.widget.focusNode.hasFocus)
            .userUpdateTextEditingValue(
              TextEditingValue(
                text: text,
                selection: TextSelection.collapsed(offset: text.length),
              ),
              SelectionChangedCause.keyboard,
            );
      case 'look':
        tester.platformDispatcher.platformBrightnessTestValue = step['to'] == 'light'
            ? Brightness.light
            : Brightness.dark;
      case 'rotate':
        // A screen on a desk stays as it is
        break;
      case 'background':
        const away = [
          AppLifecycleState.inactive,
          AppLifecycleState.hidden,
          AppLifecycleState.paused,
        ];
        const back = [
          AppLifecycleState.hidden,
          AppLifecycleState.inactive,
          AppLifecycleState.resumed,
        ];
        away.forEach(tester.binding.handleAppLifecycleStateChanged);
        await wait(seconds);
        back.forEach(tester.binding.handleAppLifecycleStateChanged);
      case 'reopen':
        await close();
        await open();
      case 'see':
        await seen(step);
      case 'gone':
        await until(() => look(step) == null ? true : null, 'still there: $step');
      case 'keep':
        kept[step['as']! as String] = await text(step);
      case 'same':
        await compare(step, equal: true);
      case 'other':
        await compare(step, equal: false);
      case 'picture':
        await picture(step['name']! as String);
      default:
        fail('unknown step $step');
    }
  }
}
