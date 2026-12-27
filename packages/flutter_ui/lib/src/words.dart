import 'data.dart';

/// The texts of the controls: English, with those of the app over it.
final class ChartWords {
  /// Texts by the keys of [englishWords]; a key left out stays English. `{name}` stands for a value.
  const ChartWords([this.own = const {}]);

  /// The app's own texts.
  final Map<String, String> own;

  /// The text of a key with its values filled in; the key itself when nobody knows it.
  String call(String key, [Map<String, Object> values = const {}]) {
    final text = own[key] ?? englishWords[key] ?? key;
    return values.isEmpty
        ? text
        : text.replaceAllMapped(_slot, (slot) => '${values[slot[1]] ?? slot[0]}');
  }
}

final RegExp _slot = RegExp(r'\{(\w+)\}');
