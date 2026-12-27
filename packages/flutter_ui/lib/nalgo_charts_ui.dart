/// Ready-made controls around `nalgo_charts`: a toolbar, drawing tools, indicators, settings,
/// looks, replay and an order bar over one saved setup.
library;

export 'src/data.dart' show ChartUiColors, darkUiColors, englishWords, lightUiColors, paletteColors;
export 'src/deck.dart'
    show ChartAlert, ChartDeck, ChartPhase, chartNoticeTime, chartSaveDelay, maxDrawingText;
export 'src/look.dart' show ChartLook, lookAt, lookWith, readLook;
export 'src/parts/drawing.dart' show DrawingBar;
export 'src/parts/indicators.dart' show openIndicators;
export 'src/parts/order_bar.dart' show OrderBar;
export 'src/parts/overlays.dart' show ChartNotes, ChartNotice, ChartVacancy, PressHint, ReplayBar;
export 'src/parts/patterns.dart' show PatternCard, openPatternSettings;
export 'src/parts/rail.dart' show DrawingRail;
export 'src/parts/scope.dart' show ChartUi, chartUiTheme;
export 'src/parts/settings.dart' show ChartSettingsPage, openChartSettings;
export 'src/parts/skeleton.dart' show ChartSkeleton;
export 'src/parts/symbols.dart' show openCompare, openSymbols;
export 'src/parts/toolbar.dart' show ChartHost, ChartSymbolButton, ChartToolbar, TimeframeRow;
export 'src/setup.dart';
export 'src/source.dart';
export 'src/storage.dart';
export 'src/view.dart' show ChartDeckView;
export 'src/words.dart';
