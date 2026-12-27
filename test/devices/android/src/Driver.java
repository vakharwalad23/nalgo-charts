package io.github.vakharwalad23.nalgocharts.driver;

import android.accessibilityservice.AccessibilityServiceInfo;
import android.app.Activity;
import android.app.Instrumentation;
import android.app.UiAutomation;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.Rect;
import android.os.Bundle;
import android.os.SystemClock;
import android.view.InputDevice;
import android.view.MotionEvent;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityWindowInfo;
import java.io.DataInputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.function.BooleanSupplier;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** Does what a list of steps says to an app, with real touches. See test/devices/README.md. */
public class Driver extends Instrumentation {
  // Flutter tells no names of fields to Android before 9, where a step takes the `nth` one instead
  private static final boolean UNNAMED = android.os.Build.VERSION.SDK_INT < 28;

  private static final int FRAME_MS = 8;

  private final Map<String, String> kept = new HashMap<>();
  // The name of a picture to take while the fingers still rest at the end of their way
  private String held;
  private Bundle given;
  private UiAutomation device;
  private String app;

  @Override
  public void onCreate(Bundle arguments) {
    super.onCreate(arguments);
    given = arguments;
    start();
  }

  @Override
  public void onStart() {
    Bundle answer = new Bundle();
    try {
      device = getUiAutomation();
      AccessibilityServiceInfo info = device.getServiceInfo();
      info.flags |= AccessibilityServiceInfo.FLAG_RETRIEVE_INTERACTIVE_WINDOWS
          | AccessibilityServiceInfo.FLAG_REPORT_VIEW_IDS
          | AccessibilityServiceInfo.FLAG_INCLUDE_NOT_IMPORTANT_VIEWS;
      device.setServiceInfo(info);
      app = given.getString("app");
      File file = new File(given.getString("steps"));
      byte[] text = new byte[(int) file.length()];
      try (DataInputStream in = new DataInputStream(new FileInputStream(file))) {
        in.readFully(text);
      }
      JSONArray steps = new JSONArray(new String(text, StandardCharsets.UTF_8));
      launch();
      for (int i = 0; i < steps.length(); i++) {
        JSONObject step = steps.getJSONObject(i);
        say("step " + (i + 1) + " of " + steps.length() + ": " + step);
        run(step);
        check(root() != null, "the app is gone after " + step);
      }
      answer.putString("stream", "passed\n");
      finish(Activity.RESULT_OK, answer);
    } catch (Throwable error) {
      StringBuilder said = new StringBuilder();
      tell(root(), said);
      picture("failed");
      answer.putString("stream", "on screen:" + said + "\nfailed: " + error + "\n");
      finish(Activity.RESULT_CANCELED, answer);
    }
  }

