#pragma once

#include <jsi/jsi.h>

#include <memory>
#include <mutex>
#include <string>
#include <vector>

#include "include/core/SkRect.h"
#include "include/core/SkVertices.h"

#include "engine.h"

namespace nalgocharts {

namespace jsi = facebook::jsi;

/// One chart, which the JavaScript thread and the UI thread both hold. Each call takes the lock, so a
/// call of one never meets half a call of the other. Texts and numbers come from the JavaScript
/// thread alone and are handed over together with the call that reads them.
class Chart : public jsi::HostObject, public std::enable_shared_from_this<Chart> {
public:
  Chart();
  ~Chart() override;

  jsi::Value get(jsi::Runtime &rt, const jsi::PropNameID &name) override;
  std::vector<jsi::PropNameID> getPropertyNames(jsi::Runtime &rt) override;

private:
  /// Triangles under one clip.
  struct Piece {
    sk_sp<SkVertices> vertices;
    SkRect clip;
  };
  /// What is drawn before and after the other frame.
  struct Pieces {
    std::vector<Piece> first;
    std::vector<Piece> second;
  };

  jsi::Value method(jsi::Runtime &rt, const std::string &name);
  uint32_t render(double scale);
  void draw(jsi::Runtime &rt, const jsi::Object &canvas, const jsi::Value &object,
            const jsi::Value &paint);
  Pieces pieces(uint32_t which, double scale);
  jsi::Value atlas(jsi::Runtime &rt, uint32_t known);
  void handOver();
  std::string out();

  std::mutex lock_;
  ChartHost *host_;
  // The text of the next call, and the text the last call of the JavaScript thread wrote
  std::string text_;
  bool hasText_ = false;
  std::string said_;
  // What the last `render` built; the base stays until the engine says it changed
  Pieces base_;
  Pieces live_;
  // Counts the atlases, so that each thread knows whether its own copy is the present one
  uint32_t atlas_ = 0;
};

/// Puts `__nalgoCharts()`, which makes a chart, in a runtime.
void install(jsi::Runtime &rt);

} // namespace nalgocharts
