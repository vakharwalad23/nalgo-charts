#include "chart.h"

#include <algorithm>
#include <cstring>
#include <functional>
#include <limits>
#include <type_traits>
#include <unordered_map>
#include <utility>

#include "include/core/SkBlendMode.h"
#include "include/core/SkClipOp.h"

// The last one uses the two before it without including them
// clang-format off
#include "JsiSkColor.h"
#include "JsiSkPoint.h"
#include "JsiSkVertices.h"
// clang-format on

namespace nalgocharts {

namespace {

constexpr uint32_t kBase = 0;
constexpr uint32_t kLive = 1;
constexpr uint32_t kReady = 1;
constexpr uint32_t kFreshBase = 2;
constexpr uint32_t kFreshAtlas = 4;
constexpr size_t kBatchWords = 8;
constexpr int kAtlasWidth = 1024;

/// Bytes that JavaScript reads.
class Bytes : public jsi::MutableBuffer {
public:
  Bytes(const uint8_t *from, size_t length) : bytes_(from, from + length) {}
  size_t size() const override { return bytes_.size(); }
  uint8_t *data() override { return bytes_.data(); }

private:
  std::vector<uint8_t> bytes_;
};

using Call = std::function<jsi::Value(ChartHost *, jsi::Runtime &, const jsi::Value *, size_t)>;

template <typename T> T number(const jsi::Value *args, size_t count, size_t at) {
  const double value = at < count && args[at].isNumber() ? args[at].getNumber() : 0;
  if constexpr (std::is_same_v<T, double>) {
    return value;
  } else {
    // A number no whole one of this size stands for would be undefined to convert
    constexpr double low = std::numeric_limits<T>::min();
    constexpr double high = std::numeric_limits<T>::max();
    return value >= low && value <= high ? static_cast<T>(value) : T{0};
  }
}

// The first argument of a call is the handle the web module needs, which stands for this chart here
template <typename R, typename... A, size_t... I>
Call bound(R (*run)(ChartHost *, A...), std::index_sequence<I...>) {
  return [run](ChartHost *host, jsi::Runtime &, const jsi::Value *args, size_t count) {
    if constexpr (std::is_void_v<R>) {
      run(host, number<A>(args, count, I + 1)...);
      return jsi::Value::undefined();
    } else {
      return jsi::Value(static_cast<double>(run(host, number<A>(args, count, I + 1)...)));
    }
  };
}

template <typename R, typename... A> Call bind(R (*run)(ChartHost *, A...)) {
  return bound(run, std::index_sequence_for<A...>{});
}

#define CALL(name) {#name, bind(name)}

const std::unordered_map<std::string, Call> &calls() {
  static const std::unordered_map<std::string, Call> all{
      CALL(nalgo_chart_configure),
      CALL(nalgo_chart_theme),
      CALL(nalgo_chart_resize),
      CALL(nalgo_chart_load),
      CALL(nalgo_chart_catch_up),
      CALL(nalgo_chart_prepend),
      CALL(nalgo_chart_tick),
      CALL(nalgo_chart_quote),
      CALL(nalgo_chart_set_trades),
      CALL(nalgo_chart_set_zone_names),
      CALL(nalgo_chart_set_sessions),
      CALL(nalgo_chart_set_session_open),
      CALL(nalgo_chart_set_terms),
      CALL(nalgo_chart_set_volume),
      CALL(nalgo_chart_set_scale_mode),
      CALL(nalgo_chart_set_chart_type),
      CALL(nalgo_chart_set_magnet),
      CALL(nalgo_chart_set_now),
      CALL(nalgo_chart_set_smoothing),
      CALL(nalgo_chart_look),
      CALL(nalgo_chart_locale),
      CALL(nalgo_chart_screen_price),
      CALL(nalgo_chart_reset_view),
      CALL(nalgo_chart_pane_share),
      CALL(nalgo_chart_set_pane_share),
      CALL(nalgo_chart_save_state),
      CALL(nalgo_chart_restore_state),
      CALL(nalgo_chart_undo),
      CALL(nalgo_chart_redo),
      CALL(nalgo_chart_key),
      CALL(nalgo_chart_holding),
      CALL(nalgo_chart_brick_size),
      CALL(nalgo_chart_set_bands),
      CALL(nalgo_chart_set_bands_visible),
      CALL(nalgo_chart_set_volume_profile),
      CALL(nalgo_chart_set_compare),
      CALL(nalgo_chart_remove_compare),
      CALL(nalgo_chart_compare_tick),
      CALL(nalgo_chart_set_indicator),
      CALL(nalgo_chart_check_indicator),
      CALL(nalgo_chart_remove_indicator),
      CALL(nalgo_chart_set_indicator_visible),
      CALL(nalgo_chart_set_indicator_colors),
      CALL(nalgo_chart_set_patterns),
      CALL(nalgo_chart_focus_pattern),
      CALL(nalgo_chart_clear_pattern),
      CALL(nalgo_chart_copy_pattern),
      CALL(nalgo_chart_set_shapes),
      CALL(nalgo_chart_put_shape),
      CALL(nalgo_chart_remove_shape),
      CALL(nalgo_chart_set_drawings),
      CALL(nalgo_chart_drawings),
      CALL(nalgo_chart_set_tool),
      CALL(nalgo_chart_edit_drawings),
      CALL(nalgo_chart_copy_drawing),
      CALL(nalgo_chart_paste_drawing),
      CALL(nalgo_chart_start_replay),
      CALL(nalgo_chart_replay_step),
      CALL(nalgo_chart_replay_back),
      CALL(nalgo_chart_stop_replay),
      CALL(nalgo_chart_set_replay_pick),
      CALL(nalgo_chart_replay_shown),
      CALL(nalgo_chart_set_alert),
      CALL(nalgo_chart_remove_alert),
      CALL(nalgo_chart_set_lines),
      CALL(nalgo_chart_set_follow_exits),
      CALL(nalgo_chart_set_click_trade),
      CALL(nalgo_chart_set_trade_marks),
      CALL(nalgo_chart_pointer),
      CALL(nalgo_chart_wheel),
      CALL(nalgo_chart_pinch),
      CALL(nalgo_chart_advance),
  };
  return all;
}

#undef CALL

std::string read(const uint8_t *at, uint32_t length) {
  return at == nullptr ? std::string() : std::string(reinterpret_cast<const char *>(at), length);
}

jsi::String utf8(jsi::Runtime &rt, const std::string &text) {
  return jsi::String::createFromUtf8(rt, text);
}

// The bytes of a typed array
std::pair<const uint8_t *, size_t> bytes(jsi::Runtime &rt, const jsi::Value &value) {
  const auto array = value.asObject(rt);
  const auto from = static_cast<size_t>(array.getProperty(rt, "byteOffset").asNumber());
  const auto length = static_cast<size_t>(array.getProperty(rt, "byteLength").asNumber());
  auto buffer = array.getPropertyAsObject(rt, "buffer").getArrayBuffer(rt);
  if (from + length > buffer.size(rt)) {
    throw jsi::JSError(rt, "not a typed array");
  }
  return {buffer.data(rt) + from, length};
}

} // namespace

Chart::Chart() : host_(nalgo_chart_new()) {}

Chart::~Chart() { nalgo_chart_free(host_); }

std::vector<jsi::PropNameID> Chart::getPropertyNames(jsi::Runtime &rt) {
  std::vector<jsi::PropNameID> names;
  for (const auto &[name, call] : calls()) {
    names.push_back(jsi::PropNameID::forUtf8(rt, name));
  }
  return names;
}

// Gives the engine the text of the call that comes next
void Chart::handOver() {
  if (!hasText_) {
    return;
  }
  hasText_ = false;
  auto *to = nalgo_chart_text_input(host_, static_cast<uint32_t>(text_.size()));
  if (to != nullptr) {
    std::memcpy(to, text_.data(), text_.size());
  }
}

std::string Chart::out() { return read(nalgo_chart_out_text(host_), nalgo_chart_out_len(host_)); }

jsi::Value Chart::get(jsi::Runtime &rt, const jsi::PropNameID &id) {
  const auto name = id.utf8(rt);
  const auto found = calls().find(name);
  if (found == calls().end()) {
    return method(rt, name);
  }
  // Calls whose answer is a text, kept apart as painting writes over the engine's own
  static const std::vector<std::string> speaking{
      "nalgo_chart_save_state",     "nalgo_chart_drawings",     "nalgo_chart_copy_drawing",
      "nalgo_chart_copy_pattern",   "nalgo_chart_set_indicator", "nalgo_chart_check_indicator",
  };
  const bool speaks = std::find(speaking.begin(), speaking.end(), name) != speaking.end();
  // Only these run on the UI thread, where a text that waits belongs to someone else
  const bool painting = name == "nalgo_chart_pointer" || name == "nalgo_chart_wheel" ||
                        name == "nalgo_chart_pinch" || name == "nalgo_chart_advance";
  return jsi::Function::createFromHostFunction(
      rt, id, 0,
      [self = shared_from_this(), call = &found->second, speaks,
       painting](jsi::Runtime &rt, const jsi::Value &, const jsi::Value *args, size_t count) {
        const std::lock_guard lock(self->lock_);
        if (!painting) {
          self->handOver();
        }
        auto answer = (*call)(self->host_, rt, args, count);
        if (speaks) {
          self->said_ = self->out();
        }
        return answer;
      });
}

jsi::Value Chart::method(jsi::Runtime &rt, const std::string &name) {
  using Run = std::function<jsi::Value(Chart &, jsi::Runtime &, const jsi::Value *, size_t)>;
  static const std::unordered_map<std::string, Run> methods{
      {"text",
       [](Chart &chart, jsi::Runtime &rt, const jsi::Value *args, size_t) {
         auto text = args[0].asString(rt).utf8(rt);
         const auto length = static_cast<double>(text.size());
         const std::lock_guard lock(chart.lock_);
         chart.text_ = std::move(text);
         chart.hasText_ = true;
         return jsi::Value(length);
       }},
      {"numbers",
       [](Chart &chart, jsi::Runtime &rt, const jsi::Value *args, size_t) {
         const auto [from, length] = bytes(rt, args[0]);
         const std::lock_guard lock(chart.lock_);
         auto *to = nalgo_chart_numbers(chart.host_, static_cast<uint32_t>(length / sizeof(double)));
         if (to != nullptr) {
           std::memcpy(to, from, length);
         }
         return jsi::Value(to != nullptr);
       }},
      {"out",
       [](Chart &chart, jsi::Runtime &rt, const jsi::Value *, size_t) {
         const std::lock_guard lock(chart.lock_);
         return jsi::Value(utf8(rt, chart.said_));
       }},
      {"nextEvent",
       [](Chart &chart, jsi::Runtime &rt, const jsi::Value *, size_t) {
         const std::lock_guard lock(chart.lock_);
         const auto kind = nalgo_chart_next_event(chart.host_);
         if (kind == 0) {
           return jsi::Value::null();
         }
         const auto fields =
             read(nalgo_chart_event_text(chart.host_), nalgo_chart_event_text_len(chart.host_));
         auto event = jsi::Array(rt, 2);
         event.setValueAtIndex(rt, 0, static_cast<double>(kind));
         event.setValueAtIndex(rt, 1, utf8(rt, fields));
         return jsi::Value(std::move(event));
       }},
      {"view",
       [](Chart &chart, jsi::Runtime &rt, const jsi::Value *, size_t) {
         const std::lock_guard lock(chart.lock_);
         const auto *view = nalgo_chart_view(chart.host_);
         auto all = jsi::Array(rt, view == nullptr ? 0 : 8);
         for (size_t i = 0; view != nullptr && i < 8; i++) {
           all.setValueAtIndex(rt, i, view[i]);
         }
         return jsi::Value(std::move(all));
       }},
      {"plugins",
       [](Chart &, jsi::Runtime &, const jsi::Value *, size_t) {
         return jsi::Value(static_cast<double>(nalgo_chart_plugins()));
       }},
      {"render",
       [](Chart &chart, jsi::Runtime &, const jsi::Value *args, size_t) {
         const auto scale = args[0].asNumber();
         const std::lock_guard lock(chart.lock_);
         return jsi::Value(static_cast<double>(chart.render(scale)));
       }},
      {"atlas",
       [](Chart &chart, jsi::Runtime &rt, const jsi::Value *args, size_t count) {
         const std::lock_guard lock(chart.lock_);
         return chart.atlas(rt, number<uint32_t>(args, count, 0));
       }},
      {"draw",
       [](Chart &chart, jsi::Runtime &rt, const jsi::Value *args, size_t) {
         const std::lock_guard lock(chart.lock_);
         chart.draw(rt, args[0].asObject(rt), args[1], args[2]);
         return jsi::Value::undefined();
       }},
      {"wanted",
       [](Chart &chart, jsi::Runtime &rt, const jsi::Value *, size_t) {
         const std::lock_guard lock(chart.lock_);
         nalgo_chart_wanted_texts(chart.host_);
         return jsi::Value(utf8(rt, chart.out()));
       }},
      {"supply",
       [](Chart &chart, jsi::Runtime &rt, const jsi::Value *args, size_t count) {
         const auto [from, length] = bytes(rt, args[0]);
         const std::lock_guard lock(chart.lock_);
         auto *to = nalgo_chart_text_input(chart.host_, static_cast<uint32_t>(length));
         if (to != nullptr && length > 0) {
           std::memcpy(to, from, length);
         }
         const auto taken = nalgo_chart_supply_text(
             chart.host_, number<uint32_t>(args, count, 1), number<uint32_t>(args, count, 2),
             number<int32_t>(args, count, 3), number<int32_t>(args, count, 4),
             number<double>(args, count, 5));
         return jsi::Value(taken != 0);
       }},
      {"free",
       [](Chart &chart, jsi::Runtime &, const jsi::Value *, size_t) {
         const std::lock_guard lock(chart.lock_);
         nalgo_chart_free(chart.host_);
         // Every call of the engine takes no chart for "do nothing"
         chart.host_ = nullptr;
         chart.base_ = {};
         chart.live_ = {};
         return jsi::Value::undefined();
       }},
  };
  const auto found = methods.find(name);
  if (found == methods.end()) {
    return jsi::Value::undefined();
  }
  return jsi::Function::createFromHostFunction(
      rt, jsi::PropNameID::forUtf8(rt, name), 0,
      [self = shared_from_this(), run = &found->second](jsi::Runtime &rt, const jsi::Value &,
                                                        const jsi::Value *args, size_t count) {
        return (*run)(*self, rt, args, count);
      });
}

jsi::Value Chart::atlas(jsi::Runtime &rt, uint32_t known) {
  const auto *texels = nalgo_chart_atlas_rgba(host_);
  if (known == atlas_ || texels == nullptr) {
    return jsi::Value::null();
  }
  const auto rows = nalgo_chart_atlas_rows(host_);
  auto copy = std::make_shared<Bytes>(texels, size_t{rows} * kAtlasWidth * 4);
  auto atlas = jsi::Object(rt);
  atlas.setProperty(rt, "version", static_cast<double>(atlas_));
  atlas.setProperty(rt, "width", kAtlasWidth);
  atlas.setProperty(rt, "height", static_cast<double>(rows));
  atlas.setProperty(rt, "bytes", jsi::ArrayBuffer(rt, std::move(copy)));
  return atlas;
}

Chart::Pieces Chart::pieces(uint32_t which, double scale) {
  static_assert(sizeof(SkPoint) == 2 * sizeof(float));
  Pieces all;
  const auto *places = reinterpret_cast<const SkPoint *>(nalgo_chart_scene_positions(host_, which));
  const auto *texels = reinterpret_cast<const SkPoint *>(nalgo_chart_scene_uvs(host_, which));
  const auto *colors = nalgo_chart_scene_colors(host_, which);
  const auto *indices = nalgo_chart_scene_indices(host_, which);
  const auto *batches = nalgo_chart_scene_batches(host_, which);
  const auto split = nalgo_chart_scene_split(host_, which);
  const auto count = nalgo_chart_scene_batch_count(host_, which);
  const auto side = [scale](uint32_t pixels) { return static_cast<float>(pixels / scale); };
  for (uint32_t i = 0; i < count; i++) {
    const auto *batch = batches + i * kBatchWords;
    const auto first = batch[2];
    auto vertices = SkVertices::MakeCopy(
        SkVertices::kTriangles_VertexMode, static_cast<int>(batch[3]), places + first,
        texels + first, colors + first, static_cast<int>(batch[1]), indices + batch[0]);
    const auto clip =
        SkRect::MakeXYWH(side(batch[4]), side(batch[5]), side(batch[6]), side(batch[7]));
    if (vertices != nullptr) {
      (i < split ? all.first : all.second).push_back({std::move(vertices), clip});
    }
  }
  return all;
}

uint32_t Chart::render(double scale) {
  const auto flags = nalgo_chart_render_scenes(host_, scale);
  if ((flags & kReady) == 0) {
    return flags;
  }
  if ((flags & kFreshAtlas) != 0 || atlas_ == 0) {
    atlas_++;
  }
  if ((flags & kFreshBase) != 0) {
    base_ = pieces(kBase, scale);
  }
  live_ = pieces(kLive, scale);
  return flags;
}

// Skia's library for Android hides its own functions, so the canvas is called as JavaScript calls it.
// Only the triangles come from here: they are put, one after the other, in the empty object that
// `Skia.MakeVertices` gave.
void Chart::draw(jsi::Runtime &rt, const jsi::Object &canvas, const jsi::Value &object,
                 const jsi::Value &paint) {
  const auto holder = object.asObject(rt).getNativeState<RNSkia::JsiSkVertices>(rt);
  const auto save = canvas.getPropertyAsFunction(rt, "save");
  const auto clipRect = canvas.getPropertyAsFunction(rt, "clipRect");
  const auto drawVertices = canvas.getPropertyAsFunction(rt, "drawVertices");
  const auto restore = canvas.getPropertyAsFunction(rt, "restore");
  for (const auto *part : {&base_.first, &live_.first, &base_.second, &live_.second}) {
    for (const auto &[vertices, clip] : *part) {
      auto rect = jsi::Object(rt);
      rect.setProperty(rt, "x", clip.x());
      rect.setProperty(rt, "y", clip.y());
      rect.setProperty(rt, "width", clip.width());
      rect.setProperty(rt, "height", clip.height());
      holder->setObject(vertices);
      save.callWithThis(rt, canvas);
      clipRect.callWithThis(rt, canvas, rect, static_cast<int>(SkClipOp::kIntersect), false);
      drawVertices.callWithThis(rt, canvas, object, static_cast<int>(SkBlendMode::kModulate), paint);
      restore.callWithThis(rt, canvas);
    }
  }
}

void install(jsi::Runtime &rt) {
  auto make = jsi::Function::createFromHostFunction(
      rt, jsi::PropNameID::forAscii(rt, "__nalgoCharts"), 0,
      [](jsi::Runtime &rt, const jsi::Value &, const jsi::Value *, size_t) {
        return jsi::Object::createFromHostObject(rt, std::make_shared<Chart>());
      });
  rt.global().setProperty(rt, "__nalgoCharts", std::move(make));
}

} // namespace nalgocharts