  private void run(JSONObject step) throws Exception {
    for (String other : step.optString("unless").split("\\|")) {
      if (!other.isEmpty() && look(root(), other, null) != null) return;
    }
    long ms = Math.round(step.optDouble("s", 0) * 1000);
    switch (step.getString("do")) {
      case "wait": SystemClock.sleep(ms); break;
      case "tap": {
        Rect box = settled(step);
        tap(box.exactCenterX(), box.exactCenterY());
        break;
      }
      case "touch": { float[] at = at(step, "at"); tap(at[0], at[1]); break; }
      case "double": {
        float[] at = at(step, "at");
        tap(at[0], at[1]);
        SystemClock.sleep(80);
        tap(at[0], at[1]);
        break;
      }
      case "hold": { float[] at = at(step, "at"); move(at, at, Math.max(ms, 800), 0, 0); break; }
      case "drag":
        held = step.optString("held", null);
        move(at(step, "from"), at(step, "to"), ms, 400, 300);
        held = null;
        break;
      case "flick": move(at(step, "from"), at(step, "to"), 0, 120, 0); break;
      case "pinch": pinch(step); break;
      case "type": shell("input text " + step.getString("text").replace(" ", "%s")); break;
      case "replace": {
        // The page of the field may still open, and the one below it has fields too
        if (UNNAMED) SystemClock.sleep(1500);
        Rect place = settled(step);
        tap(place.exactCenterX(), place.exactCenterY());
        SystemClock.sleep(1000);
        AccessibilityNodeInfo field = editable(find(step));
        check(field != null, "nothing to write in for " + step);
        android.os.Bundle text = new android.os.Bundle();
        text.putCharSequence(
            AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, step.getString("text"));
        check(field.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, text), "not written");
        break;
      }
      case "look":
        shell("cmd uimode night " + ("light".equals(step.optString("to")) ? "no" : "yes"));
        break;
      case "rotate":
        device.setRotation("portrait".equals(step.optString("to"))
            ? UiAutomation.ROTATION_FREEZE_0 : UiAutomation.ROTATION_FREEZE_90);
        SystemClock.sleep(1500);
        break;
      case "background":
        shell("input keyevent 3");
        SystemClock.sleep(Math.max(ms, 1000));
        launch();
        break;
      case "reopen":
        shell("am force-stop " + app);
        SystemClock.sleep(500);
        launch();
        break;
      case "see": find(step); break;
      case "gone": until(() -> query(step) == null, "still there: " + step); break;
      case "keep": kept.put(step.getString("as"), text(step)); break;
      case "same": compare(step, true); break;
      case "other": compare(step, false); break;
      case "picture": picture(step.getString("name")); break;
      default: throw new IllegalArgumentException("unknown step " + step);
    }
  }

  private void launch() {
    Intent intent = getContext().getPackageManager().getLaunchIntentForPackage(app);
    if (intent == null) throw new AssertionError(app + " is not there or cannot be opened");
    shell("am start -W -n " + intent.getComponent().flattenToString());
    until(() -> root() != null, "the app does not open");
    // Places are wrong while the window still grows out of its icon
    SystemClock.sleep(1000);
  }

  private AccessibilityNodeInfo root() {
    for (AccessibilityWindowInfo window : device.getWindows()) {
      AccessibilityNodeInfo node = window.getRoot();
      if (node != null && app.contentEquals(String.valueOf(node.getPackageName()))) return node;
    }
    return null;
  }

  private AccessibilityNodeInfo query(JSONObject step) {
    AccessibilityNodeInfo found =
        look(root(), step.optString("on", null), step.optString("has", null));
    if (found != null || !UNNAMED || !"replace".equals(step.optString("do"))) return found;
    List<AccessibilityNodeInfo> fields = new ArrayList<>();
    collect(root(), fields);
    int nth = step.optInt("nth");
    return nth < fields.size() ? fields.get(nth) : null;
  }

  private static void collect(AccessibilityNodeInfo node, List<AccessibilityNodeInfo> fields) {
    if (node == null) return;
    if (node.isEditable()) fields.add(node);
    for (int i = 0; i < node.getChildCount(); i++) collect(node.getChild(i), fields);
  }

  private AccessibilityNodeInfo look(AccessibilityNodeInfo node, String on, String has) {
    if (node == null) return null;
    String id = String.valueOf(node.getViewIdResourceName());
    for (CharSequence said : new CharSequence[] {node.getContentDescription(), node.getText()}) {
      if (said == null) continue;
      if (has != null ? said.toString().contains(has) : said.toString().equals(on)) return node;
    }
    if (on != null && node.isEditable() && label(node).contains(on)) return node;
    if (has == null && (id.equals(on) || id.endsWith("/" + on))) return node;
    for (int i = 0; i < node.getChildCount(); i++) {
      AccessibilityNodeInfo found = look(node.getChild(i), on, has);
      if (found != null) return found;
    }
    return null;
  }

  // What a field is called; before Android 8 that was part of its text
  private static String label(AccessibilityNodeInfo node) {
    boolean apart = android.os.Build.VERSION.SDK_INT >= 26;
    return String.valueOf(apart ? node.getHintText() : node.getText());
  }

  // Every text on screen, to see what a step could have named
  private static void tell(AccessibilityNodeInfo node, StringBuilder said) {
    if (node == null) return;
    said.append("\n  ").append(node.isEditable() ? "field " : "")
        .append(node.getContentDescription()).append(" | ").append(node.getText())
        .append(" | ").append(label(node)).append(" ").append(box(node).toShortString());
    for (int i = 0; i < node.getChildCount(); i++) tell(node.getChild(i), said);
  }

  private static AccessibilityNodeInfo editable(AccessibilityNodeInfo node) {
    if (node == null || node.isEditable()) return node;
    for (int i = 0; i < node.getChildCount(); i++) {
      AccessibilityNodeInfo found = editable(node.getChild(i));
      if (found != null) return found;
    }
    return null;
  }

  private AccessibilityNodeInfo find(JSONObject step) {
    long looked = SystemClock.uptimeMillis() + 2000;
    until(() -> {
      if (query(step) != null) return true;
      // On a small screen it may be further down
      if (SystemClock.uptimeMillis() > looked && scroll(root())) SystemClock.sleep(500);
      return false;
    }, "nothing on screen for " + step);
    AccessibilityNodeInfo found = query(step);
    check(found != null, "gone again: " + step);
    return found;
  }

  private static boolean scroll(AccessibilityNodeInfo node) {
    if (node == null) return false;
    for (int i = node.getChildCount() - 1; i >= 0; i--) if (scroll(node.getChild(i))) return true;
    return node.performAction(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD);
  }

  private String text(JSONObject step) {
    AccessibilityNodeInfo node = find(step);
    CharSequence said = node.getText() != null ? node.getText() : node.getContentDescription();
    String all = String.valueOf(said);
    if (!step.has("part")) return all;
    java.util.regex.Matcher part =
        java.util.regex.Pattern.compile(step.optString("part")).matcher(all);
    return part.find() ? part.group(1) : "nothing like " + step.optString("part") + " in " + all;
  }

  private void compare(JSONObject step, boolean equal) throws JSONException {
    String before = kept.get(step.getString("as"));
    until(() -> text(step).equals(before) == equal, step + ": " + before);
  }

  private static Rect box(AccessibilityNodeInfo node) {
    Rect box = new Rect();
    // The system remembers nodes and may still know the place of a moment ago
    node.refresh();
    node.getBoundsInScreen(box);
    return box;
  }

  // Where an element is once it stands still, such as an entry of a menu that opens
  private Rect settled(JSONObject step) {
    Rect[] last = {box(find(step))};
    until(() -> {
      SystemClock.sleep(100);
      Rect before = last[0];
      last[0] = box(find(step));
      return last[0].equals(before);
    }, "never stands still: " + step);
    return last[0];
  }

  // A place in parts of the width and height of an element, or of the app when none is named
  private float[] at(JSONObject step, String name) throws JSONException {
    Rect box = box(step.has("on") || step.has("has") ? find(step) : root());
    JSONArray at = step.optJSONArray(name);
    double x = at == null ? 0.5 : at.getDouble(0);
    double y = at == null ? 0.5 : at.getDouble(1);
    return new float[] {(float) (box.left + box.width() * x), (float) (box.top + box.height() * y)};
  }

  private void tap(float x, float y) {
    move(new float[] {x, y}, new float[] {x, y}, 40, 0, 0);
  }

  private void move(float[] from, float[] to, long rest, long moving, long end) {
    touch(new float[][] {from}, new float[][] {to}, rest, moving, end);
  }

  private void pinch(JSONObject step) throws JSONException {
    float[] middle = at(step, "at");
    double scale = step.optDouble("scale", 2);
    float near = 120;
    float far = (float) (near * Math.max(scale, 1 / scale));
    float a = scale > 1 ? near : far;
    float b = scale > 1 ? far : near;
    touch(
        new float[][] {{middle[0] - a, middle[1]}, {middle[0] + a, middle[1]}},
        new float[][] {{middle[0] - b, middle[1]}, {middle[0] + b, middle[1]}},
        0, 500, 100);
  }

  // Fingers go down together, rest, move evenly and rest again before they lift
  private void touch(float[][] from, float[][] to, long rest, long moving, long end) {
    long down = SystemClock.uptimeMillis();
    int fingers = from.length;
    send(down, MotionEvent.ACTION_DOWN, from, 1);
    if (fingers > 1) send(down, MotionEvent.ACTION_POINTER_DOWN | 1 << 8, from, 2);
    SystemClock.sleep(rest);
    long began = SystemClock.uptimeMillis();
    for (long gone = 0; moving > 0 && gone < moving; gone = SystemClock.uptimeMillis() - began) {
      send(down, MotionEvent.ACTION_MOVE, between(from, to, (float) gone / moving), fingers);
      SystemClock.sleep(FRAME_MS);
    }
    if (moving > 0) send(down, MotionEvent.ACTION_MOVE, to, fingers);
    SystemClock.sleep(end);
    if (held != null) picture(held);
    if (end > 0) send(down, MotionEvent.ACTION_MOVE, to, fingers);
    if (fingers > 1) send(down, MotionEvent.ACTION_POINTER_UP | 1 << 8, to, 2);
    send(down, MotionEvent.ACTION_UP, to, 1);
    SystemClock.sleep(50);
  }

  private static float[][] between(float[][] from, float[][] to, float part) {
    float[][] all = new float[from.length][2];
    for (int i = 0; i < all.length; i++) {
      for (int j = 0; j < 2; j++) all[i][j] = from[i][j] + (to[i][j] - from[i][j]) * part;
    }
    return all;
  }

  private void send(long down, int action, float[][] places, int count) {
    MotionEvent.PointerProperties[] who = new MotionEvent.PointerProperties[count];
    MotionEvent.PointerCoords[] where = new MotionEvent.PointerCoords[count];
    for (int i = 0; i < count; i++) {
      who[i] = new MotionEvent.PointerProperties();
      who[i].id = i;
      who[i].toolType = MotionEvent.TOOL_TYPE_FINGER;
      where[i] = new MotionEvent.PointerCoords();
      where[i].x = places[i][0];
      where[i].y = places[i][1];
      where[i].pressure = 1;
      where[i].size = 1;
    }
    MotionEvent event = MotionEvent.obtain(down, SystemClock.uptimeMillis(), action, count, who,
        where, 0, 0, 1, 1, 0, 0, InputDevice.SOURCE_TOUCHSCREEN, 0);
    device.injectInputEvent(event, true);
    event.recycle();
  }

  private void picture(String name) {
    Bitmap shot = device.takeScreenshot();
    check(shot != null, "no picture");
    File folder = getContext().getExternalFilesDir(null);
    try (FileOutputStream to = new FileOutputStream(new File(folder, name + ".png"))) {
      shot.compress(Bitmap.CompressFormat.PNG, 100, to);
    } catch (java.io.IOException error) {
      throw new IllegalStateException(name, error);
    }
  }

  private void shell(String command) {
    try (java.io.InputStream out = new android.os.ParcelFileDescriptor.AutoCloseInputStream(
        device.executeShellCommand(command))) {
      while (out.read() >= 0) { }
    } catch (java.io.IOException error) {
      throw new IllegalStateException(command, error);
    }
  }

  private void until(BooleanSupplier done, String otherwise) {
    long end = SystemClock.uptimeMillis() + 10_000;
    while (!done.getAsBoolean()) {
      check(SystemClock.uptimeMillis() < end, otherwise);
      SystemClock.sleep(100);
    }
  }

  private static void check(boolean fine, String otherwise) {
    if (!fine) throw new AssertionError(otherwise);
  }

  private void say(String line) {
    Bundle status = new Bundle();
    status.putString("stream", line + "\n");
    sendStatus(0, status);
  }
}
