import XCTest

/// Does what a list of steps says to an app, with real touches. See test/devices/README.md.
final class Driver: XCTestCase {
  private typealias Step = [String: Any]
  private var app: XCUIApplication!
  private var kept: [String: String] = [:]
  private let given = ProcessInfo.processInfo.environment

  override func record(_ issue: XCTIssue) {
    try? picture("failed")
    super.record(issue)
  }

  func testSteps() throws {
    continueAfterFailure = false
    app = XCUIApplication(bundleIdentifier: given["APP"] ?? "")
    let file = URL(fileURLWithPath: given["STEPS"] ?? "")
    let steps = try JSONSerialization.jsonObject(with: Data(contentsOf: file)) as? [Step] ?? []
    XCTAssertFalse(steps.isEmpty)
    app.launch()
    for (i, step) in steps.enumerated() {
      let what = step["do"] as? String ?? ""
      print("step \(i + 1) of \(steps.count): \(step)")
      try run(what, step)
      XCTAssertEqual(app.state, .runningForeground, "the app is gone after step \(i + 1), \(step)")
    }
  }

  private func run(_ what: String, _ step: Step) throws {
    let others = (step["unless"] as? String ?? "").split(separator: "|")
    if others.contains(where: { query(["on": String($0)]).exists }) { return }
    let seconds = step["s"] as? Double ?? 0
    switch what {
    case "wait": Thread.sleep(forTimeInterval: seconds)
    case "tap": settled(step).tap()
    case "touch": at(step, "at").tap()
    case "double": at(step, "at").doubleTap()
    case "hold": at(step, "at").press(forDuration: max(seconds, 0.8))
    case "drag":
      // Resting at the end keeps a drag from turning into a flick, and leaves time for a picture
      let held = step["held"] as? String
      if let held {
        // Late enough for a slow simulator, which begins the touch seconds later
        DispatchQueue.global().asyncAfter(deadline: .now() + seconds + 4) {
          try? self.picture(held)
        }
      }
      at(step, "from").press(
        forDuration: seconds, thenDragTo: at(step, "to"), withVelocity: .default,
        thenHoldForDuration: held == nil ? 0.3 : 6)
    case "flick":
      at(step, "from").press(
        forDuration: 0, thenDragTo: at(step, "to"), withVelocity: .fast, thenHoldForDuration: 0)
    case "pinch":
      let scale = step["scale"] as? Double ?? 2
      area(step).pinch(withScale: scale, velocity: scale > 1 ? 2 : -2)
    case "type": app.typeText(step["text"] as? String ?? "")
    case "replace":
      at(step.merging(["end": [0.95, 0.95]]) { a, _ in a }, "end").tap()
      let old = max((find(step).value as? String ?? "").count, 200)
      app.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: old))
      app.typeText(step["text"] as? String ?? "")
    case "look":
      // Set by ios.sh, as what XCUIDevice sets does not reach the apps of iOS 26.0
      let file = URL(fileURLWithPath: given["OUT"] ?? "").appendingPathComponent("look")
      try (step["to"] as? String ?? "").write(to: file, atomically: true, encoding: .utf8)
      let set = NSPredicate { _, _ in !FileManager.default.fileExists(atPath: file.path) }
      wait(for: [expectation(for: set, evaluatedWith: nil)], timeout: 20)
      // The simulator of an iPad tells its apps only seconds later
      Thread.sleep(forTimeInterval: UIDevice.current.userInterfaceIdiom == .pad ? 20 : 1)
    case "rotate":
      XCUIDevice.shared.orientation = step["to"] as? String == "portrait" ? .portrait : .landscapeLeft
      Thread.sleep(forTimeInterval: 1.5)
    case "background":
      XCUIDevice.shared.press(.home)
      Thread.sleep(forTimeInterval: max(seconds, 1))
      app.activate()
      XCTAssertTrue(app.wait(for: .runningForeground, timeout: 10))
    case "reopen":
      app.terminate()
      app.launch()
    case "see": _ = find(step)
    case "gone": XCTAssertTrue(query(step).waitForNonExistence(timeout: 5), "\(step)")
    case "keep": kept[step["as"] as? String ?? ""] = text(step)
    case "same": try compare(step, equal: true)
    case "other": try compare(step, equal: false)
    case "picture": try picture(step["name"] as? String ?? "picture")
    default: XCTFail("unknown step \(what)")
    }
  }

  private func picture(_ name: String) throws {
    let folder = URL(fileURLWithPath: given["OUT"] ?? NSTemporaryDirectory())
    try XCUIScreen.main.screenshot().pngRepresentation.write(
      to: folder.appendingPathComponent("\(name).png"))
  }

  // Waits for the text of an element to be, or not to be, the one kept before
  private func compare(_ step: Step, equal: Bool) throws {
    let before = try XCTUnwrap(kept[step["as"] as? String ?? ""])
    let end = Date().addingTimeInterval(5)
    while (text(step) == before) != equal {
      if Date() > end { return XCTFail("\(step): \(before) and now \(text(step))") }
      Thread.sleep(forTimeInterval: 0.1)
    }
  }

  private func query(_ step: Step) -> XCUIElement {
    let name = step["on"] as? String ?? ""
    let same = NSPredicate(format: "identifier == %@ OR label == %@", name, name)
    let has = NSPredicate(format: "label CONTAINS %@", step["has"] as? String ?? "")
    return app.descendants(matching: .any).matching(step["has"] == nil ? same : has).firstMatch
  }

  private func find(_ step: Step) -> XCUIElement {
    let found = query(step)
    XCTAssertTrue(found.waitForExistence(timeout: 10), "nothing on screen for \(step)")
    return found
  }

  // An element once it stands still, such as an entry of a menu that opens
  private func settled(_ step: Step) -> XCUIElement {
    let found = find(step)
    var before = CGRect.null
    let end = Date().addingTimeInterval(5)
    while found.frame != before && Date() < end {
      before = found.frame
      Thread.sleep(forTimeInterval: 0.1)
    }
    return found
  }

  private func text(_ step: Step) -> String {
    let found = find(step)
    let value = found.value as? String ?? ""
    let all = value.isEmpty ? found.label : value
    guard let part = step["part"] as? String else { return all }
    let match = try? NSRegularExpression(pattern: part)
      .firstMatch(in: all, range: NSRange(all.startIndex..., in: all))
    guard let found = match.flatMap({ Range($0.range(at: 1), in: all) }) else {
      return "nothing like \(part) in \(all)"
    }
    return String(all[found])
  }

  private func area(_ step: Step) -> XCUIElement {
    step["on"] == nil && step["has"] == nil ? app : find(step)
  }

  // A place in parts of the width and height of an element, or of the app when none is named
  private func at(_ step: Step, _ name: String) -> XCUICoordinate {
    let place = step[name] as? [Double] ?? [0.5, 0.5]
    return area(step).coordinate(
      withNormalizedOffset: CGVector(dx: place[0], dy: place[1]))
  }
}
